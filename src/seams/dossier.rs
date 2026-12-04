//! The `EPHOR_*` vocabulary: what a summoned command is told about the matter
//! it is being run on (§FS-005-dispatch.8).
//!
//! One vocabulary, whether the thing reading it is a shell command in a menu, a
//! check verb during a refresh, or a program in a state machine — and one place
//! that writes it, so a name cannot mean two things depending on who spawned
//! the command (§AR-002-summons.2). Identifiers only: the prose belongs in the
//! dossier a reader is looking at, and this is what a script can use.

use std::path::Path;

use crate::branches::{BranchInfo, Organization};
use crate::feed::model::Item;
use crate::forest::Forest;

/// What every summons is told, whichever matter it is about — where it is, and
/// the organization the registry places it in (§FS-005-dispatch.8).
///
/// The organization is written here rather than in each of the three shapes
/// below, so a summons about a project, a branch and a matter cannot end up
/// answering it three different ways. Both its names are always defined and
/// empty where the registry has no answer — membership and the root are absent
/// independently, and an unset name would be inherited from the shell that
/// launched ephor rather than absent (§FS-005-dispatch.6.1).
fn place(
    project: &str,
    root: &Path,
    workspace: &Path,
    organization: Option<&Organization>,
) -> Vec<(String, String)> {
    vec![
        ("EPHOR_PROJECT".to_string(), project.to_string()),
        // Spelled for the shell that will parse them, not for the platform
        // (§FS-006-project-interface.3).
        ("EPHOR_ROOT".to_string(), crate::paths::for_shell(root)),
        (
            "EPHOR_WORKSPACE".to_string(),
            crate::paths::for_shell(workspace),
        ),
        (
            "EPHOR_ORG".to_string(),
            organization
                .map(|organization| organization.id.clone())
                .unwrap_or_default(),
        ),
        (
            "EPHOR_ORG_ROOT".to_string(),
            organization
                .and_then(|organization| organization.root.as_deref())
                .map(crate::paths::for_shell)
                .unwrap_or_default(),
        ),
    ]
}

/// The repositories the command may fold over, one per line, in forest order
/// (§AR-004-forest.1). A script that pushes or checks per repository reads
/// this instead of probing the directory itself, so it and ephor cannot
/// disagree about what the workspace holds.
pub const REPOS: &str = "EPHOR_REPOS";

/// The check verbs a project fills, one per line, in the order a verify step
/// should run them (§FS-006-project-interface.5). Which verbs run and in what
/// order is policy above the interface, so it is handed over rather than
/// decided inside ephor.
pub const CHECKS: &str = "EPHOR_CHECKS";

/// What this matter's own source said about it, one variable per key
/// (§FS-006-project-interface.3): the key upper-cased in ASCII with `-`
/// written `_`, behind this prefix.
const META_PREFIX: &str = "EPHOR_META_";

/// Which of those names are this matter's — the carried keys, one per line
/// (§FS-006-project-interface.3).
///
/// Fixed, and always set. A summons does not start from a cleared environment
/// (§AR-002-summons.1), so every name a matter can answer is also set empty on
/// a summons about something that is not one; an open namespace cannot be
/// emptied that way, because ephor cannot blank an `EPHOR_META_CONTEXT` it has
/// never heard of. This is the one fixed name that makes it enumerable, and
/// the contract is that an `EPHOR_META_*` variable is this matter's only if
/// its key is listed here.
pub const META_KEYS: &str = "EPHOR_META_KEYS";

/// The matter's soft deadline in force, the instant in RFC 3339 in UTC, and
/// empty where none is in force (§FS-006-project-interface.3).
pub const SOFT_DEADLINE: &str = "EPHOR_SOFT_DEADLINE";

/// Its hard deadline in force, written the same way
/// (§FS-006-project-interface.3).
pub const HARD_DEADLINE: &str = "EPHOR_HARD_DEADLINE";

/// The variable one `meta` key is read under (§FS-006-project-interface.3).
/// One direction only: the variable is derived from the key, never the key
/// from the variable.
pub(crate) fn meta_variable(key: &str) -> String {
    format!(
        "{META_PREFIX}{}",
        key.to_ascii_uppercase().replace('-', "_")
    )
}

/// What a matter's source said about it, as the summons carries it
/// (§FS-006-project-interface.3): one variable per key, and the enumeration.
///
/// Two keys that fold to one variable name set no variable at all — a variable
/// that could be either key's is a fact about neither — while both keys stay
/// in `meta`, where a selector and a template name them unambiguously.
fn said_about(item: &Item) -> Vec<(String, String)> {
    let said = item.meta().unwrap_or_default();
    let mut pairs: Vec<(String, String)> = said
        .iter()
        .map(|(key, value)| (meta_variable(key), value.clone()))
        .filter(|(name, _)| {
            said.keys()
                .filter(|key| &meta_variable(key) == name)
                .count()
                == 1
        })
        .collect();
    pairs.push((
        META_KEYS.to_string(),
        said.keys().cloned().collect::<Vec<_>>().join("\n"),
    ));
    pairs
}

/// Add the bound check verbs to a dossier, where the project fills any.
pub fn with_checks(mut pairs: Vec<(String, String)>, checks: &[String]) -> Vec<(String, String)> {
    if !checks.is_empty() {
        pairs.push((CHECKS.to_string(), checks.join("\n")));
    }
    pairs
}

fn with_forest(mut pairs: Vec<(String, String)>, forest: Option<&Forest>) -> Vec<(String, String)> {
    if let Some(forest) = forest.filter(|forest| !forest.is_empty()) {
        pairs.push((REPOS.to_string(), forest.names().join("\n")));
    }
    pairs
}

/// The deadline names on a summons about no matter: set, and empty, so a
/// command never reads another matter's deadline as this one's
/// (§FS-006-project-interface.3).
fn no_deadline() -> [(String, String); 2] {
    [
        (SOFT_DEADLINE.to_string(), String::new()),
        (HARD_DEADLINE.to_string(), String::new()),
    ]
}

/// A summons about a project rather than one of its matters — a status
/// command, a check verb asked of the whole forest.
pub fn of_project(
    project: &str,
    root: &Path,
    workspace: &Path,
    organization: Option<&Organization>,
    forest: Option<&Forest>,
) -> Vec<(String, String)> {
    let mut pairs = place(project, root, workspace, organization);
    pairs.extend(no_deadline());
    with_forest(pairs, forest)
}

/// A summons about a branch rather than a matter — what a branch row's menu
/// tells the command it runs (§FS-004-quick-actions.6).
///
/// Every name [`of_item`] sets is set here too, empty where a branch has no
/// answer for it. A summons does not start from a cleared environment
/// (§AR-002-summons.1), so a name left unset is not absent — it is inherited
/// from whatever launched ephor, and a command on a branch row would read some
/// other matter's title, url or number as if they were this row's. The empties
/// are the point; `assert_eq!` on the two vocabularies keeps them that way.
pub fn of_branch(
    project: &str,
    root: &Path,
    workspace: &Path,
    organization: Option<&Organization>,
    branch: Option<&BranchInfo>,
    forest: Option<&Forest>,
) -> Vec<(String, String)> {
    let mut pairs = place(project, root, workspace, organization);
    pairs.extend([
        ("EPHOR_ITEM_ID".to_string(), String::new()),
        ("EPHOR_SOURCE".to_string(), String::new()),
        ("EPHOR_KIND".to_string(), String::new()),
        ("EPHOR_TITLE".to_string(), String::new()),
        ("EPHOR_URL".to_string(), String::new()),
        ("EPHOR_STATE".to_string(), String::new()),
        (
            "EPHOR_BRANCH".to_string(),
            branch
                .map(|branch| branch.branch.clone())
                .unwrap_or_default(),
        ),
        (
            "EPHOR_TICKET".to_string(),
            branch
                .and_then(|branch| branch.ticket.clone())
                .unwrap_or_default(),
        ),
        ("EPHOR_REPO".to_string(), String::new()),
        ("EPHOR_NUMBER".to_string(), String::new()),
        ("EPHOR_RAW".to_string(), String::new()),
        // The open namespace's one fixed name, empty like the rest: a branch
        // carries no matter, so it carries no keys, and a command reading an
        // `EPHOR_META_*` it inherited is told so by an enumeration that does
        // not list it (§FS-006-project-interface.3).
        (META_KEYS.to_string(), String::new()),
    ]);
    pairs.extend(no_deadline());
    with_forest(pairs, forest)
}

/// A summons about one matter. `branch` is the registry branch the item was
/// matched to (org → project → branch, the same grouping the tree shows);
/// `workspace` is the resolved checkout the command runs in.
pub fn of_item(
    item: &Item,
    root: &Path,
    workspace: &Path,
    organization: Option<&Organization>,
    branch: Option<&BranchInfo>,
    forest: Option<&Forest>,
) -> Vec<(String, String)> {
    let string = |value: &Option<String>| value.clone().unwrap_or_default();
    // The provider-recorded branch is ground truth; the matched registry
    // branch fills in for providers that don't record one.
    let branch_name = item
        .raw
        .get("branch")
        .and_then(serde_json::Value::as_str)
        .map(String::from)
        .or_else(|| branch.map(|branch| branch.branch.clone()))
        .unwrap_or_default();
    let [(_, soft), (_, hard)] = crate::work::dossier::deadlines_in_force(item);
    let mut pairs = place(&item.project, root, workspace, organization);
    pairs.extend([
        ("EPHOR_ITEM_ID".to_string(), item.id.clone()),
        ("EPHOR_SOURCE".to_string(), item.source.clone()),
        ("EPHOR_KIND".to_string(), item.kind.label().to_string()),
        ("EPHOR_TITLE".to_string(), item.title.clone()),
        ("EPHOR_URL".to_string(), string(&item.url)),
        // The deadlines in force, read as the brief reads them
        // (§FS-006-project-interface.3, §FS-005-dispatch.8.2).
        (SOFT_DEADLINE.to_string(), soft),
        (HARD_DEADLINE.to_string(), hard),
        ("EPHOR_STATE".to_string(), string(&item.state)),
        ("EPHOR_BRANCH".to_string(), branch_name),
        (
            "EPHOR_TICKET".to_string(),
            branch
                .and_then(|branch| branch.ticket.clone())
                .unwrap_or_default(),
        ),
        ("EPHOR_REPO".to_string(), item.repo().unwrap_or_default()),
        (
            "EPHOR_NUMBER".to_string(),
            item.number().unwrap_or_default(),
        ),
        // What the source knew beyond the model, passed through whole
        // (§AR-006-matters.1).
        ("EPHOR_RAW".to_string(), item.raw.to_string()),
    ]);
    // And what it said about *this matter*, by name, so a program does not
    // re-parse the passthrough to reach one word (§FS-006-project-interface.3).
    pairs.extend(said_about(item));
    with_forest(pairs, forest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feed::model::ItemKind;
    use serde_json::json;
    use std::path::PathBuf;

    /// A branch row answers every name a matter does, so nothing an item would
    /// have named is left to be inherited from the process that launched ephor.
    /// This is the whole guard: add a name to [`of_item`] and this fails until
    /// [`of_branch`] answers it too.
    ///
    /// The third shape is here for what it claims rather than for what it
    /// catches today: a name written in [`place`] reaches all three by
    /// construction, so the subset holds by the shape of the code — and
    /// asserting it is what keeps the next name from drifting out of one shape
    /// when somebody writes it somewhere else. The organization is the case in
    /// point: it is a fact about the project rather than about the matter, so
    /// every shape answers both its names (§FS-005-dispatch.6.1).
    #[test]
    fn a_branch_answers_every_name_a_matter_does() {
        let root = Path::new("/w");
        let names = |pairs: Vec<(String, String)>| {
            pairs
                .into_iter()
                .map(|(name, _)| name)
                .collect::<std::collections::BTreeSet<_>>()
        };
        let matter = names(of_item(
            &item(ItemKind::Pr, "test:1", json!({})),
            root,
            root,
            None,
            None,
            None,
        ));
        let branch = names(of_branch("widget", root, root, None, None, None));
        let project = names(of_project("widget", root, root, None, None));
        assert_eq!(matter, branch);
        assert!(
            project.is_subset(&matter),
            "a project summons names something no matter does: {:?}",
            &project - &matter
        );
        for (shape, told) in [
            ("matter", &matter),
            ("branch", &branch),
            ("project", &project),
        ] {
            for name in ["EPHOR_ORG", "EPHOR_ORG_ROOT"] {
                assert!(
                    told.contains(name),
                    "a {shape} summons is not told {name}: {told:?}"
                );
            }
        }
    }

    /// Where there is no organization to name, the names are still there and
    /// say nothing — in all three shapes (§FS-005-dispatch.6.1).
    ///
    /// Leaving them out would not be silence: a summons does not start from a
    /// cleared environment, so an unset name is whatever the shell that
    /// launched ephor held, and a project the registry places in no
    /// organization would hand its command some other organization's name.
    /// Empty is the answer that can be tested for; absent is the one that
    /// cannot.
    #[test]
    fn a_summons_with_no_organization_is_told_so_rather_than_left_to_inherit_one() {
        let root = Path::new("/w");
        let shapes = [
            ("project", of_project("widget", root, root, None, None)),
            ("branch", of_branch("widget", root, root, None, None, None)),
            (
                "matter",
                of_item(
                    &item(ItemKind::Pr, "test:1", json!({})),
                    root,
                    root,
                    None,
                    None,
                    None,
                ),
            ),
        ];
        for (shape, pairs) in shapes {
            for name in ["EPHOR_ORG", "EPHOR_ORG_ROOT"] {
                let told = pairs
                    .iter()
                    .find(|(candidate, _)| candidate == name)
                    .unwrap_or_else(|| {
                        panic!("a {shape} summons left {name} out rather than empty: {pairs:?}")
                    });
                assert_eq!(told.1, "", "a {shape} summons answered {name}");
            }
        }
    }

    /// And where there is an organization, every shape names it and where it
    /// is rooted (§FS-005-dispatch.8), spelled for the shell that will parse
    /// it the way `EPHOR_ROOT` is (§FS-006-project-interface.3).
    ///
    /// The two tests above pin the absences; this is the answer itself, in all
    /// three shapes, because a fact about the project belongs in a summons
    /// about the project as much as in one about a matter.
    #[test]
    fn every_shape_names_the_organization_the_registry_places_the_project_in() {
        let root = Path::new("/w");
        let foundation = Organization {
            id: "foundation".to_string(),
            root: Some(PathBuf::from("/shared")),
        };
        let shapes = [
            (
                "project",
                of_project("widget", root, root, Some(&foundation), None),
            ),
            (
                "branch",
                of_branch("widget", root, root, Some(&foundation), None, None),
            ),
            (
                "matter",
                of_item(
                    &item(ItemKind::Pr, "test:1", json!({})),
                    root,
                    root,
                    Some(&foundation),
                    None,
                    None,
                ),
            ),
        ];
        for (shape, pairs) in shapes {
            assert_eq!(value(&pairs, "EPHOR_ORG"), "foundation", "{shape}");
            assert_eq!(
                value(&pairs, "EPHOR_ORG_ROOT"),
                crate::paths::for_shell(Path::new("/shared")),
                "{shape}"
            );
        }

        // Membership without a root is still membership: the id is answered
        // and the root is the same empty string a project in no organization
        // gets (§FS-005-dispatch.6.1).
        let rootless = Organization {
            id: "personal".to_string(),
            root: None,
        };
        let pairs = of_project("widget", root, root, Some(&rootless), None);
        assert_eq!(value(&pairs, "EPHOR_ORG"), "personal");
        assert_eq!(value(&pairs, "EPHOR_ORG_ROOT"), "");
    }

    /// A matter's deadlines in force reach the command under two fixed names,
    /// each the instant in RFC 3339 in UTC, whoever said it, and empty where
    /// none is in force; a branch and a project are told both, empty
    /// (§FS-006-project-interface.3).
    #[test]
    fn the_deadlines_in_force_are_named_and_a_summons_about_no_matter_names_them_empty() {
        let root = Path::new("/w");
        let due = item(
            ItemKind::Issue,
            "test:7",
            json!({ "deadline": {
                "soft": { "at": "2026-12-08T16:00:00Z", "by": "reader" },
                "hard": { "at": "2026-12-10T22:59:59Z", "by": "source" }
            } }),
        );
        let pairs = of_item(&due, root, root, None, None, None);
        assert_eq!(value(&pairs, SOFT_DEADLINE), "2026-12-08T16:00:00Z");
        assert_eq!(value(&pairs, HARD_DEADLINE), "2026-12-10T22:59:59Z");

        let only_hard = item(
            ItemKind::Issue,
            "test:8",
            json!({ "deadline": { "hard": { "at": "2026-12-10T22:59:59Z", "by": "source" } } }),
        );
        let pairs = of_item(&only_hard, root, root, None, None, None);
        assert_eq!(value(&pairs, SOFT_DEADLINE), "");
        assert_eq!(value(&pairs, HARD_DEADLINE), "2026-12-10T22:59:59Z");

        for (shape, pairs) in [
            ("branch", of_branch("widget", root, root, None, None, None)),
            ("project", of_project("widget", root, root, None, None)),
        ] {
            for name in [SOFT_DEADLINE, HARD_DEADLINE] {
                let told = pairs
                    .iter()
                    .find(|(candidate, _)| candidate == name)
                    .unwrap_or_else(|| panic!("a {shape} summons left {name} out: {pairs:?}"));
                assert_eq!(told.1, "", "a {shape} summons answered {name}");
            }
        }
    }

    fn item(kind: ItemKind, id: &str, raw: serde_json::Value) -> Item {
        Item {
            id: id.to_string(),
            project: "widget".to_string(),
            source: "test".to_string(),
            kind,
            role: None,
            title: "title".to_string(),
            url: None,
            state: None,
            needs_response: false,
            updated_at: chrono::Utc::now(),
            raw,
        }
    }

    fn value(pairs: &[(String, String)], key: &str) -> String {
        pairs
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.clone())
            .unwrap_or_else(|| {
                let names: Vec<&str> = pairs.iter().map(|(name, _)| name.as_str()).collect();
                panic!("no {key} in the summons; it sets {names:?}")
            })
    }

    /// What the matter's own source said about it reaches the command by name
    /// (§FS-006-project-interface.3): the key upper-cased in ASCII, `-` written
    /// `_`, prefixed `EPHOR_META_`.
    #[test]
    fn what_the_source_said_about_the_matter_reaches_the_command_by_name() {
        let root = Path::new("/w");
        let pairs = of_item(
            &item(
                ItemKind::Task,
                "rhei:slices.1",
                json!({ "meta": { "context": "acme-labs", "roll-out": "second", "tier": 1 } }),
            ),
            root,
            root,
            None,
            None,
            None,
        );
        assert_eq!(value(&pairs, "EPHOR_META_CONTEXT"), "acme-labs");
        assert_eq!(value(&pairs, "EPHOR_META_ROLL_OUT"), "second");
        // A number the store did not quote arrives in the spelling the selector
        // and the template both use.
        assert_eq!(value(&pairs, "EPHOR_META_TIER"), "1");
        // And the enumeration, so a command can tell this matter's variable
        // from one it inherited from whatever launched ephor.
        let keys = value(&pairs, "EPHOR_META_KEYS");
        let mut listed: Vec<&str> = keys.lines().collect();
        listed.sort_unstable();
        assert_eq!(listed, vec!["context", "roll-out", "tier"]);
    }

    /// The environment is bounded whatever put the map there
    /// (§FS-005-dispatch.8). A source whose free passthrough reports `meta`
    /// itself meets no reader that could hold it to the bound, so the accessor
    /// does: a paragraph never reaches a process environment, and a key no shell
    /// will take is not listed among the ones this matter answers to — which
    /// would name a variable that could not legally exist, and a script obeying
    /// the enumeration contract would read an unset name and take it for a fold.
    #[test]
    fn a_key_the_bound_refuses_reaches_neither_a_variable_nor_the_enumeration() {
        let root = Path::new("/w");
        let pairs = of_item(
            &item(
                ItemKind::Status,
                "custom-status:widget",
                json!({ "meta": {
                    "bad key": "v",
                    "prose": "line one\nline two",
                    "context": "acme-labs",
                } }),
            ),
            root,
            root,
            None,
            None,
            None,
        );
        assert!(
            pairs.iter().all(|(name, value)| !value.contains('\n')
                || name == META_KEYS
                || name == "EPHOR_RAW"),
            "a value with a line break reached the environment: {pairs:#?}"
        );
        assert_eq!(value(&pairs, META_KEYS), "context");
        assert_eq!(value(&pairs, "EPHOR_META_CONTEXT"), "acme-labs");
    }

    /// Two keys that fold to one variable name set no variable at all, because a
    /// variable that could be either key's is a fact about neither. Both keys
    /// stay in `meta`, where a selector and a template name them unambiguously
    /// (§FS-006-project-interface.3).
    #[test]
    fn two_keys_that_fold_to_one_name_set_neither() {
        let root = Path::new("/w");
        let pairs = of_item(
            &item(
                ItemKind::Task,
                "rhei:slices.1",
                json!({ "meta": { "roll-out": "second", "roll_out": "third", "tier": 1 } }),
            ),
            root,
            root,
            None,
            None,
            None,
        );
        assert!(
            pairs.iter().all(|(name, _)| name != "EPHOR_META_ROLL_OUT"),
            "a colliding pair set a variable that is neither key's: {pairs:#?}"
        );
        // The rest of the map is unaffected, and the enumeration still names
        // both keys: they are readable where they are unambiguous.
        assert_eq!(value(&pairs, "EPHOR_META_TIER"), "1");
        let keys = value(&pairs, "EPHOR_META_KEYS");
        let mut listed: Vec<&str> = keys.lines().collect();
        listed.sort_unstable();
        assert_eq!(listed, vec!["roll-out", "roll_out", "tier"]);
    }

    /// A matter whose source said nothing still answers the fixed name, empty —
    /// and so does a summons about a branch. That is what keeps an open
    /// namespace enumerable, and it is why the two-vocabulary assertion above
    /// can go on holding (§FS-006-project-interface.3).
    #[test]
    fn the_enumeration_is_always_answered_even_where_there_is_nothing_to_enumerate() {
        let root = Path::new("/w");
        let silent = of_item(
            &item(ItemKind::Pr, "test:1", json!({})),
            root,
            root,
            None,
            None,
            None,
        );
        assert_eq!(value(&silent, "EPHOR_META_KEYS"), "");
        let branch = of_branch("widget", root, root, None, None, None);
        assert_eq!(value(&branch, "EPHOR_META_KEYS"), "");
    }

    #[test]
    fn a_project_summons_is_told_where_it_is() {
        let pairs = of_project(
            "widget",
            Path::new("/tmp/widget"),
            Path::new("/tmp/widget"),
            None,
            None,
        );
        assert_eq!(value(&pairs, "EPHOR_PROJECT"), "widget");
        assert_eq!(value(&pairs, "EPHOR_ROOT"), "/tmp/widget");
        assert_eq!(value(&pairs, "EPHOR_WORKSPACE"), "/tmp/widget");
    }

    #[test]
    fn the_forest_reaches_the_command_so_it_folds_over_what_ephor_folds_over() {
        let tmp = tempfile::tempdir().unwrap();
        for name in ["ce", "ee"] {
            let path = tmp.path().join(name);
            std::fs::create_dir_all(&path).unwrap();
            assert!(crate::git::command()
                .args(["init", "--quiet"])
                .current_dir(&path)
                .status()
                .unwrap()
                .success());
        }
        let forest = Forest::resolve(
            tmp.path(),
            None,
            &[
                crate::forest::Declaration::at("ce"),
                crate::forest::Declaration::at("ee"),
            ],
        );
        let pairs = of_project("widget", tmp.path(), tmp.path(), None, Some(&forest));
        assert_eq!(value(&pairs, REPOS), "ce\nee");

        // A forest of nothing says nothing rather than saying "none".
        let empty = Forest::resolve(tmp.path(), None, &[crate::forest::Declaration::at("gone")]);
        let pairs = of_project("widget", tmp.path(), tmp.path(), None, Some(&empty));
        assert!(pairs.iter().all(|(name, _)| name != REPOS));
    }

    #[test]
    fn the_check_verbs_are_handed_over_so_composition_stays_configuration() {
        let pairs = with_checks(
            of_project("widget", Path::new("/w"), Path::new("/w"), None, None),
            &["./check.sh".to_string(), "mx gate".to_string()],
        );
        assert_eq!(value(&pairs, CHECKS), "./check.sh\nmx gate");

        // A project that fills none says nothing, rather than saying "none".
        let bare = with_checks(
            of_project("widget", Path::new("/w"), Path::new("/w"), None, None),
            &[],
        );
        assert!(bare.iter().all(|(name, _)| name != CHECKS));
    }

    #[test]
    fn env_extracts_github_number_and_repo() {
        let pr = item(ItemKind::Pr, "github-prs:acme/widget#42", json!({}));
        let pairs = of_item(
            &pr,
            Path::new("/tmp/widget"),
            Path::new("/tmp/widget/master"),
            None,
            None,
            None,
        );
        assert_eq!(value(&pairs, "EPHOR_NUMBER"), "42");
        assert_eq!(value(&pairs, "EPHOR_REPO"), "acme/widget");
        assert_eq!(value(&pairs, "EPHOR_ROOT"), "/tmp/widget");
        assert_eq!(value(&pairs, "EPHOR_WORKSPACE"), "/tmp/widget/master");
        assert_eq!(value(&pairs, "EPHOR_KIND"), "pr");
    }

    #[test]
    fn env_extracts_bitbucket_number_and_repo() {
        let pr = item(
            ItemKind::Pr,
            "bitbucket-prs:plugins/123",
            json!({ "repo": "plugins", "branch": "you/ABC-7-fix" }),
        );
        let pairs = of_item(
            &pr,
            Path::new("/tmp/widget"),
            Path::new("/tmp/widget"),
            None,
            None,
            None,
        );
        assert_eq!(value(&pairs, "EPHOR_NUMBER"), "123");
        assert_eq!(value(&pairs, "EPHOR_REPO"), "plugins");
        assert_eq!(value(&pairs, "EPHOR_BRANCH"), "you/ABC-7-fix");
    }

    #[test]
    fn env_fills_branch_and_ticket_from_matched_registry_branch() {
        let branch = BranchInfo {
            branch: "you/ABC-42-retry-window".to_string(),
            ticket: Some("ABC-42".to_string()),
            active: true,
            is_release: false,
            declared: true,
        };
        // A github item records no branch: the registry match fills in.
        let pr = item(ItemKind::Pr, "github-prs:acme/widget#42", json!({}));
        let pairs = of_item(
            &pr,
            Path::new("/r"),
            Path::new("/r/b"),
            None,
            Some(&branch),
            None,
        );
        assert_eq!(value(&pairs, "EPHOR_BRANCH"), "you/ABC-42-retry-window");
        assert_eq!(value(&pairs, "EPHOR_TICKET"), "ABC-42");

        // A provider-recorded branch wins over the registry match.
        let pr = item(
            ItemKind::Pr,
            "bitbucket-prs:app/123",
            json!({ "branch": "other" }),
        );
        let pairs = of_item(
            &pr,
            Path::new("/r"),
            Path::new("/r/b"),
            None,
            Some(&branch),
            None,
        );
        assert_eq!(value(&pairs, "EPHOR_BRANCH"), "other");
    }
}
