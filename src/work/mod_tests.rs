//! Unit tests for the dispatch module (§FS-005-dispatch), moved out of
//! `mod.rs` so that file stays inside the source budget §FS-012-file-size.1
//! sets. Attached by `#[cfg(test)] #[path = "mod_tests.rs"] mod tests;` there,
//! so this is the body of `work::tests` and reads its parent through
//! `use super::*`.

use super::*;
use crate::branches::{BranchInfo, Organization};
use std::fs;
use std::path::Path;

fn placement(project: &str, root: &Path, template: Option<&str>) -> Placement {
    Placement {
        project: project.to_string(),
        root: root.to_path_buf(),
        template: template.map(String::from),
        branches: Vec::new(),
        main_branch: None,
        repos: Vec::new(),
        aliases: None,
        territory: None,
        addresses: None,
        rooms: None,
        fallback_sources: Vec::new(),
        trust: Default::default(),
        organization: None,
    }
}

fn branch(name: &str) -> BranchInfo {
    BranchInfo {
        branch: name.to_string(),
        ticket: None,
        active: false,
        is_release: false,
        declared: true,
    }
}

fn plant(dir: &Path, plan: &str, title: &str) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join(plan), format!("# Rhei: {title}\n")).unwrap();
}

/// A workflow dispatch keeps its exact plan identity when later work for the
/// same matter moves the item-level root (§FS-005-dispatch.19). Existing
/// ledgers carry no root on each dispatch, so the bounded work-root reading
/// resolves a unique old plan and treats an ambiguous identity as stale
/// evidence rather than naming another plan.
#[test]
fn repeated_workflow_finds_a_unique_recorded_plan_in_its_prior_root() {
    let tmp = tempfile::tempdir().unwrap();
    let project_root = tmp.path().join("widget");
    let branch_template = format!("{}/branches/{{branch}}", project_root.display());
    let old_workspace = project_root.join("branches/old");
    let new_workspace = project_root.join("branches/new");
    let recorded_root = old_workspace.join("panta");
    let newest_entry_root = new_workspace.join("panta");
    let plan_id = "forge-widget-42-review";
    plant(&recorded_root.join(plan_id), "index.rhei.md", "review");
    plant(
        &newest_entry_root.join("forge-widget-42-other-review"),
        "index.rhei.md",
        "other review",
    );

    let item = crate::feed::model::Item {
        id: "forge:widget/42".to_string(),
        project: "widget".to_string(),
        source: "forge".to_string(),
        kind: crate::feed::model::ItemKind::Issue,
        role: None,
        title: "Review it".to_string(),
        url: None,
        state: Some("open".to_string()),
        needs_response: false,
        updated_at: chrono::DateTime::parse_from_rfc3339("2026-09-14T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc),
        raw: serde_json::json!({}),
    };
    let mut ledger = empty_ledger();
    ledger.entries.insert(
        item.id.clone(),
        Entry {
            retirements: Vec::new(),
            project: item.project.clone(),
            title: item.title.clone(),
            url: None,
            root: newest_entry_root.clone(),
            checkout: new_workspace,
            branch: Some("new".to_string()),
            plan_id: "forge-widget-42".to_string(),
            plan: newest_entry_root.join("forge-widget-42.rhei.md"),
            dispatches: vec![
                ledger::Dispatch {
                    retired_at: None,
                    reply_binding: None,
                    reply_path: None,
                    ticket: String::new(),
                    recipe: "review".to_string(),
                    at: Utc::now(),
                    plan: Some(plan_id.to_string()),
                    root: None,
                    checkout: None,
                    branch: None,
                    pools: Vec::new(),
                    snapshot: Snapshot::of(&item),
                },
                ledger::Dispatch {
                    retired_at: None,
                    reply_binding: None,
                    reply_path: None,
                    ticket: String::new(),
                    recipe: "other-review".to_string(),
                    at: Utc::now(),
                    plan: Some("forge-widget-42-other-review".to_string()),
                    root: None,
                    checkout: None,
                    branch: None,
                    pools: Vec::new(),
                    snapshot: Snapshot::of(&item),
                },
            ],
            pool: None,
        },
    );
    let ledger: Ledger = serde_json::from_value(serde_json::to_value(ledger).unwrap())
        .expect("a workflow record written before per-dispatch roots still reads");
    let mut dispatcher = Dispatcher {
        reply_config: Default::default(),
        registry_doc: serde_json::json!({
            "projects": [{
                "id": "widget",
                "root": project_root,
                "branch_root_template": branch_template,
                "branches": [
                    { "id": "old", "branch": "old" },
                    { "id": "new", "branch": "new" }
                ]
            }]
        }),
        global: WorkConfig::default(),
        projects: BTreeMap::new(),
        organizations: BTreeMap::new(),
        placements: BTreeMap::new(),
        behind: BTreeMap::new(),
        rosters: BTreeMap::new(),
        workflows: BTreeMap::new(),
        actions: Vec::new(),
        project_actions: BTreeMap::new(),
        checkouts: BTreeMap::new(),
        notes: Vec::new(),
        journal: Journal::default(),
        ledger,
    };

    assert_eq!(
        dispatcher.repeated_workflow(&item, "review"),
        Some(fs::canonicalize(recorded_root.join(plan_id).join("index.rhei.md")).unwrap())
    );

    plant(
        &newest_entry_root.join(plan_id),
        "index.rhei.md",
        "another plan with the same id",
    );
    assert_eq!(
        dispatcher.repeated_workflow(&item, "review"),
        None,
        "an ambiguous plan id is not positive duplicate evidence"
    );

    dispatcher
        .ledger
        .entries
        .get_mut(&item.id)
        .unwrap()
        .dispatches[0]
        .root = Some(newest_entry_root.clone());
    assert_eq!(
        dispatcher.repeated_workflow(&item, "review"),
        Some(newest_entry_root.join(plan_id).join("index.rhei.md")),
        "a retained dispatch root identifies its exact plan"
    );
    fs::remove_dir_all(newest_entry_root.join(plan_id)).unwrap();
    assert_eq!(
        dispatcher.repeated_workflow(&item, "review"),
        None,
        "a missing selected plan must not fall back to the older same-id plan"
    );
}

/// Every committed dispatch root is a bounded discovery seed after reload,
/// rather than the newest item-level root moving all of a matter's plans
/// (§FS-005-dispatch.4, §FS-005-dispatch.15.1). This is the shared reading
/// list/status, due work, runs, repeat detection, cancellation and proposal
/// lookup consume.
#[test]
fn issue_43_every_recorded_dispatch_root_is_enumerated_after_reload() {
    let tmp = tempfile::tempdir().unwrap();
    let old_root = tmp.path().join("old/panta");
    let new_root = tmp.path().join("new/panta");
    let old_plan = "forge-widget-42-review";
    let new_plan = "forge-widget-42-fix";
    plant(&old_root.join(old_plan), "index.rhei.md", "review");
    plant(&new_root.join(new_plan), "index.rhei.md", "fix");

    let snapshot = Snapshot {
        updated_at: chrono::DateTime::parse_from_rfc3339("2026-09-16T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc),
        ..Snapshot::default()
    };
    let mut ledger = empty_ledger();
    ledger.entries.insert(
        "forge:widget/42".to_string(),
        Entry {
            retirements: Vec::new(),
            project: "widget".to_string(),
            title: "Fix it".to_string(),
            url: None,
            root: new_root.clone(),
            checkout: tmp.path().join("new"),
            branch: Some("new".to_string()),
            plan_id: "forge-widget-42".to_string(),
            plan: new_root.join("forge-widget-42.rhei.md"),
            dispatches: vec![
                ledger::Dispatch {
                    retired_at: None,
                    reply_binding: None,
                    reply_path: None,
                    ticket: String::new(),
                    recipe: "review".to_string(),
                    at: Utc::now(),
                    plan: Some(old_plan.to_string()),
                    root: Some(old_root.clone()),
                    checkout: None,
                    branch: None,
                    pools: Vec::new(),
                    snapshot: snapshot.clone(),
                },
                ledger::Dispatch {
                    retired_at: None,
                    reply_binding: None,
                    reply_path: None,
                    ticket: String::new(),
                    recipe: "fix".to_string(),
                    at: Utc::now(),
                    plan: Some(new_plan.to_string()),
                    root: Some(new_root.clone()),
                    checkout: None,
                    branch: None,
                    pools: Vec::new(),
                    snapshot,
                },
            ],
            pool: None,
        },
    );
    let reloaded: Ledger = serde_json::from_value(serde_json::to_value(&ledger).unwrap())
        .expect("the persisted ledger reloads");

    let groups = enumerate_roots(
        &WorkConfig::default(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &[],
        &reloaded,
    );
    let found: BTreeMap<_, _> = groups
        .iter()
        .map(|group| {
            (
                group.root.clone(),
                group
                    .plans
                    .iter()
                    .map(|plan| plan.plan_id.clone())
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        found.get(&fs::canonicalize(&old_root).unwrap()),
        Some(&vec![old_plan.to_string()]),
        "the earlier recorded root remains discoverable"
    );
    assert_eq!(
        found.get(&fs::canonicalize(&new_root).unwrap()),
        Some(&vec![new_plan.to_string()]),
        "the later recorded root is independently discoverable"
    );
}

/// The work roots are enumerated from the configured places
/// (§FS-005-dispatch.15): the project's own checkout and each branch
/// workspace on disk — the work root is per branch workspace, and each
/// is its own execution root. A declared branch with no workspace yet is
/// skipped, not guessed at; a plan the ledger knows keeps its matter and
/// its title, and one found beside it arrives item-less.
#[test]
fn the_roots_are_the_configured_places_and_the_ledger_keeps_its_matter() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("widget");
    let mut widget = placement("widget", &root, Some("{project_root}/branches/{branch}"));
    widget.branches = vec![branch("you/ABC-1"), branch("you/ABC-2-unmade")];
    // The project's own tickets, and a branch workspace holding a
    // dispatched plan beside a hand-written one.
    plant(&root.join("panta"), "housekeeping.rhei.md", "Housekeeping");
    let workspace = root.join("branches/you/ABC-1");
    plant(
        &workspace.join("panta"),
        "forge-widget-7.rhei.md",
        "ledger's",
    );
    plant(&workspace.join("panta"), "audit.rhei.md", "Audit the paths");

    let mut ledger = Ledger {
        version: 1,
        pools: Default::default(),
        entries: BTreeMap::new(),
        starts: BTreeMap::new(),
        advances: BTreeMap::new(),
        waited: Default::default(),
        dismissed: Default::default(),
        processed: Default::default(),
    };
    ledger.entries.insert(
        "forge:widget/7".to_string(),
        Entry {
            retirements: Vec::new(),
            project: "widget".to_string(),
            pool: None,
            title: "Widen the retry window".to_string(),
            url: None,
            root: workspace.join("panta"),
            checkout: workspace.clone(),
            branch: None,
            plan_id: "forge-widget-7".to_string(),
            plan: workspace.join("panta/forge-widget-7.rhei.md"),
            dispatches: Vec::new(),
        },
    );

    let groups = enumerate_roots(
        &WorkConfig::default(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        std::slice::from_ref(&widget),
        &ledger,
    );
    assert_eq!(groups.len(), 2, "{:?}", roots_of(&groups));
    let by_root = |dir: &Path| {
        let dir = fs::canonicalize(dir).unwrap();
        groups
            .iter()
            .find(|group| group.root == dir)
            .unwrap_or_else(|| panic!("{} should be a root", dir.display()))
    };
    let own = by_root(&root.join("panta"));
    assert_eq!(own.plans.len(), 1);
    assert_eq!(own.plans[0].plan_id, "housekeeping");
    assert_eq!(own.plans[0].item, None);

    let dispatched = by_root(&workspace.join("panta"));
    assert_eq!(dispatched.plans.len(), 2);
    // The ledger's plan first, with its matter and its title; the
    // hand-written one beside it, item-less.
    assert_eq!(dispatched.plans[0].item.as_deref(), Some("forge:widget/7"));
    assert_eq!(dispatched.plans[0].title, "Widen the retry window");
    assert_eq!(dispatched.plans[1].plan_id, "audit");
    assert_eq!(dispatched.plans[1].item, None);
    assert_eq!(dispatched.plans[1].title, "");
}

fn roots_of(groups: &[runtime::watch::RootPlans]) -> Vec<&Path> {
    groups.iter().map(|group| group.root.as_path()).collect()
}

/// A stand-in runtime with the transition verb the cancel asks for
/// (§FS-005-dispatch.16): it moves the named ticket's state line and
/// records the result the way the shipped binding does — the plan's own
/// state line, and `runtime/results/<plan>.<ticket>.md`. Anything else
/// it is asked, it refuses, in a sentence of its own.
const STAND_IN_RUNTIME: &str = r#"#!/usr/bin/env bash
set -euo pipefail
verb="${1:-}"; shift || true
[ "$verb" = transition ] || { echo "  × stand-in: no verb '$verb'" >&2; exit 2; }
plan="$1"; shift
task=""; from=""; to=""; result=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --task) task="$2"; shift 2 ;;
    --from) from="$2"; shift 2 ;;
    --to) to="$2"; shift 2 ;;
    --result) result="$2"; shift 2 ;;
    *) shift ;;
  esac
done
grep -q "^### Task $task:" "$plan" || { echo "  × stand-in: no task '$task'" >&2; exit 1; }
if [ "$from" = "fix" ]; then
  echo "  × Task $task cannot leave state fix." >&2
  echo "  │ Missing required output artifact: report" >&2
  exit 1
fi
awk -v task="$task" -v to="$to" '
  /^### Task / { current = $3; sub(":", "", current) }
  /^\*\*State:\*\*/ && current == task { print "**State:** " to; next }
  { print }
' "$plan" > "$plan.tmp" && mv "$plan.tmp" "$plan"
stem="$(basename "$plan" .rhei.md)"
mkdir -p "$(dirname "$plan")/runtime/results"
printf '## Result\n\n%s\n' "$result" >> "$(dirname "$plan")/runtime/results/$stem.$task.md"
echo "Task $stem.$task transitioned: '$from' → '$to'"
"#;

/// A work root under the shipped machine, holding one plan with three
/// tickets — one done, two open, the third ordered after the second — and
/// the config binding the stand-in runtime as the runner.
fn root_with_plan(tmp: &Path) -> (WorkConfig, PathBuf, PathBuf) {
    let root = tmp.join("panta");
    WorkRoot::ensure(&root, &StateMachine::shipped()).unwrap();
    let plan_path = root.join("forge-demo-17.rhei.md");
    fs::write(
        &plan_path,
        concat!(
            "# Rhei: demo\n**States:** ephor-work\n\n## Tasks\n\n",
            "### Task fix-gate-1: one\n**State:** done\n\nbody\n\n",
            "### Task fix-gate-2: two\n**State:** review\n**Prior:** Task fix-gate-1\n\nbody\n\n",
            "### Task fix-gate-3: three\n**State:** review\n**Prior:** Task fix-gate-2\n\nbody\n\n",
            "### Task ask-1: four\n**State:** fix\n\nbody\n",
        ),
    )
    .unwrap();
    let runner = tmp.join("stand-in-runtime");
    fs::write(&runner, STAND_IN_RUNTIME).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&runner, fs::Permissions::from_mode(0o755)).unwrap();
    }
    // The runner is named by path and looked up as one word, so unlike the
    // other stand-ins it has to be executed rather than read. Settle it
    // before any test runs it: `exec` on a file this process just wrote
    // fails with `ETXTBSY` while a child another thread forked still holds
    // it open, and the `exec` that trips is the shell's, where nothing can
    // wait it out.
    crate::seams::summons::settle_executable(&runner);
    let config = WorkConfig {
        runner: Some(runner.to_string_lossy().into_owned()),
        ..WorkConfig::default()
    };
    (config, root, plan_path)
}

fn entry_for(root: &Path, plan_path: &Path) -> Entry {
    Entry {
        retirements: Vec::new(),
        project: "demo".to_string(),
        pool: None,
        title: "demo".to_string(),
        url: None,
        root: root.to_path_buf(),
        checkout: root.parent().unwrap().to_path_buf(),
        branch: None,
        plan_id: "forge-demo-17".to_string(),
        plan: plan_path.to_path_buf(),
        dispatches: Vec::new(),
    }
}

/// The ordinary-work fallback uses a live runtime witness and Prior facts,
/// not the last open task or an assignee (§FS-005-dispatch.9).
#[test]
fn issue257_a_witnessed_running_step_leads_an_unstarted_claimed_dependent() {
    assert_issue257_running_step_leads_dependent("ticket.compose");
}

/// A fully qualified same-plan Prior denotes the same witnessed work
/// as its local spelling (§FS-005-dispatch.9).
#[test]
fn issue257_a_qualified_running_prior_leads_an_unstarted_claimed_dependent() {
    assert_issue257_running_step_leads_dependent("forge-demo-17.ticket.compose");
}

fn assert_issue257_running_step_leads_dependent(prior: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    fs::create_dir_all(root.join("runtime")).unwrap();
    fs::write(
        root.join("states.yaml"),
        concat!(
            "name: m\nstates:\n",
            "  supervising:\n    prompt: Supervise.\n",
            "  composing:\n    prompt: Compose.\n",
            "  publishing:\n    prompt: Publish.\n",
            "  done:\n    final: true\n",
        ),
    )
    .unwrap();
    let path = root.join("forge-demo-17.rhei.md");
    fs::write(
        &path,
        format!(
            "{}**Prior:** {prior}\n**Assignee:** somebody\n",
            concat!(
                "# Rhei: work\n\n### Task ticket: Supervise\n**State:** supervising\n\n",
                "#### Step ticket.compose: Compose\n**State:** composing\n\n",
                "#### Step ticket.publish: Publish\n**State:** publishing\n",
            ),
        ),
    )
    .unwrap();
    let _held = hold(&root);
    fs::write(root.join("runtime/events.jsonl"), concat!(
        "{\"seq\":1,\"event\":\"run_started\",\"run_id\":\"live\",\"schema\":1}\n",
        "{\"seq\":2,\"event\":\"slot_assigned\",\"slot\":0,\"task\":\"forge-demo-17.ticket.compose\",\"from\":\"composing\",\"to\":\"composing\"}\n",
    )).unwrap();
    let status = status_of_entry(&work_config(), &entry_for(&root, &path), None);
    assert!(
        status
            .tickets
            .iter()
            .any(|ticket| ticket.id == "ticket.compose" && ticket.running),
        "{status:?}"
    );
    assert!(
        status
            .tickets
            .iter()
            .any(|ticket| ticket.id == "ticket.publish" && !ticket.running),
        "a claim is not a live slot: {status:?}"
    );
    let badge = status.badge(100);
    let open = status.open_at.as_ref().unwrap();
    assert!(
        badge.contains("ticket.compose")
            && !badge.contains("ticket.publish")
            && open.ticket == "ticket.compose"
            && open.state == "composing"
            && open.plan == path,
        "running step displaced by unstarted dependent: badge={badge:?}; location={open:?}"
    );
}

/// A cancel is the runtime's move: the stand-in moves the state line and
/// records the reason, ephor reads both back — the ticket taken back,
/// with its reason as its line — and names what was ordered after it.
/// A reason left blank is recorded as exactly that; a dry run moves
/// nothing; and a second cancel of the same ticket is refused
/// (§FS-005-dispatch.16).
#[test]
fn a_cancel_asks_the_runtime_names_what_it_leaves_waiting_and_is_read_back() {
    let tmp = tempfile::tempdir().unwrap();
    let (config, root, plan_path) = root_with_plan(tmp.path());

    let dry = cancel_ticket(
        &config,
        &root,
        "forge-demo-17",
        &plan_path,
        "fix-gate-2",
        "",
        true,
    )
    .expect("a dry run answers");
    assert_eq!(dry.left_waiting, vec!["fix-gate-3"]);
    assert!(fs::read_to_string(&plan_path)
        .unwrap()
        .contains("**State:** review\n**Prior:** Task fix-gate-1"));

    let done = cancel_ticket(
        &config,
        &root,
        "forge-demo-17",
        &plan_path,
        "fix-gate-2",
        "asked twice",
        false,
    )
    .expect("the stand-in agrees");
    assert_eq!(done.from, "review");
    assert_eq!(done.left_waiting, vec!["fix-gate-3"]);
    assert!(
        done.describe().contains("fix-gate-3 is ordered after it"),
        "{}",
        done.describe()
    );
    let text = fs::read_to_string(&plan_path).unwrap();
    assert!(
        text.contains("### Task fix-gate-2: two\n**State:** cancelled"),
        "{text}"
    );
    assert!(
        text.contains("### Task fix-gate-3: three\n**State:** review"),
        "{text}"
    );

    // Read back: taken back, with the reason as its line; the badge says
    // taken back where that is the last word (§FS-005-dispatch.16).
    let status = status_of_entry(&config, &entry_for(&root, &plan_path), None);
    let two = status
        .tickets
        .iter()
        .find(|t| t.id == "fix-gate-2")
        .unwrap();
    assert!(two.cancelled && two.finished);
    assert_eq!(two.verdict.as_deref(), Some("asked twice"));
    assert_eq!(status.open_tickets(), 2);

    // Blank is recorded as blank, and said so on the row.
    cancel_ticket(
        &config,
        &root,
        "forge-demo-17",
        &plan_path,
        "fix-gate-3",
        "   ",
        false,
    )
    .unwrap();
    let status = status_of_entry(&config, &entry_for(&root, &plan_path), None);
    let three = status
        .tickets
        .iter()
        .find(|t| t.id == "fix-gate-3")
        .unwrap();
    assert_eq!(three.verdict.as_deref(), Some(CANCELLED_UNSAID));

    // Already taken back: nothing to do, said rather than asked again.
    let again = cancel_ticket(
        &config,
        &root,
        "forge-demo-17",
        &plan_path,
        "fix-gate-2",
        "",
        false,
    )
    .expect_err("already cancelled");
    assert!(again.to_string().contains("already cancelled"), "{again}");

    // The next ticket ephor writes follows the last one not taken back.
    let plan = Plan::read(&plan_path).unwrap().unwrap();
    assert_eq!(plan.last_ticket().map(|t| t.id), Some("ask-1".to_string()));
}

/// Everything ephor can see for itself is refused before the runtime is
/// asked, in one sentence each; and what the runtime refuses comes back
/// in its own words (§FS-005-dispatch.16, §DA-005-cancel-is-the-runtimes-move).
#[test]
fn a_cancel_refuses_on_what_the_artifacts_say_and_relays_what_the_runtime_says() {
    let tmp = tempfile::tempdir().unwrap();
    let (config, root, plan_path) = root_with_plan(tmp.path());
    let refuse = |config: &WorkConfig, ticket: &str| {
        cancel_ticket(
            config,
            &root,
            "forge-demo-17",
            &plan_path,
            ticket,
            "",
            false,
        )
        .expect_err("refused")
        .to_string()
    };

    // No runner: the workable rung's own sentence, and the plan untouched.
    let unbound = WorkConfig {
        runner: Some("no-such-runtime-anywhere".to_string()),
        ..WorkConfig::default()
    };
    assert!(refuse(&unbound, "fix-gate-2").contains("is not on PATH"));

    // No such ticket, and one already over.
    assert!(refuse(&config, "fix-gate-9").contains("holds no ticket 'fix-gate-9'"));
    assert!(refuse(&config, "fix-gate-1").contains("already over"));

    // The runtime's own refusal, relayed: the stand-in will not leave `fix`.
    let said = refuse(&config, "ask-1");
    assert!(
        said.contains(
            "refused: Task ask-1 cannot leave state fix. Missing required output artifact: report"
        ),
        "{said}"
    );
    assert!(fs::read_to_string(&plan_path)
        .unwrap()
        .contains("### Task ask-1: four\n**State:** fix"));

    // A machine with no abandonment state: refused by name, with what to add.
    let bare = tmp.path().join("bare");
    fs::create_dir_all(&bare).unwrap();
    fs::write(
        bare.join("states.yaml"),
        "name: bare\nstates:\n  fix:\n    agent: x\n  done:\n    final: true\n",
    )
    .unwrap();
    let bare_plan = bare.join("p.rhei.md");
    fs::write(
        &bare_plan,
        "# Rhei: p\n**States:** bare\n\n## Tasks\n\n### Task a-1: a\n**State:** fix\n\nbody\n",
    )
    .unwrap();
    let said = cancel_ticket(&config, &bare, "p", &bare_plan, "a-1", "", false)
        .expect_err("nowhere to put it")
        .to_string();
    assert!(said.contains("the machine 'bare' in"), "{said}");
    assert!(
        said.contains("declares no final 'cancelled' state"),
        "{said}"
    );
    assert!(said.contains("ephor work states"), "{said}");
}

/// A ticket a live run holds is the run's to finish (§FS-005-dispatch.16):
/// with the root's lock held and the journal naming the ticket where the
/// plan has it, the cancel refuses and names the run; with the lock free
/// the same journal line is a dead run's, and the cancel goes ahead.
#[cfg(unix)]
#[test]
fn a_ticket_a_live_run_holds_is_not_cancelled_from_under_it() {
    let tmp = tempfile::tempdir().unwrap();
    let (config, root, plan_path) = root_with_plan(tmp.path());
    fs::create_dir_all(root.join(".rhei")).unwrap();
    fs::create_dir_all(root.join("runtime/logs")).unwrap();
    let lock_path = root.join(".rhei/run.lock");
    fs::write(&lock_path, "").unwrap();
    let log = root.join("runtime/logs/task-fix-gate-2-review.log");
    fs::write(&log, "working").unwrap();
    fs::write(
        root.join("runtime/transitions.log"),
        "2026-08-15T10:00:00Z  fix-gate-2  start@review  runtime/logs/task-fix-gate-2-review.log\n",
    )
    .unwrap();

    // The lock held, as a live run holds it.
    let held = fs::File::open(&lock_path).unwrap();
    held.lock().unwrap();
    let said = cancel_ticket(
        &config,
        &root,
        "forge-demo-17",
        &plan_path,
        "fix-gate-2",
        "",
        false,
    )
    .expect_err("a live run holds it")
    .to_string();
    assert!(said.contains("held by a live run in 'review'"), "{said}");
    // Another ticket in the same root, not held, is fair.
    cancel_ticket(
        &config,
        &root,
        "forge-demo-17",
        &plan_path,
        "fix-gate-3",
        "",
        false,
    )
    .expect("queued, not held");
    held.unlock().unwrap();
    drop(held);

    // The lock free: the run died, the journal line is history, and the
    // reader may take the ticket back.
    cancel_ticket(
        &config,
        &root,
        "forge-demo-17",
        &plan_path,
        "fix-gate-2",
        "the run died",
        false,
    )
    .expect("nobody holds it now");
}

/// The walk is bounded by what can resolve without an item: a work-root
/// template that ignores the workspace is listed once however many
/// places render to it, and one naming a placeholder only an item can
/// fill is skipped rather than guessed (§FS-005-dispatch.15.1).
#[test]
fn a_shared_root_is_listed_once_and_an_item_template_is_skipped() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("widget");
    let mut widget = placement("widget", &root, Some("{project_root}/branches/{branch}"));
    widget.branches = vec![branch("a"), branch("b")];
    fs::create_dir_all(root.join("branches/a")).unwrap();
    fs::create_dir_all(root.join("branches/b")).unwrap();
    plant(&root.join("work"), "shared.rhei.md", "Shared");

    let mut projects = BTreeMap::new();
    projects.insert(
        "widget".to_string(),
        ProjectWorkConfig {
            root: Some("{root}/work".to_string()),
            ..ProjectWorkConfig::default()
        },
    );
    let ledger = Ledger {
        version: 1,
        pools: Default::default(),
        entries: BTreeMap::new(),
        starts: BTreeMap::new(),
        advances: BTreeMap::new(),
        waited: Default::default(),
        dismissed: Default::default(),
        processed: Default::default(),
    };
    let groups = enumerate_roots(
        &WorkConfig::default(),
        &BTreeMap::new(),
        &projects,
        std::slice::from_ref(&widget),
        &ledger,
    );
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].root, fs::canonicalize(root.join("work")).unwrap());
    assert_eq!(groups[0].plans.len(), 1, "one listing, one plan, no dupes");

    // A placeholder only an item can fill cannot resolve here.
    projects.insert(
        "widget".to_string(),
        ProjectWorkConfig {
            root: Some("{root}/work/{ticket}".to_string()),
            ..ProjectWorkConfig::default()
        },
    );
    let groups = enumerate_roots(
        &WorkConfig::default(),
        &BTreeMap::new(),
        &projects,
        std::slice::from_ref(&widget),
        &ledger,
    );
    assert!(groups.is_empty(), "{:?}", roots_of(&groups));
}

/// A branch workspace that is a symlink back to the checkout renders the
/// same work root under two names, and one directory is one operation —
/// the runtime's lock is on the directory, so two rows here would show
/// one run twice (§FS-005-dispatch.15). Groups collapse on the
/// directory, never on the spelling.
#[cfg(unix)]
#[test]
fn an_aliased_workspace_is_one_root_not_two() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("widget");
    let mut widget = placement("widget", &root, Some("{project_root}/branches/{branch}"));
    widget.branches = vec![branch("main")];
    plant(&root.join("panta"), "housekeeping.rhei.md", "Housekeeping");
    fs::create_dir_all(root.join("branches")).unwrap();
    std::os::unix::fs::symlink(&root, root.join("branches/main")).unwrap();

    let ledger = Ledger {
        version: 1,
        pools: Default::default(),
        entries: BTreeMap::new(),
        starts: BTreeMap::new(),
        advances: BTreeMap::new(),
        waited: Default::default(),
        dismissed: Default::default(),
        processed: Default::default(),
    };
    let groups = enumerate_roots(
        &WorkConfig::default(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        std::slice::from_ref(&widget),
        &ledger,
    );
    assert_eq!(groups.len(), 1, "{:?}", roots_of(&groups));
    assert_eq!(groups[0].plans.len(), 1);
}

/// The work root is read at three scopes and the innermost one written
/// answers (§FS-005-dispatch.6.1): a project's template displaces its
/// organization's, an organization's displaces the site's, and a scope that
/// writes none is not consulted. `ephor checkout` resolves through this same
/// function, so the tier lands once for both.
#[test]
fn the_innermost_work_root_written_answers_and_the_scopes_above_it_are_not_asked() {
    let site = WorkConfig {
        root: "{workspace}/site".to_string(),
        ..WorkConfig::default()
    };
    let organization = OrganizationWorkConfig {
        root: Some("{org_root}/org".to_string()),
        ..OrganizationWorkConfig::default()
    };
    let project = ProjectWorkConfig {
        root: Some("{root}/project".to_string()),
        ..ProjectWorkConfig::default()
    };

    assert_eq!(root_template(&site, None, None), "{workspace}/site");
    assert_eq!(
        root_template(&site, Some(&organization), None),
        "{org_root}/org",
        "an organization displaces the site"
    );
    assert_eq!(
        root_template(&site, Some(&organization), Some(&project)),
        "{root}/project",
        "a project displaces both"
    );
    assert_eq!(root_template(&site, None, Some(&project)), "{root}/project");
    // A tier that writes nothing is not an answer of its own.
    assert_eq!(
        root_template(
            &site,
            Some(&OrganizationWorkConfig::default()),
            Some(&ProjectWorkConfig::default())
        ),
        "{workspace}/site",
        "empty tiers leave the site's answer in force"
    );
}

/// A work root reaching above the project is written to *and* found: the
/// organization's root is one of the places the walk probes, so a plan laid
/// under an organization-tier `work.root` lands on the board and is swept
/// (§FS-005-dispatch.15.1). It is inside no checkout, which is why the
/// project's own places cannot answer for it.
#[test]
fn a_plan_under_an_organization_root_is_enumerated_and_one_with_no_answer_is_skipped() {
    let tmp = tempfile::tempdir().unwrap();
    let org_root = tmp.path().join("f");
    let mut widget = placement("widget", &tmp.path().join("widget"), None);
    widget.organization = Some(Organization {
        id: "foundation".to_string(),
        root: Some(org_root.clone()),
    });
    // Nothing of the project is on disk — only the organization's root is.
    plant(&org_root.join("panta"), "release.rhei.md", "The release");

    let mut organizations = BTreeMap::new();
    organizations.insert(
        "foundation".to_string(),
        OrganizationWorkConfig {
            root: Some("{org_root}/panta".to_string()),
            ..OrganizationWorkConfig::default()
        },
    );
    let ledger = Ledger {
        version: 1,
        pools: Default::default(),
        entries: BTreeMap::new(),
        starts: BTreeMap::new(),
        advances: BTreeMap::new(),
        waited: Default::default(),
        dismissed: Default::default(),
        processed: Default::default(),
    };
    let groups = enumerate_roots(
        &WorkConfig::default(),
        &organizations,
        &BTreeMap::new(),
        std::slice::from_ref(&widget),
        &ledger,
    );
    assert_eq!(groups.len(), 1, "{:?}", roots_of(&groups));
    assert_eq!(
        groups[0].root,
        fs::canonicalize(org_root.join("panta")).unwrap()
    );
    assert_eq!(groups[0].plans.len(), 1);
    assert_eq!(groups[0].plans[0].plan_id, "release");
    assert_eq!(groups[0].plans[0].project, "widget");

    // One organization root reached through two of its projects is one
    // execution root, not two: the runtime's lock is on the directory.
    let mut gadget = placement("gadget", &tmp.path().join("gadget"), None);
    gadget.organization = widget.organization.clone();
    let groups = enumerate_roots(
        &WorkConfig::default(),
        &organizations,
        &BTreeMap::new(),
        &[widget.clone(), gadget],
        &ledger,
    );
    assert_eq!(groups.len(), 1, "{:?}", roots_of(&groups));
    assert_eq!(groups[0].plans.len(), 1, "one directory, one listing");

    // An organization that declares no root answers no `{org_root}`, so
    // nothing was written through this template and nothing is looked for.
    let mut rootless = widget.clone();
    rootless.organization = Some(Organization {
        id: "foundation".to_string(),
        root: None,
    });
    let groups = enumerate_roots(
        &WorkConfig::default(),
        &organizations,
        &BTreeMap::new(),
        std::slice::from_ref(&rootless),
        &ledger,
    );
    assert!(groups.is_empty(), "{:?}", roots_of(&groups));
}

fn ticket(id: &str, state: &str) -> TicketStatus {
    TicketStatus {
        reading: Default::default(),
        running: false,
        queued: false,
        id: id.to_string(),
        recipe: "fix-gate".to_string(),
        title: "fix the red gate".to_string(),
        state: Some(state.to_string()),
        finished: false,
        cancelled: false,
        waiting: false,
        assignee: None,
        pinned: None,
        verdict: None,
        outcome_files: Vec::new(),
        asked: None,
    }
}

fn work_status(tickets: Vec<TicketStatus>) -> WorkStatus {
    WorkStatus {
        retired: Vec::new(),
        quiet: None,
        project: "widget".to_string(),
        root: PathBuf::from("/w/widget/panta"),
        plan_id: "forge-widget-42".to_string(),
        checkout: PathBuf::from("/w/widget"),
        plan: PathBuf::from("/w/widget/panta/forge-widget-42.rhei.md"),
        plans: Vec::new(),
        missing: false,
        tickets,
        workflows: 0,
        unread_workflows: 0,
        open_at: None,
        changes: Vec::new(),
        advance: None,
    }
}

/// A witnessed supervisor need not occur in ship's prerequisite ancestry
/// to lead the shared current-task reading (§FS-005-dispatch.15.2).
#[test]
fn issue258_current_finds_a_live_slot_outside_the_last_open_ancestry() {
    let mut supervisor = ticket("ticket", "supervising");
    supervisor.running = true;
    let specify = ticket("ticket.specify", "specify");
    let mut ship = ticket("ticket.ship", "ship");
    ship.reading.prior = vec![1];
    let tickets = vec![supervisor, specify, ship];
    let at = reading::current(&tickets).unwrap();
    assert_eq!(
        tickets[at].id, "ticket",
        "the live supervisor is outside ship's prerequisite ancestry"
    );
}

/// Controls for the live-slot repair: person waits still lead a running
/// supervisor, and absent such evidence the prerequisite-poll and last-open
/// recipe readings stay intact (§FS-005-dispatch.9, §FS-005-dispatch.15.2).
/// These already pass before the fix; they pin preservation, not the defect.
#[test]
fn issue258_current_preserves_person_waits_polls_idle_and_finished_readings() {
    let mut supervisor = ticket("ticket", "supervising");
    supervisor.running = true;
    let mut poll = ticket("ticket.poll", "awaiting-answer");
    poll.reading.polling = true;
    poll.reading.waiting_on = Some("author".to_string());
    let mut gate = ticket("ticket.gate", "needs-ruling");
    gate.waiting = true;
    let mut ship = ticket("ticket.ship", "ship");
    ship.reading.prior = vec![1];
    // A real gate leads even a declared person poll and a real live slot.
    let mut tickets = vec![supervisor, poll, gate, ship];
    assert_eq!(reading::current(&tickets), Some(2));
    tickets[2].finished = true;
    assert_eq!(reading::current(&tickets), Some(1));
    // With no live slot or person wait, the machine polling prerequisite leads.
    tickets[0].running = false;
    tickets[1].reading.waiting_on = None;
    assert_eq!(reading::current(&tickets), Some(1));
    // An unrelated machine poll does not change the idle last-open fallback.
    tickets[3].reading.prior.clear();
    assert_eq!(reading::current(&tickets), Some(3));
    // A claim alone does not make an earlier recipe ticket current.
    tickets[1].reading.polling = false;
    tickets[0].assignee = Some("somebody".to_string());
    assert_eq!(reading::current(&tickets), Some(3));
    // A finished task cannot displace unfinished work, even with a stale slot.
    tickets[0].finished = true;
    tickets[0].running = true;
    assert_eq!(reading::current(&tickets), Some(3));
    for task in &mut tickets {
        task.finished = true;
    }
    assert_eq!(reading::current(&tickets), None);
    assert!(work_status(tickets.clone()).badge(80).starts_with("✓"));
    tickets[3].cancelled = true;
    assert_eq!(reading::current(&tickets), None);
    assert_eq!(work_status(tickets).badge(80), "⊘ fix-gate · cancelled");
}

/// The work stands on a row per open ticket, and the one the runtime
/// parked stands first: it is the one part nobody else will move
/// (§FS-005-dispatch.9, §FS-005-dispatch.23). Each row names the ticket it
/// is, so cancelling on it takes back that one and not the plan's newest
/// (§FS-005-dispatch.16).
#[test]
fn every_open_ticket_gets_a_row_and_the_parked_one_leads() {
    let parked = TicketStatus {
        waiting: true,
        ..ticket("fix-gate-2", "ask")
    };
    let status = work_status(vec![ticket("fix-gate-1", "collect"), parked]);
    let lines = status.lines(60);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0].tone, Tone::Waiting);
    assert!(lines[0].said.contains("waiting on you"), "{lines:?}");
    assert_eq!(lines[0].ticket.as_deref(), Some("fix-gate-2"));
    assert_eq!(lines[1].tone, Tone::Going);
    assert_eq!(lines[1].said, "fix-gate · collect");
    assert_eq!(lines[1].ticket.as_deref(), Some("fix-gate-1"));
}

/// What is over is one row and not many: the whole record is the work
/// screen's, and a tree that grew a row per finished ticket would bury the
/// matters between them (§FS-005-dispatch.18, §FS-005-dispatch.23). It
/// carries no ticket, because there is nothing there to take back.
#[test]
fn a_plan_with_nothing_open_stands_on_one_row_for_what_it_decided() {
    let finished = |id: &str, verdict: &str| TicketStatus {
        finished: true,
        verdict: Some(verdict.to_string()),
        state: Some("done".to_string()),
        ..ticket(id, "done")
    };
    let status = work_status(vec![
        finished("fix-gate-1", "an older one"),
        finished("fix-gate-2", "the gate is green"),
    ]);
    let lines = status.lines(60);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].tone, Tone::Over);
    assert_eq!(lines[0].said, "fix-gate · the gate is green");
    assert_eq!(lines[0].ticket, None);

    // Taken back is a different kind of over, and the row says which.
    let taken_back = TicketStatus {
        finished: true,
        cancelled: true,
        ..ticket("fix-gate-1", "cancelled")
    };
    let cancelled = work_status(vec![taken_back]).lines(60);
    assert_eq!(cancelled[0].said, "fix-gate · cancelled");
    assert_eq!(cancelled[0].marker, "⊘");
}

/// A finished blocked outcome says it finished, on the badge and on the
/// row, never the verdict's imperative sentence alone; its first readable
/// file is the reason one open away (§FS-005-dispatch.23).
#[test]
fn a_finished_blocked_outcome_says_it_is_finished() {
    let file = |what: &str, problem: Option<&str>| runtime::human_gate::Artifact {
        name: format!("forge-widget-42.fix-gate-1 · finished blocked · {what}"),
        path: PathBuf::from(format!("/w/{what}.md")),
        problem: problem.map(String::from),
    };
    let blocked = TicketStatus {
        finished: true,
        verdict: Some("blocked — a person has to decide or do something first".to_string()),
        outcome_files: vec![file("verdict", None), file("result", None)],
        ..ticket("fix-gate-1", "done")
    };
    assert_eq!(blocked.outcome(60).as_deref(), Some("finished blocked"));
    assert_eq!(blocked.outcome_file(), Some(Path::new("/w/verdict.md")));
    let status = work_status(vec![blocked.clone()]);
    assert_eq!(status.lines(60)[0].said, "fix-gate · finished blocked");
    assert!(status.badge(60).contains("✓ fix-gate · finished blocked"));
    assert!(!status.badge(60).contains("a person has to decide"));

    // The verdict preferred over the result, the result where the verdict
    // cannot be read.
    let unreadable = TicketStatus {
        outcome_files: vec![file("verdict", Some("gone")), file("result", None)],
        ..blocked
    };
    assert_eq!(unreadable.outcome_file(), Some(Path::new("/w/result.md")));
}

/// An item that moved under its work says so on a row of its own: it is a
/// fact about the work and not about the matter (§FS-005-dispatch.5,
/// §FS-005-dispatch.23).
#[test]
fn an_item_that_moved_under_its_work_says_so_on_a_row_of_its_own() {
    let mut status = work_status(vec![ticket("fix-gate-1", "collect")]);
    status.changes = vec!["1 new message".to_string()];
    let lines = status.lines(60);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[1].tone, Tone::Stale);
    assert!(lines[1].said.contains("1 new message"), "{lines:?}");
    assert_eq!(lines[1].ticket, None);
}
// ---- the sweep behind autorun (§FS-005-dispatch.24) ----

/// A work root holding a plan, a machine, and whatever tickets are asked
/// for. `fix` runs, `needs-human` gates, `done` is over — the shipped
/// shape, narrowed to what the sweep has to tell apart.
fn due_root(root: &Path, tickets: &str) -> runtime::watch::RootPlans {
    fs::create_dir_all(root).unwrap();
    fs::write(
        root.join("states.yaml"),
        concat!(
            "name: m\n",
            "states:\n",
            "  collect:\n    agent: x\n",
            "  fix:\n    agent: x\n",
            "  needs-human:\n    gating: true\n",
            // A poll that resumes itself the moment a person answers: not
            // gating, and not agent work either (§FS-005-dispatch.24).
            "  plan-approval:\n    poll:\n      interval: 15m\n      waiting_on: author\n",
            "  done:\n    final: true\n",
        ),
    )
    .unwrap();
    fs::write(
        root.join("widget-42.rhei.md"),
        format!("# Rhei: t\n**States:** m\n\n## Tasks\n\n{tickets}"),
    )
    .unwrap();
    runtime::watch::RootPlans {
        root: root.to_path_buf(),
        plans: vec![runtime::watch::PlanRef {
            project: "widget".to_string(),
            plan_id: "widget-42".to_string(),
            path: root.join("widget-42.rhei.md"),
            item: Some("forge:widget/42".to_string()),
            title: "Widen the retry window".to_string(),
        }],
    }
}

/// Take and hold a work root's runtime lock, the way a live run holds it.
/// The handle is the run: dropping it lets the tree go.
fn hold(root: &Path) -> fs::File {
    fs::create_dir_all(root.join(".rhei")).unwrap();
    fs::write(root.join(".rhei/run.lock"), "").unwrap();
    let holder = fs::File::open(root.join(".rhei/run.lock")).unwrap();
    holder.lock().unwrap();
    holder
}

/// Wait until a released lock has actually come free. Closing the holder is
/// not always the instant the kernel releases it — the release rides on the
/// last reference to the open file going away, which can be deferred by a
/// millisecond under load — so this waits for the world to agree rather than
/// assuming it already does. Everything ephor does here reads the lock as it
/// is at the moment it asks (§FS-005-dispatch.15), which is what these cases
/// are about.
fn freed(config: &WorkConfig, root: &Path) {
    let since = std::time::Instant::now();
    while runtime::watch::live(config, root) {
        assert!(
            since.elapsed() < std::time::Duration::from_secs(5),
            "the run let go and the lock never came free"
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

fn ticket_at(id: &str, state: &str) -> String {
    format!("### Task {id}: do it\n**State:** {state}\n\nwork\n\n")
}

fn asking(recipes: &[&str]) -> BTreeMap<String, BTreeSet<String>> {
    BTreeMap::from([(
        "widget".to_string(),
        recipes.iter().map(|id| id.to_string()).collect(),
    )])
}

/// The same, for the workflow entries that asked to run themselves
/// (§FS-005-dispatch.28).
fn laying(entries: &[&str]) -> BTreeMap<String, BTreeSet<String>> {
    asking(entries)
}

/// A runner every machine has, so nothing here is refused for want of one.
fn work_config() -> WorkConfig {
    WorkConfig {
        runner: Some("sh".to_string()),
        ..WorkConfig::default()
    }
}

fn empty_ledger() -> Ledger {
    Ledger {
        version: 1,
        pools: Default::default(),
        entries: BTreeMap::new(),
        starts: BTreeMap::new(),
        advances: BTreeMap::new(),
        waited: Default::default(),
        dismissed: Default::default(),
        processed: Default::default(),
    }
}

fn issue_43_item() -> crate::feed::model::Item {
    crate::feed::model::Item {
        id: "forge:widget/42".to_string(),
        project: "widget".to_string(),
        source: "forge".to_string(),
        kind: crate::feed::model::ItemKind::Issue,
        role: None,
        title: "Place the work".to_string(),
        url: None,
        state: Some("open".to_string()),
        needs_response: true,
        updated_at: chrono::DateTime::parse_from_rfc3339("2026-09-16T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc),
        raw: serde_json::json!({}),
    }
}

/// The plan file a dispatch of [`issue_43_item`] writes: named from the
/// matter's id rather than spelled out here, so a stem that carries a digest of
/// that id is not a literal every reader of this file has to keep current
/// (§FS-005-dispatch.2).
fn issue_43_plan(project: &Path) -> PathBuf {
    project.join("panta").join(format!(
        "{}{}",
        plan::plan_id(&issue_43_item().id),
        plan::PLAN_SUFFIX
    ))
}

fn issue_43_dispatcher(root: &Path, ledger: Ledger) -> Dispatcher {
    let mut placements = BTreeMap::new();
    placements.insert("widget".to_string(), Some(placement("widget", root, None)));
    Dispatcher {
        reply_config: Default::default(),
        registry_doc: serde_json::json!({ "projects": [] }),
        global: work_config(),
        projects: BTreeMap::new(),
        organizations: BTreeMap::new(),
        placements,
        behind: BTreeMap::new(),
        rosters: BTreeMap::new(),
        workflows: BTreeMap::new(),
        actions: Vec::new(),
        project_actions: BTreeMap::new(),
        checkouts: BTreeMap::new(),
        notes: Vec::new(),
        journal: Journal::default(),
        ledger,
    }
}

fn issue_43_recipe(id: &str) -> Recipe {
    serde_json::from_value(serde_json::json!({
        "id": id,
        "description": format!("run {id}"),
        "state": "fix",
        "needs_checkout": false,
        "brief": format!("Run {id} for {{title}}.")
    }))
    .unwrap()
}

/// Every root retained on a recipe dispatch seeds the bounded reading after a
/// restart (§FS-005-dispatch.15.1). This exercises raw ledger provenance, so
/// the missing recipe `root` parser cannot mask discovery.
#[test]
fn issue_43_recorded_recipe_roots_are_all_enumerated() {
    let tmp = tempfile::tempdir().unwrap();
    let root_a = tmp.path().join("checkout/panta");
    let root_b = tmp.path().join("project/panta");
    let plan_id = "forge-widget-42";
    plant(&root_a, &format!("{plan_id}.rhei.md"), "checkout work");
    plant(&root_b, &format!("{plan_id}.rhei.md"), "project work");
    let item = issue_43_item();
    let dispatch = |ticket: &str, root: &Path| ledger::Dispatch {
        retired_at: None,
        reply_binding: None,
        reply_path: None,
        ticket: ticket.to_string(),
        recipe: ticket.trim_end_matches("-1").to_string(),
        at: Utc::now(),
        plan: None,
        root: Some(root.to_path_buf()),
        checkout: Some(root.parent().unwrap().to_path_buf()),
        branch: None,
        pools: Vec::new(),
        snapshot: Snapshot::of(&item),
    };
    let mut ledger = empty_ledger();
    ledger.entries.insert(
        item.id.clone(),
        Entry {
            retirements: Vec::new(),
            project: item.project.clone(),
            title: item.title.clone(),
            url: None,
            root: root_b.clone(),
            checkout: tmp.path().join("project"),
            branch: None,
            plan_id: plan_id.to_string(),
            plan: root_b.join(format!("{plan_id}.rhei.md")),
            dispatches: vec![dispatch("fix-1", &root_a), dispatch("sweep-1", &root_b)],
            pool: None,
        },
    );

    let groups = enumerate_roots(
        &WorkConfig::default(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &[],
        &ledger,
    );
    let roots: BTreeSet<PathBuf> = groups.into_iter().map(|group| group.root).collect();
    assert_eq!(
        roots,
        BTreeSet::from([canonical(&root_a), canonical(&root_b)]),
        "the item-level latest root must not hide an earlier committed root"
    );
}

/// A dispatch from before per-dispatch placement existed still reaches the
/// item's root; absence is a legacy fallback, not loss of the plan
/// (§FS-005-dispatch.4, §FS-005-dispatch.15.1).
#[test]
fn issue_43_legacy_dispatch_falls_back_to_the_item_root() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("legacy/panta");
    let plan_id = "forge-widget-42";
    plant(&root, &format!("{plan_id}.rhei.md"), "legacy work");
    let item = issue_43_item();
    let mut ledger = empty_ledger();
    ledger.entries.insert(
        item.id.clone(),
        Entry {
            retirements: Vec::new(),
            project: item.project.clone(),
            title: item.title.clone(),
            url: None,
            root: root.clone(),
            checkout: tmp.path().join("legacy"),
            branch: None,
            plan_id: plan_id.to_string(),
            plan: root.join(format!("{plan_id}.rhei.md")),
            dispatches: vec![ledger::Dispatch {
                retired_at: None,
                reply_binding: None,
                reply_path: None,
                ticket: "fix-1".to_string(),
                recipe: "fix".to_string(),
                at: Utc::now(),
                plan: None,
                root: None,
                checkout: None,
                branch: None,
                pools: Vec::new(),
                snapshot: Snapshot::of(&item),
            }],
            pool: None,
        },
    );

    let groups = enumerate_roots(
        &WorkConfig::default(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &[],
        &ledger,
    );
    assert_eq!(
        groups
            .into_iter()
            .map(|group| group.root)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([canonical(&root)])
    );
}

fn issue_43_multi_root_record() -> (tempfile::TempDir, Dispatcher, crate::feed::model::Item) {
    let tmp = tempfile::tempdir().unwrap();
    let root_a = tmp.path().join("checkout/panta");
    let root_b = tmp.path().join("project/panta");
    let plan_id = "forge-widget-42";
    let machine_a = WorkRoot::ensure(&root_a, &StateMachine::shipped()).unwrap();
    let machine_b = WorkRoot::ensure(&root_b, &StateMachine::shipped()).unwrap();
    let make_plan = |root: &WorkRoot, ticket: &str| {
        let path = root.plan_path(plan_id);
        Plan::create(
            &path,
            &root.machine,
            "Place the work",
            "dossier",
            &Ticket {
                id: ticket.to_string(),
                title: ticket.to_string(),
                state: "fix".to_string(),
                prior: None,
                target: None,
                model: None,
                body: "Do it.".to_string(),
            },
        )
        .save()
        .unwrap();
        path
    };
    let plan_a = make_plan(&machine_a, "answer-1");
    let plan_b = make_plan(&machine_b, "sweep-2");
    let item = issue_43_item();
    let mut ledger = empty_ledger();
    ledger.entries.insert(
        item.id.clone(),
        Entry {
            retirements: Vec::new(),
            project: item.project.clone(),
            title: item.title.clone(),
            url: None,
            root: root_b.clone(),
            checkout: tmp.path().join("project"),
            branch: None,
            plan_id: plan_id.to_string(),
            plan: plan_b,
            dispatches: vec![
                ledger::Dispatch {
                    retired_at: None,
                    reply_binding: None,
                    reply_path: None,
                    ticket: "answer-1".to_string(),
                    recipe: "answer".to_string(),
                    at: Utc::now(),
                    plan: None,
                    root: Some(root_a.clone()),
                    checkout: Some(tmp.path().join("checkout")),
                    branch: Some("fix/issue-42".to_string()),
                    pools: Vec::new(),
                    snapshot: Snapshot::of(&item),
                },
                ledger::Dispatch {
                    retired_at: None,
                    reply_binding: None,
                    reply_path: None,
                    ticket: "sweep-2".to_string(),
                    recipe: "sweep".to_string(),
                    at: Utc::now(),
                    plan: None,
                    root: Some(root_b.clone()),
                    checkout: Some(tmp.path().join("project")),
                    branch: None,
                    pools: Vec::new(),
                    snapshot: Snapshot::of(&item),
                },
            ],
            pool: None,
        },
    );
    let reply = runtime::results::reply_path(&root_a, plan_id);
    fs::create_dir_all(reply.parent().unwrap()).unwrap();
    fs::write(reply, "The checkout-local answer.\n").unwrap();
    let dispatcher = issue_43_dispatcher(tmp.path(), ledger);
    assert!(plan_a.is_file());
    (tmp, dispatcher, item)
}

/// Proposal lookup follows the dispatch root that holds the proposal instead
/// of the matter's latest item-level root (§FS-005-dispatch.15.1).
#[test]
fn issue_43_proposal_lookup_reaches_an_earlier_recorded_root() {
    let (_tmp, dispatcher, item) = issue_43_multi_root_record();
    let proposal = dispatcher
        .proposal(&item)
        .expect("the proposal in the checkout-local root");
    assert_eq!(proposal.text, "The checkout-local answer.");
    assert!(proposal.path.to_string_lossy().contains("checkout/panta"));
}

/// Cancellation resolves the ticket's recorded root instead of opening the
/// matter's latest plan (§FS-005-dispatch.15.1, §FS-005-dispatch.16).
#[test]
fn issue_43_cancellation_reaches_an_earlier_recorded_root() {
    let (_tmp, dispatcher, item) = issue_43_multi_root_record();
    let cancelled = dispatcher
        .cancel(&item.id, "answer-1", "no longer needed", true)
        .expect("the checkout-local ticket is found");
    assert_eq!(cancelled.ticket, "answer-1");
}

/// Make the next ledger store fail where it stages: the ledger's directory is
/// made read-only, so the writer cannot create its own temporary beside it. A
/// temporary planted at a fixed name no longer does it, because a writer stages
/// through a name of its own and leaves any other alone
/// (§FS-005-dispatch.4.1). The guard makes the directory writable again.
struct ReadOnlyLedgerDir(PathBuf);

impl ReadOnlyLedgerDir {
    fn of(ledger_path: &Path) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let dir = ledger_path.parent().unwrap().to_path_buf();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
        ReadOnlyLedgerDir(dir)
    }

    /// The prefix of every temporary a store stages beside the ledger.
    fn staged(ledger_path: &Path) -> String {
        ledger_path
            .with_file_name(".work.json.")
            .display()
            .to_string()
    }
}

impl Drop for ReadOnlyLedgerDir {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
    }
}

/// Upgrading a recipe record and dispatching elsewhere preserves the old
/// placement, including when the first attempt is rolled back. A fresh
/// reader finds both plans and cancellation selects the old plan
/// (§FS-005-dispatch.4, §FS-005-dispatch.15.1, §FS-005-dispatch.16).
#[test]
fn issue_43_legacy_placement_survives_dispatch_and_failed_batch_save() {
    let tmp = tempfile::tempdir().unwrap();
    let ledger_path = tmp.path().join("state/work.json");
    let _ledger_path = ledger::use_test_path(ledger_path.clone());
    let project = tmp.path().join("widget");
    fs::create_dir_all(&project).unwrap();
    let item = issue_43_item();
    let mut dispatcher = issue_43_dispatcher(&project, empty_ledger());
    dispatcher
        .dispatch(&item, &issue_43_recipe("first"), None, false)
        .unwrap();
    dispatcher.save().unwrap();

    // Serialize exactly the legacy format: only the item carries placement.
    let mut legacy = serde_json::to_value(&dispatcher.ledger).unwrap();
    legacy["entries"][&item.id]["branch"] = serde_json::json!("fix/old");
    let dispatch = legacy["entries"][&item.id]["dispatches"][0]
        .as_object_mut()
        .unwrap();
    for field in ["root", "checkout", "branch"] {
        dispatch.remove(field);
    }
    fs::write(&ledger_path, serde_json::to_vec_pretty(&legacy).unwrap()).unwrap();
    let before_ledger = fs::read(&ledger_path).unwrap();
    let old_root = project.join("panta");
    let old_plan = issue_43_plan(&project);
    let before_plan = fs::read(&old_plan).unwrap();
    let mut dispatcher = issue_43_dispatcher(&project, ledger::load().unwrap());
    let before_memory = serde_json::to_value(&dispatcher.ledger).unwrap();
    let mut next = issue_43_recipe("second");
    let next_root = project.join("new-panta");
    next.root = Some(next_root.to_string_lossy().into_owned());

    // Multiple unsaved hand-offs share the original, unmaterialized ledger.
    let read_only = ReadOnlyLedgerDir::of(&ledger_path);
    dispatcher.dispatch(&item, &next, None, false).unwrap();
    dispatcher.dispatch(&item, &next, None, false).unwrap();
    let error = dispatcher.save().unwrap_err().to_string();
    drop(read_only);
    assert!(
        error.contains(&format!(
            "Cannot write {}",
            ReadOnlyLedgerDir::staged(&ledger_path)
        )),
        "{error}"
    );
    assert_eq!(
        serde_json::to_value(&dispatcher.ledger).unwrap(),
        before_memory
    );
    assert_eq!(fs::read(&ledger_path).unwrap(), before_ledger);
    assert_eq!(fs::read(&old_plan).unwrap(), before_plan);
    assert!(!next_root.exists(), "the failed batch left its new root");

    dispatcher.dispatch(&item, &next, None, false).unwrap();
    dispatcher.save().unwrap();
    let fresh = issue_43_dispatcher(&project, ledger::load().unwrap());
    let entry = &fresh.ledger.entries[&item.id];
    assert_eq!(entry.root, next_root);
    let old = &entry.dispatches[0];
    assert_eq!(old.root.as_ref(), Some(&old_root));
    assert_eq!(old.checkout.as_ref(), Some(&project));
    assert_eq!(old.branch.as_deref(), Some("fix/old"));
    let status = status_of_entry(&fresh.global, entry, Some(&item));
    assert!(!status.missing);
    assert_eq!(status.plans.len(), 2);
    assert_eq!(status.plans[0].path, old_plan);
    assert_eq!(status.plans[0].checkout, project);
    assert_eq!(status.plans[0].branch.as_deref(), Some("fix/old"));
    assert_eq!(
        status
            .tickets
            .iter()
            .map(|ticket| ticket.id.as_str())
            .collect::<Vec<_>>(),
        ["first-1", "second-1"]
    );
    let roots = enumerate_roots(
        &fresh.global,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &[],
        &fresh.ledger,
    );
    assert_eq!(
        roots
            .into_iter()
            .map(|group| group.root)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([canonical(&old_root), canonical(&next_root)])
    );
    let cancelled = fresh
        .cancel(&item.id, "first-1", "no longer needed", true)
        .unwrap();
    assert_eq!(cancelled.plan, old_plan);
    assert_eq!(cancelled.ticket, "first-1");
}

/// A workflow's old root field is not evidence of complete provenance.
/// Legacy branches still guard runs, but an explicitly branchless new
/// dispatch must not inherit a later item-level branch
/// (§FS-005-dispatch.4, §FS-005-dispatch.30).
#[test]
fn issue_43_legacy_workflow_branch_guard_distinguishes_new_branchless_work() {
    let tmp = tempfile::tempdir().unwrap();
    let checkout = tmp.path().join("checkout");
    let root = checkout.join("panta");
    let group = laid_root(&root, "fix-issue", &[&ticket_at("ticket", "open")]);
    fs::create_dir_all(checkout.join(".git")).unwrap();
    fs::write(checkout.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let mut value = serde_json::to_value(laid_ledger(&root, "fix-issue")).unwrap();
    let entry = &mut value["entries"]["forge:widget/42"];
    entry["branch"] = serde_json::json!("fix/old");
    entry["dispatches"][0]["root"] = serde_json::json!(root);
    let mut ledger: Ledger = serde_json::from_value(value).unwrap();
    let read = |ledger: &Ledger, reach| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&[]),
            &laying(&["fix-issue"]),
            ledger,
            Utc::now(),
            reach,
        )
    };
    assert_eq!(branch_of(&ledger, &root), Some("fix/old"));
    assert!(read(&ledger, Reach::Sweep).is_empty());
    let due = read(&ledger, Reach::Key(Some("forge:widget/42")));
    assert_eq!(due.len(), 1);
    let refusal = due[0].refusal.as_deref().unwrap();
    assert!(
        refusal.contains("main") && refusal.contains("fix/old"),
        "{refusal}"
    );

    // Returning the checkout to the recorded branch removes only that guard.
    fs::write(checkout.join(".git/HEAD"), "ref: refs/heads/fix/old\n").unwrap();
    assert_eq!(read(&ledger, Reach::Sweep).len(), 1);

    // The new writer always records a checkout even when branch is None.
    fs::write(checkout.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let entry = ledger.entries.get_mut("forge:widget/42").unwrap();
    entry.dispatches[0].checkout = Some(checkout);
    entry.retain_dispatch_placements();
    assert_eq!(entry.dispatches[0].branch(entry), None);
    assert_eq!(branch_of(&ledger, &root), None);
    assert_eq!(read(&ledger, Reach::Sweep).len(), 1);
    let due = read(&ledger, Reach::Key(Some("forge:widget/42")));
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].refusal, None);
    assert_eq!(due[0].plans, ["forge-widget-42-fix-issue"]);
}

/// A failed ledger commit restores the first pre-image of a repeated append
/// batch and the loaded in-memory ledger (§FS-005-dispatch.4).
#[test]
fn issue_43_failed_save_rolls_back_append_batch_and_memory() {
    let tmp = tempfile::tempdir().unwrap();
    let ledger_path = tmp.path().join("state/work.json");
    let _ledger_path = ledger::use_test_path(ledger_path.clone());
    let project = tmp.path().join("widget");
    fs::create_dir_all(&project).unwrap();
    let _reply_directory = crate::replies::storage::use_test_directory(tmp.path().join("replies"));
    let mut item = issue_43_item();
    item.raw = crate::replies::storage::tests::item().raw;
    let mut dispatcher = issue_43_dispatcher(&project, empty_ledger());
    dispatcher.reply_config = serde_json::from_value(serde_json::json!({"projects":{"widget":{"providers":[{"provider":item.source,"user":"me"}]}}})).unwrap();

    dispatcher
        .dispatch(&item, &issue_43_recipe("first"), None, false)
        .unwrap();
    dispatcher.save().unwrap();
    let prior = dispatcher.ledger.entries[&item.id].dispatches[0].clone();
    let prior_path = prior
        .reply_path
        .as_ref()
        .expect("a request advertises its own output");
    assert_eq!(prior.reply_binding.as_ref().unwrap().path, *prior_path);
    fs::create_dir_all(prior_path.parent().unwrap()).unwrap();
    fs::write(prior_path, b"Previous reply\nwith exact bytes\n").unwrap();
    let prior_bytes = fs::read(prior_path).unwrap();
    dispatcher
        .dispatch(&item, &issue_43_recipe("previous"), None, false)
        .unwrap();
    dispatcher.save().unwrap();
    let prior_outputs: Vec<_> = dispatcher.ledger.entries[&item.id]
        .dispatches
        .iter()
        .map(|dispatch| {
            let path = dispatch.reply_path.clone().unwrap();
            let binding = dispatch.reply_binding.clone().unwrap();
            assert_eq!(binding.path, path);
            if !path.exists() {
                fs::write(&path, b"Other prior request bytes\n").unwrap();
            }
            (binding, path.clone(), fs::read(path).unwrap())
        })
        .collect();
    let committed_ledger = serde_json::to_value(&dispatcher.ledger).unwrap();
    let plan_path = issue_43_plan(&project);
    let committed_plan = fs::read(&plan_path).unwrap();

    let read_only = ReadOnlyLedgerDir::of(&ledger_path);
    dispatcher
        .dispatch(&item, &issue_43_recipe("second"), None, false)
        .unwrap();
    dispatcher
        .dispatch(&item, &issue_43_recipe("third"), None, false)
        .unwrap();
    let error = dispatcher
        .save()
        .expect_err("the ledger store is forced to fail");
    drop(read_only);
    assert!(error.to_string().contains("Cannot write"));
    assert_eq!(fs::read(&plan_path).unwrap(), committed_plan);
    assert_eq!(fs::read(prior_path).unwrap(), prior_bytes);
    let restored = &dispatcher.ledger.entries[&item.id].dispatches[0];
    assert_eq!(restored.reply_binding, prior.reply_binding);
    assert_eq!(restored.reply_path, prior.reply_path);
    for ((binding, path, bytes), dispatch) in prior_outputs
        .iter()
        .zip(&dispatcher.ledger.entries[&item.id].dispatches)
    {
        assert_eq!(dispatch.reply_binding.as_ref(), Some(binding));
        assert_eq!(dispatch.reply_path.as_ref(), Some(path));
        assert_eq!(fs::read(path).unwrap(), *bytes);
    }
    assert_eq!(
        serde_json::to_value(&dispatcher.ledger).unwrap(),
        committed_ledger,
        "an unsaved batch must not remain in memory"
    );
}

/// A top-level symlink is one journal image: rollback restores its exact raw
/// destination and the bytes a hand-off can change through it, without
/// treating the link as a directory (§FS-005-dispatch.4).
#[cfg(unix)]
#[test]
fn issue_43_path_image_restores_a_symlink_and_its_file_referent() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    fs::create_dir_all(&root).unwrap();
    let target = tmp.path().join("machine.yaml");
    fs::write(&target, "name: before\n").unwrap();
    let destination = PathBuf::from("../machine.yaml");
    let link = root.join("states.yaml");
    std::os::unix::fs::symlink(&destination, &link).unwrap();

    let image = PathImage::capture(&link).unwrap();
    fs::write(&target, "name: damaged\n").unwrap();
    fs::remove_file(&link).unwrap();
    fs::write(&link, "not a link\n").unwrap();
    image.restore(&link).unwrap();

    assert!(fs::symlink_metadata(&link)
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(fs::read_link(&link).unwrap(), destination);
    assert_eq!(fs::read(&target).unwrap(), b"name: before\n");
}

/// A rollback error retains the ledger-store failure and names the exact path
/// it could not restore (§FS-005-dispatch.4).
#[cfg(unix)]
#[test]
fn issue_43_cleanup_failure_keeps_save_error_and_names_the_path() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempfile::tempdir().unwrap();
    let ledger_path = tmp.path().join("state/work.json");
    let _ledger_path = ledger::use_test_path(ledger_path.clone());
    let project = tmp.path().join("widget");
    fs::create_dir_all(&project).unwrap();
    let item = issue_43_item();
    let mut dispatcher = issue_43_dispatcher(&project, empty_ledger());

    dispatcher
        .dispatch(&item, &issue_43_recipe("first"), None, false)
        .unwrap();
    dispatcher.save().unwrap();
    dispatcher
        .dispatch(&item, &issue_43_recipe("second"), None, false)
        .unwrap();

    let root = project.join("panta");
    let plan_path = issue_43_plan(&project);
    fs::set_permissions(&plan_path, fs::Permissions::from_mode(0o444)).unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o555)).unwrap();
    let read_only = ReadOnlyLedgerDir::of(&ledger_path);

    let error = dispatcher
        .save()
        .expect_err("the ledger store and rollback are forced to fail")
        .to_string();
    drop(read_only);

    fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();
    fs::set_permissions(&plan_path, fs::Permissions::from_mode(0o644)).unwrap();

    let save_error = format!("Cannot write {}", ReadOnlyLedgerDir::staged(&ledger_path));
    assert!(
        error.contains(&save_error),
        "the cleanup diagnostic lost the original save error: {error}"
    );
    assert!(
        error.contains(&plan_path.display().to_string()),
        "the cleanup diagnostic did not name {}: {error}",
        plan_path.display()
    );
}

fn candidate(id: &str, project: &str) -> Due {
    Due {
        project: project.to_string(),
        projects: vec![project.to_string()],
        root: PathBuf::from(format!("/{id}")),
        checkout: PathBuf::from("/"),
        plans: vec![id.to_string()],
        tickets: vec![format!("{id}.fix-1")],
        item: Some(id.to_string()),
        items: vec![id.to_string()],
        held_by: None,
        refusal: None,
        private: None,
        excluded: None,
        person: None,
        rested: None,
        verdict: None,
    }
}

/// The ceilings a capacity test reads: a site number and the per-project
/// numbers, with no organization tier — the shape every configuration written
/// before that tier existed still has.
fn site_and_projects(site: Option<usize>, projects: BTreeMap<String, usize>) -> Ceilings {
    Ceilings {
        site: Limits {
            concurrent: site,
            active: None,
        },
        site_as_configured: site,
        projects: flight_ceilings(projects),
        ..Ceilings::default()
    }
}

/// A scope bounding roots in flight and nothing else — every ceiling written
/// before there was a working one (§FS-005-dispatch.24).
fn flight(limit: usize) -> Limits {
    Limits {
        concurrent: Some(limit),
        active: None,
    }
}

fn flight_ceilings(projects: BTreeMap<String, usize>) -> BTreeMap<String, Limits> {
    projects
        .into_iter()
        .map(|(project, limit)| (project, flight(limit)))
        .collect()
}

/// Live roots that are all being worked, which is what a capacity test about
/// the flight ceilings alone assumes of them (§FS-005-dispatch.24).
fn working(live: usize) -> Counts {
    Counts {
        live,
        active: live,
        parked: 0,
        polling: 0,
    }
}

fn working_each(projects: BTreeMap<String, usize>) -> BTreeMap<String, Counts> {
    projects
        .into_iter()
        .map(|(project, live)| (project, working(live)))
        .collect()
}

#[test]
fn zero_pauses_autorun_and_omission_is_unlimited() {
    let unlimited = Capacity::new(
        site_and_projects(None, BTreeMap::new()),
        LiveRuns::default(),
    );
    assert!(unlimited.refusal(&["widget".to_string()]).is_none());

    let paused = Capacity::new(
        site_and_projects(Some(0), BTreeMap::new()),
        LiveRuns::default(),
    );
    assert!(paused
        .refusal(&["widget".to_string()])
        .is_some_and(|why| why.contains("global work.max_concurrent 0")));
}

#[test]
fn a_project_ceiling_is_additional_to_the_aggregate_ceiling() {
    let live = LiveRuns {
        global: working(1),
        projects: working_each(BTreeMap::from([("widget".to_string(), 1)])),
        ..LiveRuns::default()
    };
    let capacity = Capacity::new(
        site_and_projects(Some(3), BTreeMap::from([("widget".to_string(), 1)])),
        live,
    );
    assert!(capacity
        .refusal(&["widget".to_string()])
        .is_some_and(|why| why.contains("projects.widget.work.max_concurrent 1")));
    assert!(capacity.refusal(&["another".to_string()]).is_none());
}

/// §FS-005-dispatch.24: the organization tier sits between the two that were
/// there, binds the sum of its projects' live roots, and reaches no project
/// the registry left outside it.
#[test]
fn an_organization_ceiling_binds_the_sum_of_its_projects_and_nobody_else() {
    let ceilings = Ceilings {
        site: flight(9),
        site_as_configured: Some(9),
        organizations: BTreeMap::from([("acme".to_string(), 1)]),
        projects: BTreeMap::new(),
        membership: BTreeMap::from([
            ("widget".to_string(), "acme".to_string()),
            ("gadget".to_string(), "acme".to_string()),
        ]),
    };
    let live = LiveRuns {
        global: working(1),
        organizations: BTreeMap::from([("acme".to_string(), 1)]),
        projects: working_each(BTreeMap::from([("widget".to_string(), 1)])),
    };
    let capacity = Capacity::new(ceilings, live);
    // The live root is `widget`'s, and it is `gadget` that is refused: the
    // ceiling is over the organization's total, not over one project.
    assert!(capacity.refusal(&["gadget".to_string()]).is_some_and(
        |why| why.contains("organizations.acme.work.max_concurrent 1 is full (1 live run(s))")
    ));
    // A project the registry puts in no organization is under no organization
    // ceiling.
    assert!(capacity.refusal(&["outsider".to_string()]).is_none());
}

/// §FS-005-dispatch.24: the outermost full ceiling is the reason, so a reader
/// is never told about an inner one while a wider one was the real bound.
#[test]
fn the_outermost_full_ceiling_is_the_reason_a_root_is_passed_over() {
    let ceilings = Ceilings {
        site: flight(1),
        site_as_configured: Some(1),
        organizations: BTreeMap::from([("acme".to_string(), 1)]),
        projects: BTreeMap::from([("widget".to_string(), flight(1))]),
        membership: BTreeMap::from([("widget".to_string(), "acme".to_string())]),
    };
    let full = LiveRuns {
        global: working(1),
        organizations: BTreeMap::from([("acme".to_string(), 1)]),
        projects: working_each(BTreeMap::from([("widget".to_string(), 1)])),
    };
    let every_one = Capacity::new(ceilings, full);
    assert!(every_one
        .refusal(&["widget".to_string()])
        .is_some_and(|why| why.contains("global work.max_concurrent 1")));

    let roomy_site = Ceilings {
        site: flight(9),
        site_as_configured: Some(9),
        organizations: BTreeMap::from([("acme".to_string(), 1)]),
        projects: BTreeMap::from([("widget".to_string(), flight(1))]),
        membership: BTreeMap::from([("widget".to_string(), "acme".to_string())]),
    };
    let capacity = Capacity::new(
        roomy_site,
        LiveRuns {
            global: working(1),
            organizations: BTreeMap::from([("acme".to_string(), 1)]),
            projects: working_each(BTreeMap::from([("widget".to_string(), 1)])),
        },
    );
    assert!(capacity
        .refusal(&["widget".to_string()])
        .is_some_and(|why| why.contains("organizations.acme.work.max_concurrent 1")));
}

/// §FS-005-dispatch.24: a project ceiling above the one over it is named, and
/// nothing is rewritten — the organization total still binds afterwards.
#[test]
fn an_inverted_ceiling_is_named_and_the_ceiling_above_it_still_binds() {
    let ceilings = Ceilings {
        site: flight(2),
        site_as_configured: Some(2),
        organizations: BTreeMap::from([("acme".to_string(), 1)]),
        projects: BTreeMap::from([("widget".to_string(), flight(4))]),
        membership: BTreeMap::from([("widget".to_string(), "acme".to_string())]),
    };
    let said = ceilings.inversions();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(
        said[0].contains("projects.widget.work.max_concurrent 4")
            && said[0].contains("organizations.acme.work.max_concurrent 1"),
        "{said:?}"
    );
    assert!(
        said[1].contains("projects.widget.work.max_concurrent 4")
            && said[1].contains("global work.max_concurrent 2"),
        "{said:?}"
    );
    // The project's number is not rewritten, and the warning is not a licence:
    // one live root fills the organization and the next start is refused.
    assert_eq!(ceilings.projects["widget"].concurrent, Some(4));
    let capacity = Capacity::new(
        ceilings,
        LiveRuns {
            global: working(1),
            organizations: BTreeMap::from([("acme".to_string(), 1)]),
            projects: working_each(BTreeMap::from([("widget".to_string(), 1)])),
        },
    );
    assert!(capacity
        .refusal(&["widget".to_string()])
        .is_some_and(|why| why.contains("organizations.acme.work.max_concurrent 1")));
}

/// §FS-005-dispatch.24: `--max-concurrent` narrows one sweep on purpose, so a
/// project ceiling it happens to exceed is not a configuration written the
/// wrong way round and is not said to be one.
#[test]
fn a_one_sweep_aggregate_override_is_not_an_inverted_configuration() {
    let narrowed = Ceilings {
        site: flight(1),
        site_as_configured: Some(4),
        projects: BTreeMap::from([("widget".to_string(), flight(2))]),
        ..Ceilings::default()
    };
    assert!(narrowed.inversions().is_empty());
    // The flag still binds the sweep, which is the half that is not a note.
    let capacity = Capacity::new(
        narrowed,
        LiveRuns {
            global: working(1),
            ..LiveRuns::default()
        },
    );
    assert!(capacity
        .refusal(&["widget".to_string()])
        .is_some_and(|why| why.contains("global work.max_concurrent 1")));
}

/// §FS-005-dispatch.24: a ceiling of `0` above is a pause somebody wrote on
/// purpose, not a budget a project can be above — so a site or organization
/// paused over projects that keep their own numbers is said nothing about.
/// This is what keeps a configuration that never heard of the tier silent.
#[test]
fn a_paused_ceiling_above_a_project_is_not_a_pair_written_the_wrong_way_round() {
    let paused_site = site_and_projects(Some(0), BTreeMap::from([("widget".to_string(), 1)]));
    assert!(paused_site.inversions().is_empty(), "{:?}", paused_site);
    // The pause still refuses, which is the half that is not a note.
    let capacity = Capacity::new(paused_site, LiveRuns::default());
    assert!(capacity
        .refusal(&["widget".to_string()])
        .is_some_and(|why| why.contains("global work.max_concurrent 0")));

    let paused_organization = Ceilings {
        site: flight(4),
        site_as_configured: Some(4),
        organizations: BTreeMap::from([("acme".to_string(), 0)]),
        projects: BTreeMap::from([("widget".to_string(), flight(2))]),
        membership: BTreeMap::from([("widget".to_string(), "acme".to_string())]),
    };
    assert!(
        paused_organization.inversions().is_empty(),
        "{:?}",
        paused_organization
    );
    let capacity = Capacity::new(paused_organization, LiveRuns::default());
    assert!(capacity
        .refusal(&["widget".to_string()])
        .is_some_and(|why| why.contains("organizations.acme.work.max_concurrent 0 is full")));
}

/// §FS-005-dispatch.24: ceilings written the right way round say nothing, and
/// an omitted one cannot be inverted.
#[test]
fn ceilings_written_the_right_way_round_are_said_nothing_about() {
    let nested = Ceilings {
        site: flight(4),
        site_as_configured: Some(4),
        organizations: BTreeMap::from([("acme".to_string(), 3)]),
        projects: BTreeMap::from([("widget".to_string(), flight(2))]),
        membership: BTreeMap::from([("widget".to_string(), "acme".to_string())]),
    };
    assert!(nested.inversions().is_empty());
    let unlimited = site_and_projects(None, BTreeMap::from([("widget".to_string(), 9)]));
    assert!(unlimited.inversions().is_empty());
}

#[test]
fn failed_and_immediately_finished_starts_leave_the_slot_available() {
    let mut capacity = Capacity::new(
        site_and_projects(Some(1), BTreeMap::new()),
        LiveRuns::default(),
    );
    // A failed start never calls `started`; an immediately finished or
    // already-dead start records `false`. Neither consumes the slot.
    let projects = ["widget".to_string()];
    assert!(capacity.refusal(&projects).is_none());
    capacity.started(&projects, false);
    assert!(capacity.refusal(&projects).is_none());
    capacity.started(&projects, true);
    assert!(capacity.refusal(&projects).is_some());
}

#[test]
fn existing_live_roots_consume_global_and_project_capacity() {
    let tmp = tempfile::tempdir().unwrap();
    let mut widget = due_root(
        &tmp.path().join("widget/panta"),
        &ticket_at("fix-gate-1", "collect"),
    );
    widget.plans[0].project = "widget".to_string();
    let mut other = due_root(
        &tmp.path().join("other/panta"),
        &ticket_at("fix-gate-1", "collect"),
    );
    other.plans[0].project = "other".to_string();
    fs::create_dir_all(widget.root.join(".rhei")).unwrap();
    fs::write(widget.root.join(".rhei/run.lock"), "").unwrap();
    let holder = fs::File::open(widget.root.join(".rhei/run.lock")).unwrap();
    holder.lock().unwrap();

    let live = LiveRuns::read(
        &work_config(),
        &[widget, other],
        &BTreeMap::from([("widget".to_string(), "acme".to_string())]),
    );
    assert_eq!(live.global, working(1));
    assert_eq!(live.projects.get("widget"), Some(&working(1)));
    assert_eq!(live.projects.get("other"), None);
    // The one live root spends one of its organization's slots too
    // (§FS-005-dispatch.24).
    assert_eq!(live.organizations.get("acme"), Some(&1));
    drop(holder);
}

/// §FS-005-dispatch.24: a root holding plans from two projects of one
/// organization spends one of that organization's slots rather than two —
/// the slot is the live run, and there is one of those.
#[test]
fn a_live_root_spanning_two_projects_of_one_organization_spends_one_slot() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("shared/panta");
    let mut shared = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    let second = root.join("gadget-7.rhei.md");
    fs::write(
        &second,
        format!(
            "# Rhei: g\n**States:** m\n\n## Tasks\n\n{}",
            ticket_at("fix-gate-1", "collect")
        ),
    )
    .unwrap();
    shared.plans.push(runtime::watch::PlanRef {
        project: "gadget".to_string(),
        plan_id: "gadget-7".to_string(),
        path: second,
        item: Some("forge:gadget/7".to_string()),
        title: "The sibling project's plan".to_string(),
    });
    fs::create_dir_all(root.join(".rhei")).unwrap();
    fs::write(root.join(".rhei/run.lock"), "").unwrap();
    let holder = fs::File::open(root.join(".rhei/run.lock")).unwrap();
    holder.lock().unwrap();

    let live = LiveRuns::read(
        &work_config(),
        &[shared],
        &BTreeMap::from([
            ("widget".to_string(), "acme".to_string()),
            ("gadget".to_string(), "acme".to_string()),
        ]),
    );
    assert_eq!(live.global, working(1));
    // Each project holding a plan on the root spends one of its own slots …
    assert_eq!(live.projects.get("widget"), Some(&working(1)));
    assert_eq!(live.projects.get("gadget"), Some(&working(1)));
    // … and the one organization holding both spends one, not two.
    assert_eq!(live.organizations.get("acme"), Some(&1));
    drop(holder);
}

/// The ticket's measured case: two roots live, one of them a script waiting
/// on an author. It fills a roots-in-flight slot, because it exists, and
/// leaves the agent slot for work that would actually spend something
/// (§FS-005-dispatch.24).
#[test]
fn a_root_parked_on_a_person_holds_its_flight_slot_and_frees_its_agent_slot() {
    let tmp = tempfile::tempdir().unwrap();
    let hold = |root: &Path| {
        fs::create_dir_all(root.join(".rhei")).unwrap();
        fs::write(root.join(".rhei/run.lock"), "").unwrap();
        let holder = fs::File::open(root.join(".rhei/run.lock")).unwrap();
        holder.lock().unwrap();
        holder
    };
    let waiting = due_root(
        &tmp.path().join("waiting/panta"),
        &ticket_at("fix-gate-1", "plan-approval"),
    );
    let working = due_root(
        &tmp.path().join("working/panta"),
        &ticket_at("fix-gate-1", "fix"),
    );
    // The working root's run says which ticket it holds; the parked one's
    // says nothing, because its poll takes no slot.
    fs::create_dir_all(working.root.join("runtime")).unwrap();
    fs::write(
        working.root.join("runtime/transitions.log"),
        "2026-08-14T10:00:00Z  fix-gate-1  start@fix  runtime/logs/task-fix-gate-1-fix.log\n",
    )
    .unwrap();
    let held = [hold(&waiting.root), hold(&working.root)];

    let live = LiveRuns::read(&work_config(), &[waiting, working], &BTreeMap::new());
    assert_eq!(
        live.global,
        Counts {
            live: 2,
            active: 1,
            parked: 1,
            polling: 0
        }
    );
    assert_eq!(live.global.parked, 1);
    assert_eq!(
        live.projects.get("widget"),
        Some(&Counts {
            live: 2,
            active: 1,
            parked: 1,
            polling: 0
        })
    );

    // Two ceilings of one, and they answer differently: the flight ceiling
    // is full and the agent ceiling has the parked root's slot to give.
    let both = Capacity::new(
        Ceilings {
            site: Limits {
                concurrent: Some(2),
                active: Some(2),
            },
            site_as_configured: Some(2),
            ..Ceilings::default()
        },
        LiveRuns::read(&work_config(), &[], &BTreeMap::new()),
    );
    assert!(both.refusal(&["widget".to_string()]).is_none());
    let full = Capacity::new(
        Ceilings {
            site: Limits {
                concurrent: Some(2),
                active: Some(2),
            },
            site_as_configured: Some(2),
            ..Ceilings::default()
        },
        live,
    );
    assert!(full
        .refusal(&["widget".to_string()])
        .is_some_and(|why| why.contains("global work.max_concurrent 2 is full (2 live run(s))")));
    let roomier = Capacity::new(
        Ceilings {
            site: Limits {
                concurrent: Some(4),
                active: Some(2),
            },
            site_as_configured: Some(4),
            ..Ceilings::default()
        },
        LiveRuns::read(&work_config(), &[], &BTreeMap::new()),
    );
    assert!(roomier.refusal(&["widget".to_string()]).is_none());
    drop(held);
}

/// Move a root made by [`due_root`] onto a release-tag poll every half hour,
/// between its attempts: the machine learns the poll, the ticket sits in it,
/// and the run's journal says its last attempt let go (§FS-005-dispatch.24.4).
fn polling_root(root: &Path) -> runtime::watch::RootPlans {
    let group = due_root(root, &ticket_at("fix-gate-1", "holding"));
    let states = root.join("states.yaml");
    let machine = fs::read_to_string(&states).unwrap();
    fs::write(
        &states,
        machine.replace(
            "  done:\n",
            "  holding:\n    program: [\"bash\", \"ship-pr.sh\", \"hold\"]\n    \
             poll:\n      interval: 30m\n      max_attempts: 672\n  done:\n",
        ),
    )
    .unwrap();
    fs::create_dir_all(root.join("runtime")).unwrap();
    fs::write(
        root.join("runtime/transitions.log"),
        concat!(
            "2026-10-21T10:00:00Z  fix-gate-1  start@holding  ",
            "runtime/logs/task-fix-gate-1-holding.log\n",
            "2026-10-21T10:00:05Z  fix-gate-1  end@holding  ",
            "runtime/logs/task-fix-gate-1-holding.log  exit=1,duration=5s,outcome=waiting\n",
        ),
    )
    .unwrap();
    group
}

/// A root whose run is witnessed holding its ticket at `fix`: an agent is
/// working there (§FS-005-dispatch.15.2).
fn working_root(root: &Path) -> runtime::watch::RootPlans {
    let group = due_root(root, &ticket_at("fix-gate-1", "fix"));
    fs::create_dir_all(root.join("runtime")).unwrap();
    fs::write(
        root.join("runtime/transitions.log"),
        "2026-08-14T10:00:00Z  fix-gate-1  start@fix  runtime/logs/task-fix-gate-1-fix.log\n",
    )
    .unwrap();
    group
}

/// The ticket's measured case, counted: one root working, one waiting on its
/// author, one polling a release tag. The polling root is counted apart from
/// both of the others, the three counts add up to what is live, and the
/// reading and a refusal under `max_active` both say so — at the site and at
/// the project alike (§FS-005-dispatch.24.4).
#[test]
fn a_root_polling_a_machine_is_counted_beside_the_active_and_the_parked() {
    let tmp = tempfile::tempdir().unwrap();
    let roots = [
        working_root(&tmp.path().join("working/panta")),
        due_root(
            &tmp.path().join("waiting/panta"),
            &ticket_at("fix-gate-1", "plan-approval"),
        ),
        polling_root(&tmp.path().join("polling/panta")),
    ];
    let held: Vec<fs::File> = roots.iter().map(|root| hold(&root.root)).collect();

    let site = Capacity::new(
        Ceilings {
            site: Limits {
                concurrent: None,
                active: Some(1),
            },
            site_as_configured: None,
            ..Ceilings::default()
        },
        LiveRuns::read(&work_config(), &roots, &BTreeMap::new()),
    );
    let standing = site.standing();
    assert_eq!(
        standing,
        Standing {
            live: 3,
            active: 1,
            parked: 1,
            polling: 1,
            max_concurrent: None,
            max_active: Some(1),
        }
    );
    assert_eq!(
        standing.live,
        standing.active + standing.parked + standing.polling
    );
    assert_eq!(
        standing.says(),
        "capacity: 3 live root(s) — 1 active, 1 parked, 1 polling \
         (work.max_concurrent unlimited, work.max_active 1)"
    );
    assert_eq!(
        site.refusal(&["widget".to_string()]).as_deref(),
        Some("global work.max_active 1 is full (1 active run(s), 1 parked, 1 polling)")
    );
    // The hold as data keeps its shape: its count is the active roots
    // (§FS-005-dispatch.24.2).
    let full = site.hold(&["widget".to_string()]).expect("full");
    assert_eq!(
        full.data(),
        serde_json::json!({
            "kind": "concurrency", "scope": "site", "key": "max_active",
            "limit": 1, "count": 1
        })
    );

    // A project's own working ceiling counts its own polling roots.
    let project = Capacity::new(
        Ceilings {
            projects: BTreeMap::from([(
                "widget".to_string(),
                Limits {
                    concurrent: None,
                    active: Some(1),
                },
            )]),
            ..Ceilings::default()
        },
        LiveRuns::read(&work_config(), &roots, &BTreeMap::new()),
    );
    assert_eq!(
        project.refusal(&["widget".to_string()]).as_deref(),
        Some("projects.widget.work.max_active 1 is full (1 active run(s), 1 parked, 1 polling)")
    );
    drop(held);
}

/// Where nothing is polling a machine, the reading and the refusal read word
/// for word as they did before there was anything to count as polling
/// (§FS-005-dispatch.24.4).
#[test]
fn a_site_with_no_machine_poll_reads_word_for_word_as_before() {
    let tmp = tempfile::tempdir().unwrap();
    let roots = [
        working_root(&tmp.path().join("working/panta")),
        due_root(
            &tmp.path().join("waiting/panta"),
            &ticket_at("fix-gate-1", "plan-approval"),
        ),
    ];
    let held: Vec<fs::File> = roots.iter().map(|root| hold(&root.root)).collect();

    let site = Capacity::new(
        Ceilings {
            site: Limits {
                concurrent: None,
                active: Some(1),
            },
            site_as_configured: None,
            ..Ceilings::default()
        },
        LiveRuns::read(&work_config(), &roots, &BTreeMap::new()),
    );
    let standing = site.standing();
    assert_eq!(standing.polling, 0);
    assert_eq!(
        standing.live,
        standing.active + standing.parked + standing.polling
    );
    assert_eq!(
        standing.says(),
        "capacity: 2 live root(s) — 1 active, 1 parked \
         (work.max_concurrent unlimited, work.max_active 1)"
    );
    assert_eq!(
        site.refusal(&["widget".to_string()]).as_deref(),
        Some("global work.max_active 1 is full (1 active run(s), 1 parked)")
    );
    drop(held);
}

/// A start refused by the agent ceiling says which ceiling refused it: with
/// more than one to hit, "the ceiling is full" no longer says which
/// (§FS-005-dispatch.24).
#[test]
fn a_refusal_names_the_ceiling_it_refused_on() {
    let live = LiveRuns {
        global: Counts {
            live: 3,
            active: 1,
            parked: 2,
            polling: 0,
        },
        projects: BTreeMap::from([(
            "widget".to_string(),
            Counts {
                live: 2,
                active: 2,
                parked: 0,
                polling: 0,
            },
        )]),
        ..LiveRuns::default()
    };
    let capacity = Capacity::new(
        Ceilings {
            site: Limits {
                concurrent: Some(9),
                active: Some(1),
            },
            site_as_configured: Some(9),
            ..Ceilings::default()
        },
        live,
    );
    assert_eq!(
        capacity.refusal(&["widget".to_string()]).as_deref(),
        Some("global work.max_active 1 is full (1 active run(s), 2 parked)")
    );

    // The project pair says the same thing about the project's own scope.
    let project = Capacity::new(
        Ceilings {
            projects: BTreeMap::from([(
                "widget".to_string(),
                Limits {
                    concurrent: Some(9),
                    active: Some(2),
                },
            )]),
            ..Ceilings::default()
        },
        LiveRuns {
            global: Counts {
                live: 2,
                active: 2,
                parked: 0,
                polling: 0,
            },
            projects: BTreeMap::from([(
                "widget".to_string(),
                Counts {
                    live: 2,
                    active: 2,
                    parked: 0,
                    polling: 0,
                },
            )]),
            ..LiveRuns::default()
        },
    );
    assert_eq!(
        project.refusal(&["widget".to_string()]).as_deref(),
        Some("projects.widget.work.max_active 2 is full (2 active run(s), 0 parked)")
    );
    assert!(project.refusal(&["another".to_string()]).is_none());
}

/// The second key reads exactly as the first: omitted is unlimited, zero
/// admits nothing, and a fresh start is working (§FS-005-dispatch.24).
#[test]
fn zero_admits_no_agent_work_and_omission_is_unlimited() {
    let unlimited = Capacity::new(
        site_and_projects(Some(4), BTreeMap::new()),
        LiveRuns::default(),
    );
    assert!(unlimited.refusal(&["widget".to_string()]).is_none());

    let paused = Capacity::new(
        Ceilings {
            site: Limits {
                concurrent: None,
                active: Some(0),
            },
            site_as_configured: None,
            ..Ceilings::default()
        },
        LiveRuns::default(),
    );
    assert_eq!(
        paused.refusal(&["widget".to_string()]).as_deref(),
        Some("global work.max_active 0 is full (0 active run(s), 0 parked)")
    );

    // A run that has just begun is working, so the agent ceiling closes
    // behind it exactly as the flight ceiling does.
    let mut one = Capacity::new(
        Ceilings {
            site: Limits {
                concurrent: None,
                active: Some(1),
            },
            site_as_configured: None,
            ..Ceilings::default()
        },
        LiveRuns::default(),
    );
    let projects = ["widget".to_string()];
    assert!(one.refusal(&projects).is_none());
    one.started(&projects, false);
    assert!(one.refusal(&projects).is_none());
    one.started(&projects, true);
    assert!(one.refusal(&projects).is_some());
    assert_eq!(
        one.standing(),
        Standing {
            live: 1,
            active: 1,
            parked: 0,
            polling: 0,
            max_concurrent: None,
            max_active: Some(1),
        }
    );
    assert_eq!(
        one.standing().says(),
        "capacity: 1 live root(s) — 1 active, 0 parked \
         (work.max_concurrent unlimited, work.max_active 1)"
    );
}

#[test]
fn due_roots_follow_the_ranking_and_keep_prior_order_after_it() {
    let due = vec![
        candidate("first", "widget"),
        candidate("second", "widget"),
        candidate("third", "widget"),
    ];
    let ranked = rank_due(due, &["third".to_string()]);
    assert_eq!(
        ranked
            .iter()
            .map(|root| root.item.as_deref().unwrap())
            .collect::<Vec<_>>(),
        ["third", "first", "second"]
    );
}

#[test]
fn review_repro_shared_root_ranks_by_the_due_item() {
    let tmp = tempfile::tempdir().unwrap();
    let shared_root = tmp.path().join("a-shared/panta");
    let mut shared = due_root(&shared_root, &ticket_at("review-1", "fix"));
    shared.plans[0].item = Some("unranked".to_string());
    let high_plan = shared_root.join("high.rhei.md");
    fs::write(
        &high_plan,
        format!(
            "# Rhei: high\n**States:** m\n\n## Tasks\n\n{}",
            ticket_at("fix-gate-1", "fix")
        ),
    )
    .unwrap();
    shared.plans.push(runtime::watch::PlanRef {
        project: "widget".to_string(),
        plan_id: "high".to_string(),
        path: high_plan,
        item: Some("highest".to_string()),
        title: "Highest ranked".to_string(),
    });
    let mut other = due_root(
        &tmp.path().join("b-other/panta"),
        &ticket_at("fix-gate-1", "fix"),
    );
    other.plans[0].item = Some("second".to_string());

    let due = due_among(
        &work_config(),
        &[shared, other],
        &asking(&["fix-gate"]),
        &laying(&[]),
        &empty_ledger(),
        Utc::now(),
        Reach::Sweep,
    );
    let ranked = rank_due(due, &["highest".to_string(), "second".to_string()]);
    assert_eq!(ranked[0].root, shared_root);
    assert_eq!(ranked[0].item.as_deref(), Some("highest"));
    assert_eq!(ranked[0].tickets, vec!["high.fix-gate-1".to_string()]);
}

/// The plain case: an open ticket from a recipe that asked to run itself,
/// on a root nothing is running on, is due — and it says which ticket
/// made it so (§FS-005-dispatch.24).
#[test]
fn an_open_ticket_from_an_autorun_recipe_makes_its_root_due() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    let due = due_among(
        &work_config(),
        std::slice::from_ref(&group),
        &asking(&["fix-gate"]),
        &laying(&[]),
        &empty_ledger(),
        Utc::now(),
        Reach::Sweep,
    );
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].root, root);
    assert_eq!(due[0].plans, vec!["widget-42".to_string()]);
    assert_eq!(due[0].tickets, vec!["widget-42.fix-gate-1".to_string()]);
    // The checkout is the directory the work root sits in — where the
    // runtime is run from (§FS-005-dispatch.3).
    assert_eq!(due[0].checkout, tmp.path());
}

/// Silence means the key: a recipe that never asked to run itself is
/// started by the reader, as everything always was
/// (§FS-005-dispatch.24).
#[test]
fn a_recipe_that_did_not_ask_is_never_due() {
    let tmp = tempfile::tempdir().unwrap();
    let group = due_root(&tmp.path().join("panta"), &ticket_at("review-1", "fix"));
    assert!(due_among(
        &work_config(),
        std::slice::from_ref(&group),
        &asking(&["fix-gate"]),
        &laying(&[]),
        &empty_ledger(),
        Utc::now(),
        Reach::Sweep,
    )
    .is_empty());
}

/// Work processing laid from Waiting and asked to start is due to the sweep
/// whatever its recipe asked, until a run starts on its root — and only that
/// matter's (§FS-005-dispatch.24.5).
#[test]
fn work_processing_queued_is_due_until_a_run_starts_it() {
    let tmp = tempfile::tempdir().unwrap();
    let group = due_root(&tmp.path().join("panta"), &ticket_at("review-1", "fix"));
    let due_with = |ledger: &Ledger| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            ledger,
            Utc::now(),
            Reach::Sweep,
        )
    };
    let mark = |item: &str, queued: bool| {
        (
            item.to_string(),
            ledger::Processed {
                entry: "review".to_string(),
                kind: "agent".to_string(),
                matter: "issue".to_string(),
                project: "widget".to_string(),
                title: "Widen the retry window".to_string(),
                at: Utc::now(),
                queued,
                says: None,
                root: None,
                run: None,
            },
        )
    };
    let mut ledger = empty_ledger();
    assert!(due_with(&ledger).is_empty(), "nothing asked to run it");

    ledger.processed = BTreeMap::from([mark("forge:widget/42", true)]);
    let due = due_with(&ledger);
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].tickets, vec!["widget-42.review-1".to_string()]);

    // Started once, the mark no longer asks.
    ledger.processed = BTreeMap::from([mark("forge:widget/42", false)]);
    assert!(due_with(&ledger).is_empty());
    // Another matter's mark is not this one's.
    ledger.processed = BTreeMap::from([mark("forge:widget/7", true)]);
    assert!(due_with(&ledger).is_empty());

    // A mark that names its root and the run the root last had is owed while
    // that is still the root's last run, and spent by the first run after it,
    // whoever started that one: here, a run nobody in ephor started.
    let root = tmp.path().join("panta");
    let (id, mut recorded) = mark("forge:widget/42", true);
    recorded.root = Some(root.clone());
    recorded.run = super::last_run(&root);
    assert_eq!(recorded.run, None, "no run has reported on the root yet");
    ledger.processed = BTreeMap::from([(id.clone(), recorded.clone())]);
    assert!(still_queued(&recorded));
    assert_eq!(due_with(&ledger).len(), 1);
    fs::create_dir_all(root.join("runtime")).unwrap();
    fs::write(
        root.join(runtime::events::STREAM),
        "{\"seq\":1,\"event\":\"run_started\",\"run_id\":\"f00d01\"}\n",
    )
    .unwrap();
    assert!(!still_queued(&recorded));
    assert!(
        due_with(&ledger).is_empty(),
        "the run it asked for has happened"
    );
    // A mark made after that run is owed until the next one.
    recorded.run = super::last_run(&root);
    ledger.processed = BTreeMap::from([(id, recorded)]);
    assert_eq!(due_with(&ledger).len(), 1);
}

/// What a run would not advance is not what makes a root due: work that
/// is over, work parked on a question for a person, and work somebody
/// has claimed (§FS-005-dispatch.24, §FS-005-dispatch.15).
#[test]
fn finished_parked_and_claimed_tickets_make_nothing_due() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(
        &root,
        &format!(
            "{}{}{}",
            ticket_at("fix-gate-1", "done"),
            ticket_at("fix-gate-2", "needs-human"),
            "### Task fix-gate-3: do it\n**State:** fix\n**Assignee:** luna\n\nwork\n\n",
        ),
    );
    assert!(due_among(
        &work_config(),
        std::slice::from_ref(&group),
        &asking(&["fix-gate"]),
        &laying(&[]),
        &empty_ledger(),
        Utc::now(),
        Reach::Sweep,
    )
    .is_empty());
}

/// The sweep's reading on a root, as the tickets each row names.
fn due_tickets(group: &runtime::watch::RootPlans) -> Vec<Vec<String>> {
    due_among(
        &work_config(),
        std::slice::from_ref(group),
        &asking(&["fix-gate"]),
        &laying(&[]),
        &empty_ledger(),
        Utc::now(),
        Reach::Sweep,
    )
    .into_iter()
    .map(|due| due.tickets)
    .collect()
}

fn subtask_at(id: &str, state: &str) -> String {
    format!("#### Task {id}: do a step\n**State:** {state}\n\nstep\n\n")
}

/// The reported shape: a supervisor in a state that is not a gate, above a
/// subtask in one that is. The gate holds its whole top-level tree, so the
/// supervisor makes nothing due and no row names it as work
/// (§FS-005-dispatch.24.3.1, §FS-005-dispatch.24.3.2).
#[test]
fn a_gated_subtask_holds_its_supervisor_out_of_the_due_reading() {
    let tmp = tempfile::tempdir().unwrap();
    let group = due_root(
        &tmp.path().join("panta"),
        &format!(
            "{}{}",
            ticket_at("fix-gate-1", "fix"),
            subtask_at("fix-gate-1.triage", "needs-human"),
        ),
    );
    let rows = due_tickets(&group);
    assert!(
        rows.iter()
            .all(|tickets| !tickets.contains(&"widget-42.fix-gate-1".to_string())),
        "a ticket in a tree a gate holds made the root due: {rows:?}"
    );
}

/// A mixed root: the gate holds every open ticket of its own tree, the
/// supervisor and its other steps alike, and the ready tree beside it is the
/// row's whole ticket list (§FS-005-dispatch.24.3.1, §FS-005-dispatch.24.3.2).
#[test]
fn a_gate_holds_its_whole_tree_and_the_row_lists_only_the_ready_tree() {
    let tmp = tempfile::tempdir().unwrap();
    let group = due_root(
        &tmp.path().join("panta"),
        &format!(
            "{}{}{}{}",
            ticket_at("fix-gate-1", "fix"),
            subtask_at("fix-gate-1.triage", "needs-human"),
            subtask_at("fix-gate-1.review", "fix"),
            ticket_at("fix-gate-2", "fix"),
        ),
    );
    let rows = due_tickets(&group);
    let ready: Vec<&Vec<String>> = rows
        .iter()
        .filter(|tickets| tickets.contains(&"widget-42.fix-gate-2".to_string()))
        .collect();
    assert_eq!(
        ready,
        vec![&vec!["widget-42.fix-gate-2".to_string()]],
        "the row lists the ready tree alone: {rows:?}"
    );
}

/// A gate never holds a sibling tree: `fix-gate-10` does not extend
/// `fix-gate-1` with a `.`, so it is a tree of its own and stays due
/// (§FS-005-dispatch.24.3.1).
#[test]
fn a_gate_never_holds_a_sibling_tree() {
    let tmp = tempfile::tempdir().unwrap();
    let group = due_root(
        &tmp.path().join("panta"),
        &format!(
            "{}{}",
            ticket_at("fix-gate-1", "needs-human"),
            ticket_at("fix-gate-10", "fix"),
        ),
    );
    assert_eq!(
        due_tickets(&group),
        vec![vec!["widget-42.fix-gate-10".to_string()]]
    );
}

/// A poll waiting on a person's answer moves only when a run polls it, so it
/// holds nothing: neither itself nor the supervisor above it
/// (§FS-005-dispatch.24.3.1).
#[test]
fn a_poll_waiting_on_a_person_stays_due() {
    let tmp = tempfile::tempdir().unwrap();
    let group = due_root(
        &tmp.path().join("panta"),
        &format!(
            "{}{}",
            ticket_at("fix-gate-1", "plan-approval"),
            subtask_at("fix-gate-1.plan", "plan-approval"),
        ),
    );
    assert_eq!(
        due_tickets(&group),
        vec![vec!["widget-42.fix-gate-1".to_string()]]
    );
}

/// A root a run already holds gets nothing: the runtime schedules one run
/// per root, and the live run reaches a ticket written beneath it
/// (§FS-005-dispatch.24).
#[test]
fn a_root_a_run_already_holds_is_left_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    let holder = hold(&root);

    assert!(
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            &empty_ledger(),
            Utc::now(),
            Reach::Sweep,
        )
        .is_empty(),
        "a second run there would only wait for the first"
    );
    // And once that run lets go, the root is due again.
    drop(holder);
    freed(&work_config(), &root);
    assert_eq!(
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            &empty_ledger(),
            Utc::now(),
            Reach::Sweep,
        )
        .len(),
        1
    );
}

/// The invariant is one live run per *checkout*, not per root: a second
/// work root over a tree a run already holds would put a second agent in
/// the same files, so nothing is started there either — and the row says
/// which run has the tree, rather than vanishing (§FS-005-dispatch.24).
#[test]
fn a_root_over_a_checkout_another_roots_run_holds_is_left_alone() {
    let tmp = tempfile::tempdir().unwrap();
    // Two work roots, one working tree: `panta` and `panta2` both sit in
    // the checkout the runtime would be run from.
    let held = tmp.path().join("panta");
    let beside = tmp.path().join("panta2");
    let live = due_root(&held, &ticket_at("fix-gate-1", "collect"));
    let candidate = due_root(&beside, &ticket_at("fix-gate-1", "collect"));
    let holder = hold(&held);

    // The run holds `panta`; the due ticket is in `panta2`. Nothing in the
    // live root is due, which is why the guard cannot be a question asked
    // of the candidates alone.
    let due = due_among(
        &work_config(),
        &[live.clone(), candidate.clone()],
        &asking(&["fix-gate"]),
        &laying(&[]),
        &empty_ledger(),
        Utc::now(),
        Reach::Sweep,
    );
    // The root holding the run says nothing: it has one, and repeating that
    // every sweep would report the ordinary case for as long as it runs.
    assert_eq!(
        due.len(),
        1,
        "only the root beside it is left to answer for"
    );
    assert_eq!(due[0].root, beside);
    assert_eq!(
        due[0].held_by.as_ref(),
        Some(&held),
        "a second run in that tree is a second agent editing the same files, \
         and the row names the run in the way",
    );

    // And once the tree is free, the root beside it is due as it always was.
    drop(holder);
    freed(&work_config(), &held);
    let due = due_among(
        &work_config(),
        &[live, candidate],
        &asking(&["fix-gate"]),
        &laying(&[]),
        &empty_ledger(),
        Utc::now(),
        Reach::Sweep,
    );
    assert_eq!(due.len(), 2);
    assert!(
        due.iter().all(|root| root.held_by.is_none()),
        "nothing holds the tree now"
    );
}

/// The trees are compared as the file system resolves them: a root reaching
/// the busy checkout through a symbolic link is the same working tree, and
/// a guard that compared spellings would let it through
/// (§FS-005-dispatch.24).
#[test]
#[cfg(unix)]
fn a_second_spelling_of_the_busy_checkout_does_not_defeat_the_guard() {
    let tmp = tempfile::tempdir().unwrap();
    let tree = tmp.path().join("tree");
    let held = tree.join("panta");
    let live = due_root(&held, &ticket_at("fix-gate-1", "collect"));
    // The same directory under a second name, as a workspace template that
    // symlinks back to the checkout renders it.
    let alias = tmp.path().join("alias");
    std::os::unix::fs::symlink(&tree, &alias).unwrap();
    let candidate = due_root(&alias.join("panta2"), &ticket_at("fix-gate-1", "collect"));
    let _holder = hold(&held);

    let due = due_among(
        &work_config(),
        &[live, candidate],
        &asking(&["fix-gate"]),
        &laying(&[]),
        &empty_ledger(),
        Utc::now(),
        Reach::Sweep,
    );
    assert_eq!(due.len(), 1, "the live root has its run and says nothing");
    assert_eq!(
        due[0].held_by.as_ref(),
        Some(&held),
        "{} and {} are one working tree",
        tree.display(),
        alias.display()
    );
}

/// Finality and gating are the machine's words. With no machine to say
/// them, nothing can be judged runnable, and the sweep starts nothing
/// rather than guessing (§FS-005-dispatch.15).
#[test]
fn a_root_with_no_machine_starts_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    fs::remove_file(root.join("states.yaml")).unwrap();
    assert!(due_among(
        &work_config(),
        std::slice::from_ref(&group),
        &asking(&["fix-gate"]),
        &laying(&[]),
        &empty_ledger(),
        Utc::now(),
        Reach::Sweep,
    )
    .is_empty());
}

/// A root whose start failed rests, and is tried again once it has
/// (§FS-005-dispatch.24) — otherwise a runner that refuses turns every
/// sweep into another spawn.
#[test]
fn a_root_whose_start_failed_rests_before_it_is_tried_again() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    let now = Utc::now();
    let mut ledger = empty_ledger();
    ledger.starts.insert(
        root.to_string_lossy().into_owned(),
        ledger::Start {
            at: now,
            failures: 1,
            says: "the runner refused".to_string(),
        },
    );
    let sweep = |ledger: &Ledger, at| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            ledger,
            at,
            Reach::Sweep,
        )
    };
    assert!(sweep(&ledger, now).is_empty(), "it has just failed");
    assert_eq!(
        sweep(&ledger, now + chrono::Duration::minutes(6)).len(),
        1,
        "and it is tried again once the interval is out"
    );
    // Two failures in a row and it waits longer than one did.
    ledger
        .starts
        .get_mut(&root.to_string_lossy().into_owned())
        .unwrap()
        .failures = 3;
    assert!(
        sweep(&ledger, now + chrono::Duration::minutes(6)).is_empty(),
        "the interval grows with each consecutive failure"
    );
}

/// A finished run's own record of itself, left on the root the way a run
/// leaves one: one slot released in `outcome`, and one pass saying whether it
/// moved anything (§FS-005-dispatch.15.2).
fn last_run(root: &Path, id: &str, outcome: &str, progressed: bool) {
    let stream = root.join(runtime::events::STREAM);
    fs::create_dir_all(stream.parent().unwrap()).unwrap();
    fs::write(
        &stream,
        format!(
            concat!(
                r#"{{"seq":1,"ts":"2026-09-11T09:00:00Z","event":"run_started","schema":1,"#,
                r#""run_id":"{id}","workspace":"/w","parallel":1,"total_tasks":1}}"#,
                "\n",
                r#"{{"seq":2,"ts":"2026-09-11T09:05:00Z","event":"slot_released","slot":0,"#,
                r#""task":"widget-42.fix-gate-1","from":"fix","to":"fix","#,
                r#""log_path":"runtime/logs/a.log","outcome":"{outcome}","exit_code":1}}"#,
                "\n",
                r#"{{"seq":3,"ts":"2026-09-11T09:05:01Z","event":"pass_ended","pass":1,"#,
                r#""progressed":{progressed}}}"#,
                "\n",
                r#"{{"seq":4,"ts":"2026-09-11T09:05:02Z","event":"run_finished","#,
                r#""summary":{{"agents":1,"terminal":0}}}}"#,
                "\n",
            ),
            id = id,
            outcome = outcome,
            progressed = progressed,
        ),
    )
    .unwrap();
}

/// What the ledger remembers about the runs on one root.
fn remembering(root: &Path, run: &str, misses: u32, at: DateTime<Utc>) -> Ledger {
    let mut ledger = empty_ledger();
    ledger.advances.insert(
        root.to_string_lossy().into_owned(),
        Judged {
            run: run.to_string(),
            misses,
            at,
        },
    );
    ledger
}

/// A root found waiting on a person whose last empty run was never judged —
/// the run halted at the gate before any sweep read it — earns no strike from
/// that run once the gate moves; the next run there is judged as ever
/// (§FS-005-dispatch.24.3.3).
#[test]
fn the_run_before_a_root_waited_on_a_person_is_never_a_miss() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    last_run(&root, "acme-run-1", "failed", false);
    let now = Utc::now();
    let mut ledger = empty_ledger();
    ledger.waited.insert(root_key(&root));
    let sweep = |ledger: &Ledger| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            ledger,
            now,
            Reach::Sweep,
        )
    };

    let due = sweep(&ledger);
    assert_eq!(due.len(), 1);
    assert!(
        due[0].passed_over().is_none(),
        "the run read when the root waited rests nothing: {:?}",
        due[0].passed_over()
    );
    let kept = match &due[0].verdict {
        Some(Verdict::Nothing(judged)) => judged.clone(),
        other => panic!("the run is known, with no miss: {other:?}"),
    };
    assert_eq!((kept.run.as_str(), kept.misses), ("acme-run-1", 0));

    // A later run that advances nothing is a miss like any other.
    let mut ledger = empty_ledger();
    ledger.advances.insert(root_key(&root), kept);
    last_run(&root, "acme-run-2", "failed", false);
    let due = sweep(&ledger);
    let why = due[0].passed_over().expect("rested").to_string();
    assert!(why.contains("acme-run-2") && why.contains("5m"), "{why}");
}

/// The reproduction, from the inside. A root whose last run advanced nothing
/// is **marked** rather than dropped — a row that is not there is a sweep
/// that quietly did less — and it carries the verdict an acting sweep keeps
/// (§FS-005-dispatch.24).
#[test]
fn a_root_whose_last_run_advanced_nothing_is_marked_rather_than_dropped() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    last_run(&root, "acme-run-1", "failed", false);
    let now = Utc::now();

    let due = due_among(
        &work_config(),
        std::slice::from_ref(&group),
        &asking(&["fix-gate"]),
        &laying(&[]),
        &empty_ledger(),
        now,
        Reach::Sweep,
    );
    assert_eq!(due.len(), 1, "a rested root is still a row");
    let why = due[0].passed_over().expect("it is passed over").to_string();
    assert!(why.contains("advanced nothing"), "{why}");
    assert!(
        why.contains("acme-run-1"),
        "it names the run it judged: {why}"
    );
    match &due[0].verdict {
        Some(Verdict::Nothing(judged)) => {
            assert_eq!(judged.run, "acme-run-1");
            assert_eq!(judged.misses, 1);
        }
        other => panic!("the sweep took no verdict to keep: {other:?}"),
    }
}

/// A run that moved something drops whatever was remembered, whole: the root
/// is admitted again at once rather than at the end of an interval it no
/// longer deserves (§FS-005-dispatch.24).
#[test]
fn a_run_that_advanced_drops_whatever_was_remembered() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    let now = Utc::now();
    let sweep = |ledger: &Ledger| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            ledger,
            now,
            Reach::Sweep,
        )
    };

    // A completing slot is movement even where no pass claimed any.
    last_run(&root, "acme-run-2", "completed", false);
    let due = sweep(&remembering(&root, "acme-run-1", 2, now));
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].passed_over(), None, "it moved, so it is not rested");
    assert!(matches!(due[0].verdict, Some(Verdict::Advanced)));

    // And so is a pass that progressed, with every slot failed.
    last_run(&root, "acme-run-2", "failed", true);
    let due = sweep(&remembering(&root, "acme-run-1", 2, now));
    assert_eq!(due[0].passed_over(), None);
    assert!(matches!(due[0].verdict, Some(Verdict::Advanced)));
}

/// One run is never counted twice, however often the sweep runs over it: the
/// verdict stands as it was taken, the rest is still dated from then, and
/// when the interval is out the root is admitted again with the count exactly
/// where it was (§FS-005-dispatch.24).
#[test]
fn the_same_run_is_judged_once_and_its_rest_lapses() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    last_run(&root, "acme-run-1", "failed", false);
    let at = Utc::now();
    let sweep = |now| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            &remembering(&root, "acme-run-1", 1, at),
            now,
            Reach::Sweep,
        )
    };

    let resting = sweep(at + chrono::Duration::minutes(1));
    assert!(
        resting[0].passed_over().is_some(),
        "it has just been judged"
    );

    let lapsed = sweep(at + chrono::Duration::minutes(6));
    assert_eq!(lapsed[0].passed_over(), None, "the rest is out");
    match &lapsed[0].verdict {
        Some(Verdict::Nothing(judged)) => {
            assert_eq!(judged.misses, 1, "the same run counted a second miss");
            assert_eq!(judged.at, at, "and the rest was re-dated from this sweep");
        }
        other => panic!("{other:?}"),
    }
}

/// The last minute of a rest is said in words. The feed's interval answers
/// *now* under a minute, which in this sentence would read as *tried again in
/// now* about a moment that has not come yet (§FS-005-dispatch.24).
#[test]
fn the_last_minute_of_a_rest_is_said_in_words() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    last_run(&root, "acme-run-1", "failed", false);
    let at = Utc::now();

    // Thirty seconds of a five-minute rest left: still resting, and less than
    // the interval renderer has a number for.
    let due = due_among(
        &work_config(),
        std::slice::from_ref(&group),
        &asking(&["fix-gate"]),
        &laying(&[]),
        &remembering(&root, "acme-run-1", 1, at),
        at + chrono::Duration::seconds(270),
        Reach::Sweep,
    );
    let why = due[0].passed_over().expect("it is resting").to_string();
    assert!(why.contains("tried again in under a minute"), "{why}");
    assert!(!why.contains("in now"), "{why}");
}

/// Where the rest ends. Past three consecutive runs that advanced nothing the
/// root stops being rested and stops being admitted at all, and no interval
/// lifts that — another run is not the fix, and the root is somebody's
/// (§FS-005-dispatch.24, §FS-005-dispatch.11).
#[test]
fn a_third_run_that_advanced_nothing_holds_the_root_rather_than_resting_it() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    last_run(&root, "acme-run-3", "failed", false);
    let at = Utc::now();
    let sweep = |now| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            &remembering(&root, "acme-run-2", 2, at),
            now,
            Reach::Sweep,
        )
    };

    let due = sweep(at);
    let why = due[0].passed_over().expect("held").to_string();
    assert!(why.contains("advanced nothing"), "{why}");
    assert!(why.contains("start one by hand"), "{why}");
    assert!(matches!(
        &due[0].verdict,
        Some(Verdict::Nothing(judged)) if judged.misses == 3
    ));
    // A week later it is still the reader's, because this is not an interval.
    assert!(sweep(at + chrono::Duration::days(7))[0]
        .passed_over()
        .is_some());
}

/// An outcome spelling this reader does not know rests no root and counts no
/// miss: the sweep behaves exactly as it did before the rule existed. The day
/// the runtime learns a new outcome word must not be the day healthy roots
/// start resting (§FS-005-dispatch.24, §AR-007-runtime.3).
#[test]
fn a_reading_it_cannot_make_leaves_the_sweep_as_it_was() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    let now = Utc::now();
    let sweep = |ledger: &Ledger| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            ledger,
            now,
            Reach::Sweep,
        )
    };

    // A sixth outcome word.
    last_run(&root, "acme-run-1", "deferred", false);
    let due = sweep(&remembering(&root, "acme-run-1", 2, now));
    assert_eq!(due[0].passed_over(), None);
    assert!(due[0].verdict.is_none(), "no verdict is taken at all");

    // And a root with no stream at all: the ordinary case, and never an error.
    fs::remove_file(root.join(runtime::events::STREAM)).unwrap();
    let bare = sweep(&empty_ledger());
    assert_eq!(bare.len(), 1);
    assert_eq!(bare[0].passed_over(), None);
    assert!(bare[0].verdict.is_none());
}

/// The reader's own skip, with no judgement in it — and its place in the
/// order. A root two reasons would pass over is passed over once, by the
/// first: naming the instruction back is what tells the driver the flag took
/// effect (§FS-005-dispatch.24).
#[test]
fn the_readers_exclusion_marks_the_root_and_is_the_reason_that_is_said() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    last_run(&root, "acme-run-1", "failed", false);
    let due = due_among(
        &work_config(),
        std::slice::from_ref(&group),
        &asking(&["fix-gate"]),
        &laying(&[]),
        &empty_ledger(),
        Utc::now(),
        Reach::Sweep,
    );
    assert!(due[0].rested.is_some(), "and it is resting as well");

    let excluded =
        Excluded::of(vec![(root.clone(), root.to_string_lossy().into_owned())]).mark(due.clone());
    assert_eq!(excluded.len(), 1, "an excluded root is still a row");
    let why = excluded[0].passed_over().expect("excluded").to_string();
    assert!(why.contains("--except"), "{why}");
    assert!(why.contains(&root.to_string_lossy().into_owned()), "{why}");

    // A root nothing named keeps whatever reason it had of its own.
    let untouched = Excluded::of(vec![(
        tmp.path().join("elsewhere"),
        "elsewhere".to_string(),
    )])
    .mark(due);
    assert!(untouched[0].excluded.is_none());
    assert!(untouched[0]
        .passed_over()
        .is_some_and(|why| why.contains("advanced nothing")));
}

/// A ticket a hand appended is due exactly as a dispatched one: the
/// recipe is a fact about the ticket, read off its id where no dispatch
/// recorded one (§FS-005-dispatch.24).
#[test]
fn a_ticket_nobody_dispatched_is_due_by_the_recipe_its_id_names() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-7", "fix"));
    let due = due_among(
        &work_config(),
        std::slice::from_ref(&group),
        &asking(&["fix-gate"]),
        &laying(&[]),
        &empty_ledger(),
        Utc::now(),
        Reach::Sweep,
    );
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].tickets, vec!["widget-42.fix-gate-7".to_string()]);
}

/// An id that is not `<recipe>-<n>` names no recipe, and nothing is
/// guessed from it.
#[test]
fn a_ticket_id_that_names_no_recipe_makes_nothing_due() {
    assert_eq!(recipe_of_ticket("fix-gate-1"), Some("fix-gate"));
    assert_eq!(recipe_of_ticket("fix-gate-1-2"), Some("fix-gate-1"));
    assert_eq!(recipe_of_ticket("housekeeping"), None);
    assert_eq!(recipe_of_ticket("-1"), None);
    assert_eq!(recipe_of_ticket("fix-gate-"), None);
}

/// Work about a branch belongs in that branch's working tree. A root
/// whose checkout has since moved to another branch holds different
/// code, and a start with nobody watching refuses exactly where dispatch
/// does (§FS-005-dispatch.24, §FS-005-dispatch.3).
#[test]
fn a_checkout_standing_on_another_branch_is_not_run_in() {
    let tmp = tempfile::tempdir().unwrap();
    let checkout = tmp.path().join("widget");
    let root = checkout.join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    fs::create_dir_all(checkout.join(".git")).unwrap();
    fs::write(checkout.join(".git/HEAD"), "ref: refs/heads/other\n").unwrap();

    let mut ledger = empty_ledger();
    ledger.entries.insert(
        "forge:widget/42".to_string(),
        Entry {
            retirements: Vec::new(),
            project: "widget".to_string(),
            pool: None,
            title: "t".to_string(),
            url: None,
            root: root.clone(),
            checkout: checkout.clone(),
            branch: Some("you/retry-window".to_string()),
            plan_id: "widget-42".to_string(),
            plan: root.join("widget-42.rhei.md"),
            dispatches: Vec::new(),
        },
    );
    let sweep = |ledger: &Ledger| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            ledger,
            Utc::now(),
            Reach::Sweep,
        )
    };
    assert!(
        sweep(&ledger).is_empty(),
        "the tree is standing on another branch"
    );
    // Back on the branch the work is about, and it runs.
    fs::write(
        checkout.join(".git/HEAD"),
        "ref: refs/heads/you/retry-window\n",
    )
    .unwrap();
    assert_eq!(sweep(&ledger).len(), 1);
}

/// A branch nobody recorded refuses nothing: an entry written before the
/// branch was kept, or work that matched no branch at all, is run where
/// it always was (§FS-005-dispatch.24).
#[test]
fn a_branch_nobody_recorded_refuses_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let checkout = tmp.path().join("widget");
    let root = checkout.join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    fs::create_dir_all(checkout.join(".git")).unwrap();
    fs::write(checkout.join(".git/HEAD"), "ref: refs/heads/other\n").unwrap();
    let mut ledger = empty_ledger();
    ledger.entries.insert(
        "forge:widget/42".to_string(),
        Entry {
            retirements: Vec::new(),
            project: "widget".to_string(),
            pool: None,
            title: "t".to_string(),
            url: None,
            root: root.clone(),
            checkout: checkout.clone(),
            branch: None,
            plan_id: "widget-42".to_string(),
            plan: root.join("widget-42.rhei.md"),
            dispatches: Vec::new(),
        },
    );
    assert_eq!(
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            &ledger,
            Utc::now(),
            Reach::Sweep,
        )
        .len(),
        1
    );
}

/// The ledger says which recipe ephor wrote a ticket from, and that beats
/// the id's own shape: a ticket dispatched from a recipe that does not
/// autorun is not made due by an id that happens to look like one that
/// does (§FS-005-dispatch.24).
#[test]
fn the_ledgers_recipe_answers_for_a_ticket_ephor_dispatched() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    let mut ledger = empty_ledger();
    ledger.entries.insert(
        "forge:widget/42".to_string(),
        Entry {
            retirements: Vec::new(),
            project: "widget".to_string(),
            pool: None,
            title: "t".to_string(),
            url: None,
            root: root.clone(),
            checkout: tmp.path().to_path_buf(),
            branch: None,
            plan_id: "widget-42".to_string(),
            plan: root.join("widget-42.rhei.md"),
            dispatches: vec![ledger::Dispatch {
                retired_at: None,
                reply_binding: None,
                reply_path: None,
                ticket: "fix-gate-1".to_string(),
                // Written from a recipe that asks nobody to run it, under
                // an id another recipe's tickets would carry.
                recipe: "review".to_string(),
                at: Utc::now(),
                plan: None,
                root: None,
                checkout: None,
                branch: None,
                pools: Vec::new(),
                snapshot: Default::default(),
            }],
        },
    );
    assert!(due_among(
        &work_config(),
        std::slice::from_ref(&group),
        &asking(&["fix-gate"]),
        &laying(&[]),
        &ledger,
        Utc::now(),
        Reach::Sweep,
    )
    .is_empty());
}

/// Directory aliases do not detach a ticket from the recipe recorded for its
/// dispatch: provenance follows the directory, not the root's spelling
/// (§FS-005-dispatch.4, §FS-005-dispatch.24).
#[test]
#[cfg(unix)]
fn a_symlinked_root_keeps_the_ledgers_recorded_recipe() {
    let tmp = tempfile::tempdir().unwrap();
    let checkout = tmp.path().join("checkout");
    fs::create_dir_all(&checkout).unwrap();
    let alias = tmp.path().join("alias");
    std::os::unix::fs::symlink(&checkout, &alias).unwrap();
    let recorded_root = checkout.join("panta");
    let aliased_root = alias.join("panta");
    let group = due_root(&aliased_root, &ticket_at("fix-gate-1", "collect"));
    assert_ne!(recorded_root, aliased_root, "the spellings must differ");
    assert_eq!(
        fs::canonicalize(&recorded_root).unwrap(),
        fs::canonicalize(&aliased_root).unwrap(),
        "both spellings must name the same directory"
    );

    let mut ledger = empty_ledger();
    ledger.entries.insert(
        "forge:widget/42".to_string(),
        Entry {
            retirements: Vec::new(),
            project: "widget".to_string(),
            pool: None,
            title: "t".to_string(),
            url: None,
            root: recorded_root.clone(),
            checkout: checkout.clone(),
            branch: None,
            plan_id: "widget-42".to_string(),
            plan: recorded_root.join("widget-42.rhei.md"),
            dispatches: vec![ledger::Dispatch {
                retired_at: None,
                reply_binding: None,
                reply_path: None,
                ticket: "fix-gate-1".to_string(),
                recipe: "review".to_string(),
                at: Utc::now(),
                plan: None,
                root: Some(recorded_root),
                checkout: Some(checkout),
                branch: None,
                pools: Vec::new(),
                snapshot: Default::default(),
            }],
        },
    );

    let due = due_among(
        &work_config(),
        std::slice::from_ref(&group),
        &asking(&["fix-gate"]),
        &laying(&[]),
        &ledger,
        Utc::now(),
        Reach::Sweep,
    );
    assert!(
        due.is_empty(),
        "the recorded review recipe did not ask to autorun: {due:?}"
    );
}

/// A root without recorded placement runs from the parent spelling the caller
/// supplied. Recorded per-dispatch and legacy entry checkouts still take
/// precedence when the root is reached through an alias
/// (§FS-005-dispatch.3, §FS-005-dispatch.4).
#[test]
#[cfg(unix)]
fn an_unrecorded_symlinked_root_keeps_the_callers_checkout_spelling() {
    let tmp = tempfile::tempdir().unwrap();
    let checkout = tmp.path().join("checkout");
    fs::create_dir_all(&checkout).unwrap();
    let alias = tmp.path().join("alias");
    std::os::unix::fs::symlink(&checkout, &alias).unwrap();
    let recorded_root = checkout.join("panta");
    let aliased_root = alias.join("panta");
    let group = due_root(&aliased_root, &ticket_at("fix-gate-1", "collect"));
    assert_ne!(recorded_root, aliased_root, "the spellings must differ");
    assert_eq!(
        fs::canonicalize(&recorded_root).unwrap(),
        fs::canonicalize(&aliased_root).unwrap(),
        "both spellings must name the same directory"
    );

    let read = |ledger: &Ledger| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            ledger,
            Utc::now(),
            Reach::Sweep,
        )
    };
    let dispatch_checkout = tmp.path().join("dispatch-checkout");
    let mut dispatch_ledger = empty_ledger();
    dispatch_ledger.entries.insert(
        "forge:widget/42".to_string(),
        Entry {
            retirements: Vec::new(),
            project: "widget".to_string(),
            pool: None,
            title: "t".to_string(),
            url: None,
            root: recorded_root.clone(),
            checkout: tmp.path().join("entry-checkout"),
            branch: None,
            plan_id: "widget-42".to_string(),
            plan: recorded_root.join("widget-42.rhei.md"),
            dispatches: vec![ledger::Dispatch {
                retired_at: None,
                reply_binding: None,
                reply_path: None,
                ticket: "fix-gate-1".to_string(),
                recipe: "fix-gate".to_string(),
                at: Utc::now(),
                plan: None,
                root: Some(recorded_root.clone()),
                checkout: Some(dispatch_checkout.clone()),
                branch: None,
                pools: Vec::new(),
                snapshot: Default::default(),
            }],
        },
    );
    let due = read(&dispatch_ledger);
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].checkout, dispatch_checkout);

    let legacy_checkout = tmp.path().join("legacy-checkout");
    let mut legacy_ledger = empty_ledger();
    legacy_ledger.entries.insert(
        "forge:widget/42".to_string(),
        Entry {
            retirements: Vec::new(),
            project: "widget".to_string(),
            pool: None,
            title: "t".to_string(),
            url: None,
            root: recorded_root,
            checkout: legacy_checkout.clone(),
            branch: None,
            plan_id: "widget-42".to_string(),
            plan: aliased_root.join("widget-42.rhei.md"),
            dispatches: Vec::new(),
        },
    );
    let due = read(&legacy_ledger);
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].checkout, legacy_checkout);

    let due = read(&empty_ledger());
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].checkout, alias);
}

/// A work root holding a plan a workflow laid down: the directory
/// workspace the runtime rendered — an index that names no task, a
/// machine of its own, and the tasks in files beside it — plus the
/// ledger's record of which entry laid it (§FS-005-dispatch.28).
///
/// The plan's own machine deliberately disagrees with the root's: `open`
/// runs and `fix` is over here, where the root's `m` has neither — so a
/// judgment made against the wrong one cannot pass by accident.
fn laid_root(root: &Path, entry: &str, tasks: &[&str]) -> runtime::watch::RootPlans {
    let group = due_root(root, &ticket_at("fix-gate-1", "done"));
    let plan_id = format!("forge-widget-42-{entry}");
    let dir = root.join(&plan_id);
    fs::create_dir_all(dir.join("tasks")).unwrap();
    fs::write(dir.join("index.rhei.md"), "# Rhei: fix it\n**States:** w\n").unwrap();
    fs::write(
        dir.join("states.yaml"),
        concat!(
            "name: w\n",
            "states:\n",
            "  open:\n    agent: x\n",
            "  done:\n    agent: x\n",
            "  asking:\n    gating: true\n",
            "  fix:\n    final: true\n",
        ),
    )
    .unwrap();
    for (n, task) in tasks.iter().enumerate() {
        fs::write(dir.join("tasks").join(format!("{n:02}-task.md")), task).unwrap();
    }
    runtime::watch::RootPlans {
        root: group.root,
        plans: vec![runtime::watch::PlanRef {
            project: "widget".to_string(),
            plan_id,
            path: dir.join("index.rhei.md"),
            item: Some("forge:widget/42".to_string()),
            title: "Widen the retry window".to_string(),
        }],
    }
}

/// The ledger as it stands after one entry laid one workflow down
/// (§FS-005-dispatch.19).
fn laid_ledger(root: &Path, entry: &str) -> Ledger {
    let mut ledger = empty_ledger();
    ledger.entries.insert(
        "forge:widget/42".to_string(),
        Entry {
            retirements: Vec::new(),
            project: "widget".to_string(),
            pool: None,
            title: "t".to_string(),
            url: None,
            root: root.to_path_buf(),
            checkout: root.parent().unwrap().to_path_buf(),
            branch: None,
            plan_id: "widget-42".to_string(),
            plan: root.join("widget-42.rhei.md"),
            dispatches: vec![ledger::Dispatch {
                retired_at: None,
                reply_binding: None,
                reply_path: None,
                ticket: String::new(),
                recipe: entry.to_string(),
                at: Utc::now(),
                plan: Some(format!("forge-widget-42-{entry}")),
                root: None,
                checkout: None,
                branch: None,
                pools: Vec::new(),
                snapshot: Default::default(),
            }],
        },
    );
    ledger
}

/// A plan a workflow laid down is due exactly as a ticket is, and by the
/// same silence: the entry that laid it is what asked, its tasks live in
/// files beside its index, and only an entry that said `autorun` makes
/// the root due (§FS-005-dispatch.28).
#[test]
fn a_laid_workflows_tasks_make_its_root_due_when_the_entry_asked() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = laid_root(&root, "fix-issue", &[&ticket_at("ticket", "open")]);
    let ledger = laid_ledger(&root, "fix-issue");
    let sweep = |workflows: BTreeMap<String, BTreeSet<String>>| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&[]),
            &workflows,
            &ledger,
            Utc::now(),
            Reach::Sweep,
        )
    };
    let due = sweep(laying(&["fix-issue"]));
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].root, root);
    assert_eq!(due[0].plans, vec!["forge-widget-42-fix-issue".to_string()]);
    assert_eq!(
        due[0].tickets,
        vec!["forge-widget-42-fix-issue.ticket".to_string()]
    );
    assert_eq!(due[0].item.as_deref(), Some("forge:widget/42"));

    // Silence means the key: an entry that said nothing lays a plan
    // nobody but the reader starts.
    assert!(sweep(laying(&[])).is_empty());
    // And the entry that laid it is the one that has to have asked —
    // another entry asking says nothing about this plan.
    assert!(sweep(laying(&["review-change"])).is_empty());
}

/// A task's state means whatever the machine in force for its own store
/// says it means (§FS-006-project-interface.7): the laid plan's own
/// `states.yaml` answers for its tasks, never the work root's
/// (§FS-005-dispatch.28).
#[test]
fn a_laid_workflows_tasks_are_judged_by_the_plans_own_machine() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    // `done` is final in the root's machine and ordinary work in the
    // plan's own, so judging it by the root's would start nothing.
    let group = laid_root(&root, "fix-issue", &[&ticket_at("ticket", "done")]);
    let ledger = laid_ledger(&root, "fix-issue");
    let sweep = || {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&[]),
            &laying(&["fix-issue"]),
            &ledger,
            Utc::now(),
            Reach::Sweep,
        )
    };
    assert_eq!(sweep().len(), 1, "the plan's own machine says it is open");

    // And the other way: `fix` runs under the root's machine and is over
    // under the plan's, so nothing is due.
    fs::write(
        root.join("forge-widget-42-fix-issue/tasks/00-task.md"),
        ticket_at("ticket", "fix"),
    )
    .unwrap();
    assert!(sweep().is_empty(), "the plan's own machine says it is over");
}

/// What a run would not advance is not what makes a laid plan's root due
/// either: work that is over, work parked on a question, and work
/// somebody has claimed (§FS-005-dispatch.28, §FS-005-dispatch.24).
#[test]
fn finished_parked_and_claimed_tasks_of_a_laid_workflow_make_nothing_due() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = laid_root(
        &root,
        "fix-issue",
        &[
            &ticket_at("over", "fix"),
            &ticket_at("waiting", "asking"),
            "### Task claimed: do it\n**State:** open\n**Assignee:** luna\n\nwork\n\n",
        ],
    );
    let ledger = laid_ledger(&root, "fix-issue");
    assert!(due_among(
        &work_config(),
        std::slice::from_ref(&group),
        &asking(&[]),
        &laying(&["fix-issue"]),
        &ledger,
        Utc::now(),
        Reach::Sweep,
    )
    .is_empty());
}

/// The tasks are in the files beside the index, and nowhere else: an
/// index alone names no task, so a plan whose tasks cannot be read makes
/// nothing due rather than guessing (§FS-005-dispatch.28).
#[test]
fn a_laid_workflow_with_no_task_files_makes_nothing_due() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = laid_root(&root, "fix-issue", &[]);
    let ledger = laid_ledger(&root, "fix-issue");
    assert!(due_among(
        &work_config(),
        std::slice::from_ref(&group),
        &asking(&[]),
        &laying(&["fix-issue"]),
        &ledger,
        Utc::now(),
        Reach::Sweep,
    )
    .is_empty());
}

/// Finality and gating for a laid plan's tasks are its own machine's
/// words, and with none to be read there nothing is judged runnable
/// (§FS-005-dispatch.28, §FS-005-dispatch.15): the root's machine answers
/// for other work and must not stand in for it.
#[test]
fn a_laid_workflow_whose_machine_cannot_be_read_starts_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = laid_root(&root, "fix-issue", &[&ticket_at("ticket", "open")]);
    // A states document that names no machine: the root's own would call
    // `open` runnable, and that answer is not this plan's.
    fs::write(
        root.join("forge-widget-42-fix-issue/states.yaml"),
        "states:\n  open:\n",
    )
    .unwrap();
    assert!(due_among(
        &work_config(),
        std::slice::from_ref(&group),
        &asking(&[]),
        &laying(&["fix-issue"]),
        &laid_ledger(&root, "fix-issue"),
        Utc::now(),
        Reach::Sweep,
    )
    .is_empty());
}

/// A plan the record says nothing about asked for nothing
/// (§FS-005-dispatch.28): one a reader laid by hand, or one enumeration
/// simply found in the root, is the reader's to start — and that holds
/// however its tasks are named. `fix-issue-1` is the shape ephor's own
/// ticket ids have, but the tasks of a store of its own are the runtime's
/// and the spelling says nothing about who asked.
#[test]
fn a_plan_nothing_in_the_ledger_laid_is_nobodys_to_start() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let sweep = |group| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&["fix-issue"]),
            &laying(&["fix-issue"]),
            &empty_ledger(),
            Utc::now(),
            Reach::Sweep,
        )
    };
    assert!(sweep(laid_root(
        &root,
        "fix-issue",
        &[&ticket_at("ticket", "open")]
    ))
    .is_empty());

    // And with an id the recipe rule would otherwise read a recipe out of.
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    assert_eq!(recipe_of_ticket("fix-issue-1"), Some("fix-issue"));
    assert!(sweep(laid_root(
        &root,
        "fix-issue",
        &[&ticket_at("fix-issue-1", "open")]
    ))
    .is_empty());
}

/// A laid plan that declares no machine of its own runs under the root's,
/// which is what the runtime resolves such a plan against — not under a
/// default nobody chose (§FS-005-dispatch.28,
/// §FS-006-project-interface.7). Both directions: what the root's machine
/// calls over or parked makes nothing due, and what it calls work does.
#[test]
fn a_laid_workflow_that_declares_no_machine_is_judged_by_the_roots() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    // `done` is final and `needs-human` gating in the root's machine, and
    // neither is a state the runtime's default declares at all.
    let group = laid_root(
        &root,
        "fix-issue",
        &[
            &ticket_at("over", "done"),
            &ticket_at("parked", "needs-human"),
        ],
    );
    fs::remove_file(root.join("forge-widget-42-fix-issue/states.yaml")).unwrap();
    let ledger = laid_ledger(&root, "fix-issue");
    let sweep = || {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&[]),
            &laying(&["fix-issue"]),
            &ledger,
            Utc::now(),
            Reach::Sweep,
        )
    };
    assert!(sweep().is_empty(), "the root's machine says both are over");

    // And the way round that does start a run: `fix` is work under the
    // root's machine, and the plan borrowing it is what makes it due.
    fs::write(
        root.join("forge-widget-42-fix-issue/tasks/01-task.md"),
        ticket_at("parked", "fix"),
    )
    .unwrap();
    assert_eq!(sweep().len(), 1, "the root's machine says it is open");
}

/// A root a workflow laid into flows through the same sweep as one a
/// recipe wrote: the ranking orders the two together, and capacity
/// counts them the same way (§FS-005-dispatch.28, §FS-005-dispatch.26).
#[test]
fn a_workflow_root_ranks_and_is_capped_beside_a_recipe_root() {
    let tmp = tempfile::tempdir().unwrap();
    let workflow_root = tmp.path().join("a-workflow/panta");
    let workflow = laid_root(&workflow_root, "fix-issue", &[&ticket_at("ticket", "open")]);
    let mut recipe = due_root(
        &tmp.path().join("b-recipe/panta"),
        &ticket_at("fix-gate-1", "collect"),
    );
    recipe.plans[0].item = Some("forge:widget/7".to_string());

    let due = due_among(
        &work_config(),
        &[workflow, recipe],
        &asking(&["fix-gate"]),
        &laying(&["fix-issue"]),
        &laid_ledger(&workflow_root, "fix-issue"),
        Utc::now(),
        Reach::Sweep,
    );
    assert_eq!(due.len(), 2, "both roots are due");
    let ranked = rank_due(due, &["forge:widget/7".to_string()]);
    assert_eq!(ranked[0].item.as_deref(), Some("forge:widget/7"));
    assert_eq!(ranked[1].item.as_deref(), Some("forge:widget/42"));
    // And the ceiling reaches the workflow root exactly as it reaches the
    // other one: one aggregate slot, taken by whichever ranks first.
    let mut capacity = Capacity::new(
        site_and_projects(Some(1), BTreeMap::new()),
        LiveRuns::default(),
    );
    assert!(capacity.refusal(&ranked[0].projects).is_none());
    capacity.started(&ranked[0].projects, true);
    assert!(capacity.refusal(&ranked[1].projects).is_some());
}

/// The back-off's own arithmetic: it doubles, and it stops growing
/// (§FS-005-dispatch.24).
#[test]
fn the_back_off_doubles_and_is_capped() {
    let at = Utc::now();
    let rest = |failures| {
        ledger::Start {
            at,
            failures,
            says: String::new(),
        }
        .ready_at()
            - at
    };
    assert_eq!(rest(1), chrono::Duration::minutes(5));
    assert_eq!(rest(2), chrono::Duration::minutes(10));
    assert_eq!(rest(3), chrono::Duration::minutes(20));
    // However long it has been failing, it is always tried again.
    assert_eq!(rest(99), chrono::Duration::hours(2));
}

// ---- the key, and what it reaches that the sweep does not
// (§FS-005-dispatch.30) ----

/// Silence means the key, and the key is a reader who is present: a plan
/// whose entry never asked to run itself is no sweep's to start and is
/// started by name (§FS-005-dispatch.30, §FS-005-dispatch.28). The plan is
/// named as the record names it — the laid plan's own id, never the
/// matter's, which on a matter like this one was never written to disk.
#[test]
fn the_key_reaches_a_laid_plan_the_sweep_passes_over() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = laid_root(&root, "fix-issue", &[&ticket_at("ticket", "open")]);
    let ledger = laid_ledger(&root, "fix-issue");
    let read = |reach| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&[]),
            // Nothing asked to autorun: this entry is a menu entry.
            &laying(&[]),
            &ledger,
            Utc::now(),
            reach,
        )
    };

    assert!(
        read(Reach::Sweep).is_empty(),
        "nothing autoruns unasked, and this entry did not ask"
    );

    let due = read(Reach::Key(Some("forge:widget/42")));
    assert_eq!(due.len(), 1, "the reader who names it starts it");
    assert_eq!(due[0].root, root);
    assert_eq!(due[0].plans, vec!["forge-widget-42-fix-issue".to_string()]);
    assert_eq!(
        due[0].tickets,
        vec!["forge-widget-42-fix-issue.ticket".to_string()]
    );
    assert_eq!(due[0].item.as_deref(), Some("forge:widget/42"));
}

/// The key is narrowed to the matter a reader named, and to no other — and
/// with no matter named it is every matter the record knows, which is what
/// a plain `ephor work run` asks for (§FS-005-dispatch.30).
#[test]
fn the_key_reaches_the_matter_it_names_and_every_matter_where_it_names_none() {
    let tmp = tempfile::tempdir().unwrap();
    let named_root = tmp.path().join("a-named/panta");
    let named = due_root(&named_root, &ticket_at("review-1", "fix"));
    let mut beside = due_root(
        &tmp.path().join("b-beside/panta"),
        &ticket_at("review-1", "fix"),
    );
    beside.plans[0].item = Some("forge:widget/7".to_string());
    let read = |reach| {
        due_among(
            &work_config(),
            &[named.clone(), beside.clone()],
            // `review` never asked to run itself, so the sweep has nothing
            // here at all and every row below is the key's own doing.
            &asking(&[]),
            &laying(&[]),
            &empty_ledger(),
            Utc::now(),
            reach,
        )
    };

    assert!(read(Reach::Sweep).is_empty());

    let one = read(Reach::Key(Some("forge:widget/42")));
    assert_eq!(one.len(), 1, "the matter named, and nothing beside it");
    assert_eq!(one[0].root, named_root);

    let every = read(Reach::Key(None));
    assert_eq!(
        every
            .iter()
            .filter_map(|due| due.item.as_deref())
            .collect::<Vec<_>>(),
        ["forge:widget/42", "forge:widget/7"],
        "no matter named is every matter the record knows"
    );
}

/// The failed-start back-off keeps a broken root from turning every sweep
/// into another spawn, which is a rule about a decision nobody is watching.
/// A reader who names the matter is watching, so the key is not held by it
/// (§FS-005-dispatch.30, §FS-005-dispatch.24).
#[test]
fn a_root_resting_under_the_back_off_is_still_the_keys() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    let now = Utc::now();
    let mut ledger = empty_ledger();
    ledger.starts.insert(
        root.to_string_lossy().into_owned(),
        ledger::Start {
            at: now,
            failures: 1,
            says: "the runner refused".to_string(),
        },
    );
    let read = |reach| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            &ledger,
            now,
            reach,
        )
    };

    assert!(read(Reach::Sweep).is_empty(), "it has just failed");
    assert_eq!(
        read(Reach::Key(Some("forge:widget/42"))).len(),
        1,
        "a reader who asks for it now gets it now"
    );
}

/// A root its own run holds is dropped by the sweep in silence, because
/// saying so every sweep would report the ordinary case. The key must be
/// given the row instead: a reader who asked for a run by name is owed the
/// refusal that names the run in the way, with `--force` to lift it, rather
/// than being told the matter holds nothing (§FS-005-dispatch.30,
/// §FS-005-dispatch.24).
#[test]
fn a_root_its_own_run_holds_is_returned_to_the_key_to_be_refused_by_name() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    let holder = hold(&root);
    let read = |reach| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            &empty_ledger(),
            Utc::now(),
            reach,
        )
    };

    assert!(
        read(Reach::Sweep).is_empty(),
        "the sweep says nothing of it"
    );

    let due = read(Reach::Key(Some("forge:widget/42")));
    assert_eq!(
        due.len(),
        1,
        "the key gets the row, and starts nothing on it"
    );
    assert_eq!(
        due[0].held_by.as_deref(),
        Some(root.as_path()),
        "and it names the run that is in the way"
    );
    drop(holder);
}

/// What the key reaches is what ephor's record says is a matter's work, and
/// nothing else: a plan a reader wrote by hand into a work root, or one
/// merely found there, was laid by nobody and is nobody's to start — on
/// either surface (§FS-005-dispatch.30, §FS-005-dispatch.28).
#[test]
fn a_plan_the_record_does_not_know_is_never_the_keys() {
    // A store of its own that no laying in the ledger accounts for.
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let by_hand = laid_root(&root, "fix-issue", &[&ticket_at("ticket", "open")]);
    let read = |group: &runtime::watch::RootPlans, ledger: &Ledger, reach| {
        due_among(
            &work_config(),
            std::slice::from_ref(group),
            &asking(&["fix-gate"]),
            &laying(&["fix-issue"]),
            ledger,
            Utc::now(),
            reach,
        )
    };
    assert!(read(&by_hand, &empty_ledger(), Reach::Sweep).is_empty());
    assert!(
        read(
            &by_hand,
            &empty_ledger(),
            Reach::Key(Some("forge:widget/42"))
        )
        .is_empty(),
        "no record laid it, so no key starts it"
    );
    assert!(read(&by_hand, &empty_ledger(), Reach::Key(None)).is_empty());

    // And a plan the roots hold that the record cannot say a matter for:
    // the sweep judges it by what asked for its tickets, but the key is
    // narrowed by the matter, and this plan is about none the record knows.
    let other = tempfile::tempdir().unwrap();
    let anonymous_root = other.path().join("panta");
    let mut anonymous = due_root(&anonymous_root, &ticket_at("fix-gate-1", "collect"));
    anonymous.plans[0].item = None;
    assert_eq!(
        read(&anonymous, &empty_ledger(), Reach::Sweep).len(),
        1,
        "the sweep starts it: its ticket is from a recipe that asked"
    );
    assert!(
        read(&anonymous, &empty_ledger(), Reach::Key(None)).is_empty(),
        "the key reaches the matters the record knows, and this is none of them"
    );
}

/// Finality and gating are the machine's words, and a root with none to say
/// them can be judged by nobody. The sweep drops such a root in silence
/// because nobody is watching it; the key must be given the row, because
/// otherwise a reader who named the matter is told its work holds nothing
/// when the truth is that the root was never looked into — this ticket's own
/// fault one layer down (§FS-005-dispatch.30, §FS-005-dispatch.15).
#[test]
fn a_root_whose_machine_will_not_read_is_the_keys_to_refuse() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = laid_root(&root, "fix-issue", &[&ticket_at("ticket", "open")]);
    let ledger = laid_ledger(&root, "fix-issue");
    // There, and it will not parse: the other half of the same absence is no
    // `states.yaml` at all, and neither leaves anything to judge by.
    fs::write(root.join("states.yaml"), "this: [is not\n  valid: yaml\n").unwrap();
    let read = |reach| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&[]),
            &laying(&["fix-issue"]),
            &ledger,
            Utc::now(),
            reach,
        )
    };

    assert!(
        read(Reach::Sweep).is_empty(),
        "the sweep drops it in silence, as it always has"
    );

    let due = read(Reach::Key(Some("forge:widget/42")));
    assert_eq!(due.len(), 1, "the key gets the row, to refuse on it");
    let says = due[0].refusal.as_deref().unwrap_or_default();
    assert!(
        says.contains(&root.display().to_string()),
        "and the refusal names the root: {says}"
    );
    assert!(
        due[0].plans.is_empty() && due[0].tickets.is_empty(),
        "there is nothing here to point a run at: {due:?}"
    );

    // A machine that reads is the same root started, so the refusal is about
    // the machine and not about the fixture.
    fs::write(
        root.join("states.yaml"),
        "name: m\nstates:\n  collect:\n    agent: x\n  done:\n    final: true\n",
    )
    .unwrap();
    let due = read(Reach::Key(Some("forge:widget/42")));
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].refusal, None, "{due:?}");
    assert_eq!(due[0].plans, vec!["forge-widget-42-fix-issue".to_string()]);
}

/// Work about a branch belongs in that branch's working tree, and a tree
/// standing on another one holds different code. Dispatch refuses there
/// naming the branch the root is actually on (§FS-005-dispatch.3), and so
/// does the key: the sweep can pass it over in silence because nobody is
/// watching, and a reader who asked for this matter by name is
/// (§FS-005-dispatch.30).
#[test]
fn a_checkout_standing_on_another_branch_is_refused_to_the_key_by_name() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("checkout/panta");
    let checkout = tmp.path().join("checkout");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    let mut ledger = laid_ledger(&root, "fix-issue");
    let entry = ledger.entries.get_mut("forge:widget/42").unwrap();
    entry.checkout = checkout.clone();
    entry.branch = Some("fix/issue-42".to_string());
    // A working tree standing on `main`, which is not where the record says
    // this work belongs.
    fs::create_dir_all(checkout.join(".git")).unwrap();
    fs::write(checkout.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let read = |reach| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            &ledger,
            Utc::now(),
            reach,
        )
    };

    assert!(
        read(Reach::Sweep).is_empty(),
        "the sweep passes it over in silence, as it always has"
    );

    let due = read(Reach::Key(Some("forge:widget/42")));
    assert_eq!(due.len(), 1, "the key gets the row, to refuse on it");
    let says = due[0].refusal.as_deref().unwrap_or_default();
    assert!(
        says.contains("main") && says.contains("fix/issue-42"),
        "the refusal names the branch the checkout is on and the one wanted: {says}"
    );

    // Standing on the branch the record names, the same root starts.
    fs::write(checkout.join(".git/HEAD"), "ref: refs/heads/fix/issue-42\n").unwrap();
    let due = read(Reach::Key(Some("forge:widget/42")));
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].refusal, None, "{due:?}");
    assert_eq!(due[0].plans, vec!["widget-42".to_string()]);
}

/// The screen's run key and `ephor work run` are one ability
/// (§REQ-002-parity.1), so what a reading comes to is decided once: the plans
/// the record named, the refusal of a root nothing may start in, or the
/// matter's own no-work sentence. The key read the matter's own plan id
/// alone, which on a matter whose work was entirely laid pointed the runtime
/// at a plan that is not on disk (§FS-005-dispatch.30).
#[test]
fn the_screens_run_key_hands_over_the_plans_the_record_named() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = laid_root(&root, "fix-issue", &[&ticket_at("ticket", "open")]);
    let ledger = laid_ledger(&root, "fix-issue");
    let due = due_among(
        &work_config(),
        std::slice::from_ref(&group),
        &asking(&[]),
        &laying(&[]),
        &ledger,
        Utc::now(),
        Reach::Key(Some("forge:widget/42")),
    );

    assert_eq!(
        plans_to_run(&due, "forge:widget/42"),
        Ok(vec!["forge-widget-42-fix-issue".to_string()]),
        "the laid plan, which is the only one on disk"
    );

    // A reading with nothing in it is the matter's own sentence and not a
    // start, and it names the matter.
    let says = plans_to_run(&[], "forge:widget/42").expect_err("no plans, no run");
    assert_eq!(says, nothing_to_run(Some("forge:widget/42")));

    // And a root nothing may be started in is the refusal rather than that
    // sentence, which is the whole of the difference.
    fs::write(root.join("states.yaml"), "this: [is not\n  valid: yaml\n").unwrap();
    let unread = due_among(
        &work_config(),
        std::slice::from_ref(&group),
        &asking(&[]),
        &laying(&[]),
        &ledger,
        Utc::now(),
        Reach::Key(Some("forge:widget/42")),
    );
    let says = plans_to_run(&unread, "forge:widget/42").expect_err("nothing may start there");
    assert_eq!(says, unread[0].refusal.clone().unwrap());
    assert_ne!(says, nothing_to_run(Some("forge:widget/42")));
}
/// Open and being worked on right now are different facts, and the row
/// says which (§FS-005-dispatch.23): a ticket a live run holds is marked
/// and toned apart from one merely open, and one on a live root the run
/// has not reached says it will get its turn.
#[test]
fn a_ticket_a_run_has_in_hand_is_marked_apart_from_one_merely_open() {
    let idle = work_status(vec![ticket("fix-gate-1", "fix")]).lines(60);
    assert_eq!(idle[0].tone, Tone::Going);
    assert_eq!(idle[0].marker, "⚙");
    assert_eq!(idle[0].said, "fix-gate · fix");

    let mut held = ticket("fix-gate-1", "fix");
    held.running = true;
    let live = work_status(vec![held]).lines(60);
    assert_eq!(live[0].tone, Tone::Running);
    assert_eq!(live[0].marker, "▶");
    assert_eq!(live[0].said, "fix-gate · fix");

    let mut waiting_its_turn = ticket("fix-gate-2", "fix");
    waiting_its_turn.queued = true;
    let queued = work_status(vec![waiting_its_turn]).lines(60);
    assert_eq!(queued[0].tone, Tone::Going);
    assert_eq!(queued[0].said, "fix-gate · fix · queued");
}

/// A live run that has gone silent wears the badge the board gives it, on
/// the row the reader is already looking at — and only while something is
/// actually running there (§FS-005-dispatch.23, §FS-005-dispatch.15).
#[test]
fn a_quiet_run_says_so_on_the_row_it_is_running() {
    let mut held = ticket("fix-gate-1", "fix");
    held.running = true;
    let mut status = work_status(vec![held]);
    status.quiet = Some(12);
    assert_eq!(status.lines(60)[0].said, "fix-gate · fix · quiet 12m");

    // Nothing running: the badge is not a thing an idle row wears.
    let mut idle = work_status(vec![ticket("fix-gate-1", "fix")]);
    idle.quiet = Some(12);
    assert_eq!(idle.lines(60)[0].said, "fix-gate · fix");
}

/// A parked ticket is still the reader's business first, whatever a run
/// on the root is doing (§FS-005-dispatch.9): it leads, and it is never
/// dressed as running.
#[test]
fn a_parked_ticket_leads_even_while_a_run_is_live_on_its_root() {
    let mut parked = ticket("answer-1", "needs-human");
    parked.waiting = true;
    parked.queued = true;
    let mut held = ticket("fix-gate-1", "fix");
    held.running = true;
    let lines = work_status(vec![held, parked]).lines(60);
    assert_eq!(lines[0].tone, Tone::Waiting);
    assert!(lines[0].said.contains("waiting on you"), "{lines:?}");
    assert_eq!(lines[1].tone, Tone::Running);
}

// ---- a brief kept in the file that owns it (§FS-005-dispatch.34) ----

/// A recipe that keeps its brief in a file beside the project, with the
/// matter's own ask still written inline: both keys compose, and the order
/// they compose in is what these cases are about (§FS-005-dispatch.34.1).
fn instructed_recipe(brief: Option<&str>, brief_file: Option<&str>) -> Recipe {
    let mut recipe = issue_43_recipe("desires");
    recipe.brief = brief.map(str::to_string);
    recipe.brief_file = brief_file.map(str::to_string);
    recipe
}

/// The plan a dispatch wrote, whole.
fn plan_text(project: &Path) -> String {
    fs::read_to_string(issue_43_plan(project)).expect("the plan is on disk")
}

/// The file's text first and the rendered `brief` after it, with the ticket
/// recording which words it was given — on the ticket rather than in the
/// dossier a reopen rewrites (§FS-005-dispatch.34.1, §FS-005-dispatch.34.2).
#[test]
fn a_ticket_carries_the_instruction_first_and_says_which_version_it_got() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let project = tmp.path().join("widget");
    fs::create_dir_all(&project).unwrap();
    let instruction = project.join("DESIRES.md");
    fs::write(&instruction, "# How we work\n\nSpec before code.\n").unwrap();

    let item = issue_43_item();
    let mut dispatcher = issue_43_dispatcher(&project, empty_ledger());
    dispatcher
        .dispatch(
            &item,
            &instructed_recipe(Some("Work {title}."), Some("{root}/DESIRES.md")),
            None,
            false,
        )
        .unwrap();

    let plan = plan_text(&project);
    // Flattened, because a heading inside a plan is a node the runtime would
    // read as a task (§FS-005-dispatch.3).
    assert!(plan.contains("**How we work**"), "{plan}");
    assert!(
        plan.find("Spec before code.") < plan.find("Work Place the work."),
        "{plan}"
    );
    // The bytes as read, so `sha256sum` over the file agrees.
    assert!(
        plan.contains(&format!("instruction: \"{}\"", instruction.display())),
        "{plan}"
    );
    assert!(plan.contains("instruction_sha256: \""), "{plan}");
}

/// The second ticket carries the new words and its own hash, and the first
/// keeps the answer it was given: a hash naming another ticket's text would be
/// worse than none (§FS-005-dispatch.34.2).
#[test]
fn an_edited_instruction_does_not_correct_the_ticket_that_came_before_it() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let project = tmp.path().join("widget");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("DESIRES.md"), "First words.\n").unwrap();

    let item = issue_43_item();
    let recipe = instructed_recipe(None, Some("{root}/DESIRES.md"));
    let mut dispatcher = issue_43_dispatcher(&project, empty_ledger());
    dispatcher.dispatch(&item, &recipe, None, false).unwrap();
    let first = plan_text(&project);
    let first_hash = first
        .lines()
        .find(|line| line.trim_start().starts_with("instruction_sha256:"))
        .expect("the first ticket recorded a hash")
        .trim()
        .to_string();

    fs::write(project.join("DESIRES.md"), "Second words.\n").unwrap();
    dispatcher.dispatch(&item, &recipe, None, false).unwrap();
    let plan = plan_text(&project);
    assert!(plan.contains("First words."), "{plan}");
    assert!(plan.contains("Second words."), "{plan}");
    assert!(plan.contains(&first_hash), "{plan}");
    assert_eq!(
        plan.matches("instruction_sha256:").count(),
        2,
        "each ticket keeps its own: {plan}"
    );
}

/// A rendered path with nothing readable behind it refuses naming the path,
/// and on this side of the mint — no work root and no plan
/// (§FS-005-dispatch.34). The dry run refuses with it, because it promises
/// what the real dispatch would do (§FS-005-dispatch.34.3).
#[test]
fn a_path_with_no_file_behind_it_refuses_before_anything_is_written() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let project = tmp.path().join("widget");
    fs::create_dir_all(&project).unwrap();
    let missing = project.join("DESIRES.md");

    let item = issue_43_item();
    let recipe = instructed_recipe(Some("Work {title}."), Some("{root}/DESIRES.md"));
    let mut dispatcher = issue_43_dispatcher(&project, empty_ledger());
    for dry_run in [true, false] {
        let why = dispatcher
            .dispatch(&item, &recipe, None, dry_run)
            .unwrap_err()
            .to_string();
        assert!(why.contains(&missing.display().to_string()), "{why}");
    }
    assert!(
        !project.join("panta").exists(),
        "a refused dispatch left a work root behind"
    );

    // An empty file is the same hole arriving later: the ticket would ask for
    // nothing at all.
    fs::write(&missing, "\n").unwrap();
    let why = dispatcher
        .dispatch(&item, &recipe, None, false)
        .unwrap_err()
        .to_string();
    assert!(why.contains("empty"), "{why}");
    assert!(!project.join("panta").exists(), "it wrote anyway");
}

/// The menu preview shows what the hand-over would actually carry, and falls
/// back to whatever can be rendered where the file cannot be read: a menu row
/// is a row, and a refusal where the words go is worse than words that are out
/// of date (§FS-005-dispatch.34.3).
#[test]
fn the_preview_shows_the_files_words_and_falls_back_without_them() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let project = tmp.path().join("widget");
    fs::create_dir_all(&project).unwrap();
    let item = issue_43_item();
    let recipe = instructed_recipe(Some("Work {title}."), Some("{root}/DESIRES.md"));
    let mut dispatcher = issue_43_dispatcher(&project, empty_ledger());

    assert_eq!(dispatcher.brief(&item, &recipe), "Work Place the work.");

    fs::write(project.join("DESIRES.md"), "Spec before code.\n").unwrap();
    assert_eq!(
        dispatcher.brief(&item, &recipe),
        "Spec before code.\n\nWork Place the work."
    );
}

/// `recorded_recipe_plans` is the *recipe* reading and stays that
/// (§FS-005-dispatch.35): a workflow-only entry contributes no plan to it, and
/// the one plan it can still yield is the legacy fallback — a file sitting at
/// the entry's own plan path.
///
/// Both halves are stated here because the second is a trap. A count built on
/// this reading is blind to a workflow's laid plan, which is the defect
/// §FS-005-dispatch.35 corrects; and a fixture that puts the laid plan at the
/// entry's path is answered by the fallback rather than by the widened reading,
/// so it would pass before the correction and pin nothing. The widened reading
/// belongs beside this one and never inside it: two other consumers ask this
/// function for recipe roots alone (§FS-005-dispatch.13).
#[test]
fn the_recipe_reading_sees_no_workflow_plan_and_falls_back_only_to_the_entrys_own() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    fs::create_dir_all(&root).unwrap();
    let plan_path = root.join("widget-10.rhei.md");

    let mut entry = entry_for(&root, &plan_path);
    entry.plan_id = "widget-10".to_string();
    entry.dispatches = vec![ledger::Dispatch {
        retired_at: None,
        reply_binding: None,
        reply_path: None,
        ticket: String::new(),
        recipe: "implement".to_string(),
        at: Utc::now(),
        plan: Some("widget-10-implement".to_string()),
        root: Some(root.clone()),
        checkout: None,
        branch: None,
        pools: Vec::new(),
        snapshot: Snapshot::default(),
    }];

    // The laid plan is where the record names it, and this reading cannot see
    // it: the dispatch's root plus the laid plan's own id.
    let laid = root.join("widget-10-implement");
    fs::create_dir_all(&laid).unwrap();
    fs::write(laid.join("index.rhei.md"), "# Rhei: Alpha\n").unwrap();
    assert!(
        recorded_recipe_plans(&entry).is_empty(),
        "the recipe reading grew a workflow plan"
    );
    assert_eq!(recipe_roots(&entry), Vec::<PathBuf>::new());

    // And the one thing that does put a plan back in the list is a file at the
    // entry's own path, which is the fallback rather than the workflow.
    fs::write(&plan_path, "# Rhei: Alpha\n").unwrap();
    let plans = recorded_recipe_plans(&entry);
    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0].path, plan_path);
    assert_eq!(plans[0].plan_id, "widget-10");
}

/// Two machines that disagree about one state, so which of them judged a
/// ticket is readable from the answer. The root's calls `implementing` over;
/// the one a laid workspace carries does not (§FS-005-dispatch.28).
const ROOT_CALLS_IMPLEMENTING_OVER: &str = "name: root-machine\nversion: 1.0\n\nstates:\n  \
     implementing:\n    description: Over, as this root has it.\n    final: true\n  done:\n    \
     description: Over.\n    final: true\n\ntransitions:\n  - from: implementing\n    to: done\n";
const LAID_CALLS_IMPLEMENTING_GOING: &str = "name: laid-machine\nversion: 1.0\n\nstates:\n  \
     implementing:\n    description: Being built.\n  done:\n    description: Over.\n    \
     final: true\n\ntransitions:\n  - from: implementing\n    to: done\n";

/// A laid plan holding one task, written the way a workflow lays a workspace:
/// a directory of its own, with an index and — where `machine` says so — a
/// states document that answers for its tasks rather than the root's.
fn lay_plan(root: &Path, name: &str, state: &str, machine: Option<&str>, target: bool) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    if let Some(machine) = machine {
        fs::write(dir.join("states.yaml"), machine).unwrap();
    }
    let pin = match target {
        true => "**Target:** claude-code[yolo]\n",
        false => "",
    };
    let index = dir.join("index.rhei.md");
    fs::write(
        &index,
        format!(
            "# Rhei: laid\n**States:** laid-machine\n\n## Tasks\n\n\
             ### Task {name}-1: build it\n**State:** {state}\n{pin}\nbody\n"
        ),
    )
    .unwrap();
    index
}

/// A ledger dispatch that laid `name` in `root`, which is the only shape the
/// report's site produces: no ticket of its own, and a plan name to resolve.
fn laying_dispatch(name: &str, root: &Path) -> ledger::Dispatch {
    ledger::Dispatch {
        retired_at: None,
        reply_binding: None,
        reply_path: None,
        ticket: String::new(),
        recipe: "implement".to_string(),
        at: Utc::now(),
        plan: Some(name.to_string()),
        root: Some(root.to_path_buf()),
        checkout: None,
        branch: None,
        pools: Vec::new(),
        snapshot: Snapshot::default(),
    }
}

/// The widened reading finds a laid plan where the record actually names it
/// (§FS-005-dispatch.35): the *dispatch's* own root joined to the name it
/// recorded, and under the *laid* plan's id rather than the entry's. The
/// entry's own `plan_id` names a file nothing ever wrote, so a reading that
/// went looking there would find the matter's work nowhere.
#[test]
fn recorded_plans_resolves_the_laid_plan_at_the_dispatchs_root_under_its_own_id() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    fs::create_dir_all(&root).unwrap();
    let index = lay_plan(&root, "widget-10-implement", "implementing", None, false);

    let mut entry = entry_for(&root, &root.join("widget-10.rhei.md"));
    entry.plan_id = "widget-10".to_string();
    entry.dispatches = vec![laying_dispatch("widget-10-implement", &root)];

    let work = recorded_plans(&entry);
    assert_eq!(work.unread.len(), 0);
    assert_eq!(work.plans.len(), 1, "the laid plan was not found");
    assert_eq!(work.plans[0].path, index);
    assert_eq!(work.plans[0].plan_id, "widget-10-implement");
    assert_eq!(work.plans[0].root, root);
    assert_eq!(work.plans[0].laid.as_deref(), Some("widget-10-implement"));
}

/// A workflow-only entry has open tickets, and which of them are over is the
/// laid plan's own machine's answer where the workspace carries one
/// (§FS-005-dispatch.35, §FS-005-dispatch.28). The two machines here disagree
/// about `implementing` on purpose: a grounded workspace carries its own
/// states, and judging its tasks by the root's would call work that is going
/// finished. Where the workspace declares none, the root's is in force.
#[test]
fn a_workflow_only_entrys_tickets_are_judged_by_the_laid_plans_own_machine() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("states.yaml"), ROOT_CALLS_IMPLEMENTING_OVER).unwrap();
    let index = lay_plan(
        &root,
        "widget-10-implement",
        "implementing",
        Some(LAID_CALLS_IMPLEMENTING_GOING),
        false,
    );

    let mut entry = entry_for(&root, &root.join("widget-10.rhei.md"));
    entry.plan_id = "widget-10".to_string();
    entry.dispatches = vec![laying_dispatch("widget-10-implement", &root)];

    let config = work_config();
    let status = status_of_entry(&config, &entry, None);
    assert_eq!(status.tickets.len(), 1, "the laid task was not counted");
    assert_eq!(status.open_tickets(), 1, "the root's machine judged it");
    assert!(!status.missing);
    assert_eq!(status.unread_workflows, 0);
    let open = status.open_at.expect("the matter is still at something");
    assert_eq!(open.plan, index);
    assert_eq!(open.ticket, "widget-10-implement-1");
    assert_eq!(open.state, "implementing");

    // With no machine of its own the workspace is judged by the root's, which
    // is what `Ok(None)` from the plan's own reading means.
    fs::remove_file(root.join("widget-10-implement/states.yaml")).unwrap();
    let status = status_of_entry(&config, &entry, None);
    assert_eq!(status.open_tickets(), 0, "the root's machine was not asked");
    assert!(status.open_at.is_none());
}

/// A workflow plan laid in the root the matter's own plan already stands in
/// yields both (§FS-005-dispatch.35). This is why the widened reading is a
/// function of its own: `recorded_recipe_plans` collapses placements by root,
/// which is right for the one plan ephor writes per root and would lose the
/// recipe plan's tickets the moment a workflow lays a second beside it.
#[test]
fn a_workflow_plan_sharing_a_root_with_the_matters_own_yields_both() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("states.yaml"), LAID_CALLS_IMPLEMENTING_GOING).unwrap();
    let own = root.join("widget-10.rhei.md");
    fs::write(
        &own,
        "# Rhei: demo\n**States:** laid-machine\n\n## Tasks\n\n\
         ### Task implement-1: the recipe's own\n**State:** implementing\n\nbody\n",
    )
    .unwrap();
    let laid = lay_plan(&root, "widget-10-implement", "implementing", None, false);

    let mut entry = entry_for(&root, &own);
    entry.plan_id = "widget-10".to_string();
    entry.dispatches = vec![
        ledger::Dispatch {
            retired_at: None,
            reply_binding: None,
            reply_path: None,
            ticket: "implement-1".to_string(),
            recipe: "implement".to_string(),
            at: Utc::now(),
            plan: None,
            root: Some(root.clone()),
            checkout: None,
            branch: None,
            pools: Vec::new(),
            snapshot: Snapshot::default(),
        },
        laying_dispatch("widget-10-implement", &root),
    ];

    assert_eq!(
        recorded_recipe_plans(&entry).len(),
        1,
        "the recipe reading is unchanged and still one plan per root"
    );
    let work = recorded_plans(&entry);
    assert_eq!(
        work.plans.iter().map(|plan| &plan.path).collect::<Vec<_>>(),
        vec![&own, &laid],
        "one of the two plans in this root was lost"
    );

    let status = status_of_entry(&work_config(), &entry, None);
    let mut ids: Vec<&str> = status.tickets.iter().map(|t| t.id.as_str()).collect();
    ids.sort();
    assert_eq!(ids, ["implement-1", "widget-10-implement-1"]);
    assert_eq!(status.open_tickets(), 2);
}

/// A laid plan that is gone is unread, not finished (§FS-005-dispatch.35). A
/// count of open tickets says zero for both, which is why the count of what
/// could not be read sits beside it — and why the entry reports as missing
/// rather than as work that is over.
#[test]
fn an_absent_laid_plan_is_unread_and_reports_the_entry_as_missing() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    fs::create_dir_all(&root).unwrap();

    let mut entry = entry_for(&root, &root.join("widget-10.rhei.md"));
    entry.plan_id = "widget-10".to_string();
    entry.dispatches = vec![laying_dispatch("widget-10-implement", &root)];

    let work = recorded_plans(&entry);
    assert!(work.plans.is_empty());
    assert_eq!(work.unread.len(), 1);

    let status = status_of_entry(&work_config(), &entry, None);
    assert_eq!(status.open_tickets(), 0);
    assert_eq!(status.unread_workflows, 1);
    assert!(status.missing, "an unreadable laid plan is a missing plan");
    assert_eq!(status.badge(64), "⚠ plan missing");
}

/// One plan of a matter's unreadable and another going is a matter that is
/// missing a plan *and* has work to show, and every surface says both
/// (§FS-005-dispatch.30, §FS-005-dispatch.35). `missing` answers the record —
/// something the ledger named could not be read — and is not the same
/// question as whether there is anything here to read, which is what a row
/// with one line to spend is asking.
#[test]
fn a_going_plan_beside_an_unreadable_one_is_said_on_the_row_as_well() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("states.yaml"), LAID_CALLS_IMPLEMENTING_GOING).unwrap();
    lay_plan(&root, "going-implement", "implementing", None, false);

    let mut entry = entry_for(&root, &root.join("widget-10.rhei.md"));
    entry.plan_id = "widget-10".to_string();
    entry.dispatches = vec![
        laying_dispatch("going-implement", &root),
        laying_dispatch("gone-implement", &root),
    ];

    let status = status_of_entry(&work_config(), &entry, None);
    assert!(status.missing, "the record named a plan nobody could read");
    assert_eq!(status.unread_workflows, 1);
    assert_eq!(
        status.open_tickets(),
        1,
        "the readable plan was not counted"
    );
    assert!(
        !status.unreadable(),
        "a matter with a task at implementing has something to read"
    );

    let badge = status.badge(64);
    assert!(
        badge.starts_with("⚙ going-implement-1 · implementing"),
        "the row led with the unreadable plan instead of the going one: {badge}"
    );
    assert!(
        badge.contains("⚠ a plan is missing"),
        "the row dropped the plan nobody could read: {badge}"
    );
    let said: Vec<String> = status
        .lines(64)
        .iter()
        .map(|line| line.said.clone())
        .collect();
    assert_eq!(
        said,
        vec!["going-implement-1 · implementing", "a plan is missing"],
        "the work screen and the row do not say the same two things"
    );
}

/// A plan the record names and nobody can read does not strip the hand off a
/// run over a matter whose other plan is readable and open
/// (§FS-005-dispatch.14, §FS-005-dispatch.35): the tasks that did read still
/// resolve the flags, and that one plan could not be read is said through the
/// notes this resolution already answers with rather than swallowed.
#[test]
fn an_unreadable_plan_beside_a_readable_one_is_noted_and_not_a_silent_refusal() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("states.yaml"), LAID_CALLS_IMPLEMENTING_GOING).unwrap();
    lay_plan(&root, "going-implement", "implementing", None, false);

    let item = issue_43_item();
    let mut entry = entry_for(&root, &root.join("widget-10.rhei.md"));
    entry.project = item.project.clone();
    entry.plan_id = "widget-10".to_string();
    entry.dispatches = vec![
        laying_dispatch("going-implement", &root),
        laying_dispatch("gone-implement", &root),
    ];
    let mut ledger = empty_ledger();
    ledger.entries.insert(item.id.clone(), entry.clone());
    let mut dispatcher = issue_43_dispatcher(tmp.path(), ledger);

    let (_, notes) = dispatcher.run_hand_for(&item.id);
    assert!(
        notes.iter().any(|note| note.contains("could not be read")),
        "the resolution returned without saying a plan was unreadable: {notes:?}"
    );

    // And where there really is nothing to read, there is nothing to resolve
    // from and nothing to say about a hand.
    let mut alone = entry.clone();
    alone.dispatches = vec![laying_dispatch("gone-implement", &root)];
    let status = dispatcher.status_of(&alone, None);
    assert!(status.unreadable());
    assert!(dispatcher.run_hand(&alone, &status).is_none());
}

/// The legacy fallback fires only where the *widened* reading placed nothing
/// (§FS-005-dispatch.35). A matter whose work is a plan a workflow laid has
/// no recipe placement at all, so a fallback applied over the recipe list
/// alone would read the entry's own plan path beside the laid plan — a file
/// ephor never wrote for this entry, whose task would then lead the row
/// (§FS-005-dispatch.19). It stays quiet for the plan the record named and
/// nobody could read as well: the fallback is for a record that names no
/// plan at all, and a stray file may not answer for one that is gone.
#[test]
fn the_legacy_fallback_does_not_fire_beside_a_plan_a_workflow_laid() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("states.yaml"), LAID_CALLS_IMPLEMENTING_GOING).unwrap();
    let laid = lay_plan(&root, "widget-10-implement", "done", None, false);
    // A readable file at the entry's own plan path, which nothing wrote for
    // this entry — the shape the fallback used to pick up.
    let stray = root.join("widget-10.rhei.md");
    fs::write(
        &stray,
        "# Rhei: stray\n**States:** laid-machine\n\n## Tasks\n\n\
         ### Task stray-1: not this matter's\n**State:** implementing\n\nbody\n",
    )
    .unwrap();

    let mut entry = entry_for(&root, &stray);
    entry.plan_id = "widget-10".to_string();
    entry.dispatches = vec![laying_dispatch("widget-10-implement", &root)];

    let work = recorded_plans(&entry);
    assert_eq!(
        work.plans.iter().map(|plan| &plan.path).collect::<Vec<_>>(),
        vec![&laid],
        "the fallback fired beside the plan the workflow laid"
    );

    let status = status_of_entry(&work_config(), &entry, None);
    assert_eq!(
        status.open_tickets(),
        0,
        "the stray file's task was counted"
    );
    assert_eq!(
        status.tickets.len(),
        1,
        "the laid plan's task is the matter's only work"
    );

    // And the recipe reading keeps its own contract, which `recipe_roots` and
    // the drafted reply read: there, the fallback is what a ledger written
    // before provenance existed resolves through.
    let plans = recorded_recipe_plans(&entry);
    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0].path, stray);

    // And where the laid plan the record named cannot be read, the record
    // still named one: the fallback stays quiet, so the stray file does not
    // answer for the plan that is gone and the entry is left for `--missing`
    // rather than being made to look as if its work were going.
    let mut unread = entry.clone();
    unread.dispatches = vec![laying_dispatch("gone-implement", &root)];
    let work = recorded_plans(&unread);
    assert!(
        work.plans.is_empty(),
        "the fallback fired beside a laid plan the record named but nobody could read"
    );
    assert_eq!(work.unread.len(), 1);

    let status = status_of_entry(&work_config(), &unread, None);
    assert!(
        status.tickets.is_empty(),
        "the stray file's task was counted"
    );
    assert!(status.unreadable());
}

/// The drafted-reply contract is untouched by the widening
/// (§FS-005-dispatch.13, §FS-005-dispatch.35). `recipe_roots` still names only
/// the roots ephor wrote a plan in, so a reply a workflow's run left in its
/// own root is not offered as if a recipe ticket had drafted it — which is
/// the reason the widened reading had to be a new function.
#[test]
fn a_reply_left_in_a_workflow_root_is_not_offered_as_the_matters_proposal() {
    let tmp = tempfile::tempdir().unwrap();
    let recipe_root = tmp.path().join("checkout/panta");
    let workflow_root = tmp.path().join("project/panta");
    let plan_id = "forge-widget-42";
    plant(&recipe_root, &format!("{plan_id}.rhei.md"), "recipe work");
    fs::create_dir_all(&workflow_root).unwrap();
    lay_plan(&workflow_root, "laid-review", "implementing", None, false);

    let item = issue_43_item();
    let mut ledger = empty_ledger();
    let mut entry = entry_for(
        &recipe_root,
        &recipe_root.join(format!("{plan_id}.rhei.md")),
    );
    entry.project = item.project.clone();
    entry.plan_id = plan_id.to_string();
    entry.dispatches = vec![
        ledger::Dispatch {
            retired_at: None,
            reply_binding: None,
            reply_path: None,
            ticket: "answer-1".to_string(),
            recipe: "answer".to_string(),
            at: Utc::now(),
            plan: None,
            root: Some(recipe_root.clone()),
            checkout: None,
            branch: None,
            pools: Vec::new(),
            snapshot: Snapshot::of(&item),
        },
        laying_dispatch("laid-review", &workflow_root),
    ];
    ledger.entries.insert(item.id.clone(), entry.clone());

    // The widened reading reaches both roots; the recipe reading reaches one.
    assert_eq!(recorded_plans(&entry).plans.len(), 2);
    assert_eq!(recipe_roots(&entry), vec![recipe_root.clone()]);

    let reply = runtime::results::reply_path(&workflow_root, plan_id);
    fs::create_dir_all(reply.parent().unwrap()).unwrap();
    fs::write(reply, "What the workflow's run drafted.\n").unwrap();
    let dispatcher = issue_43_dispatcher(tmp.path(), ledger);
    assert!(
        dispatcher.proposal(&item).is_none(),
        "a workflow root's reply was offered as the matter's own"
    );

    // And the recipe root's reply is still found, so the reading did not
    // simply stop answering.
    let reply = runtime::results::reply_path(&recipe_root, plan_id);
    fs::create_dir_all(reply.parent().unwrap()).unwrap();
    fs::write(reply, "What the recipe ticket drafted.\n").unwrap();
    assert_eq!(
        dispatcher.proposal(&item).expect("the recipe reply").text,
        "What the recipe ticket drafted."
    );
}

/// A laid task now takes part in resolving the hand a run is started with
/// (§FS-005-dispatch.14, §FS-005-dispatch.30) — and one carrying its own
/// `**Target:**` line is its own authority, so it contributes nothing and the
/// run carries no flags on its account. This is the pinned case the
/// grounded-ticket workspaces this project runs are written in.
#[test]
fn a_target_pinned_laid_task_contributes_no_flags_to_the_run() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("states.yaml"), LAID_CALLS_IMPLEMENTING_GOING).unwrap();
    lay_plan(&root, "widget-10-implement", "implementing", None, true);

    let item = issue_43_item();
    let mut entry = entry_for(&root, &root.join("widget-10.rhei.md"));
    entry.project = item.project.clone();
    entry.plan_id = "widget-10".to_string();
    entry.dispatches = vec![laying_dispatch("widget-10-implement", &root)];
    let mut ledger = empty_ledger();
    ledger.entries.insert(item.id.clone(), entry.clone());
    let mut dispatcher = issue_43_dispatcher(tmp.path(), ledger);

    let status = dispatcher.status_of(&entry, None);
    let ticket = status.tickets.first().expect("the laid task is read");
    assert_eq!(
        ticket.pinned,
        Some(plan::Pin::Target),
        "the laid task's own execution line was not read"
    );
    assert!(
        dispatcher.run_hand(&entry, &status).is_none(),
        "a run took flags from a task that names its own target"
    );
}

// ---------------------------------------------------------------------------
// agent-grounds/ephor#127 — a plan's name is a function of the matter's id
// (§FS-005-dispatch.2, §FS-005-dispatch.3, §FS-005-dispatch.3.1,
// §FS-005-dispatch.5).
// ---------------------------------------------------------------------------

/// The two matters the report is about, as the feed keys them: their ids differ
/// only in where the punctuation falls, so the readable half of each is the
/// same string.
const COLLIDING: [(&str, &str, &str); 2] = [
    (
        "rhei:window.retry-1",
        "Widen the retry window",
        "rhei-window-retry-1-17bbeb3b",
    ),
    (
        "rhei:window-retry.1",
        "Shorten the reset",
        "rhei-window-retry-1-5ff4987f",
    ),
];

/// The stem both of them are reduced to where the digest is not part of it.
const PRE_DIGEST: &str = "rhei-window-retry-1";

fn matter(id: &str, title: &str) -> crate::feed::model::Item {
    crate::feed::model::Item {
        id: id.to_string(),
        project: "widget".to_string(),
        source: "rhei".to_string(),
        kind: crate::feed::model::ItemKind::Task,
        role: None,
        title: title.to_string(),
        url: None,
        state: Some("pending".to_string()),
        needs_response: false,
        updated_at: chrono::DateTime::parse_from_rfc3339("2026-09-29T03:40:00Z")
            .unwrap()
            .with_timezone(&Utc),
        raw: serde_json::json!({}),
    }
}

/// Every plan file in a work root, by file name and sorted, so an assertion
/// reads as the listing a person would get.
fn plans_in(root: &Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(root)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|name| name.ends_with(plan::PLAN_SUFFIX))
                .collect()
        })
        .unwrap_or_default();
    found.sort();
    found
}

/// The ticket section whose own heading is about `title`. The sections are
/// taken after the `### Task ` heading and matched on that heading alone: the
/// metadata block above them records every matter's title, so a match anywhere
/// in the text would let the preamble answer for a ticket.
fn ticket_about(text: &str, title: &str) -> Option<String> {
    text.split("### Task ")
        .skip(1)
        .find(|section| {
            section
                .lines()
                .next()
                .is_some_and(|heading| heading.contains(title))
        })
        .map(String::from)
}

/// A plan on disk at `stem`, with one ticket recording `id` as its matter —
/// the state a collision leaves behind, built out of a real dispatch rather
/// than hand-written plan syntax so the metadata block is the one ephor writes.
fn plan_about(dispatcher: &mut Dispatcher, root: &Path, id: &str, at_stem: &str) -> PathBuf {
    let elsewhere = matter(id, "Work about something else");
    dispatcher
        .dispatch(&elsewhere, &issue_43_recipe("task-work"), None, false)
        .expect("the other matter is dispatched");
    let written = root.join(format!("{}{}", plan::plan_id(id), plan::PLAN_SUFFIX));
    let wanted = root.join(format!("{at_stem}{}", plan::PLAN_SUFFIX));
    if written != wanted {
        fs::rename(&written, &wanted).expect("the other matter's plan is moved to this stem");
    }
    dispatcher.ledger.entries.remove(id);
    wanted
}

/// A root holding one matter's plan, result and proposed reply at the stem it
/// had before the digest, and a ledger entry naming that stem — what every
/// machine that has run `ephor work dispatch` has on disk
/// (§FS-005-dispatch.3.1). Returns the work root.
///
/// The plan's first ticket has finished, so the plan's own bytes carry the
/// result block the runtime writes — keyed to the plan's stem, and the one
/// record inside a plan that a rename can leave naming nothing. Beside it are
/// the two things the runtime leaves in a root that ephor never wrote: the
/// plan's writer sidecar, which is named after the plan's path, and a past run's
/// transcript, which is named after the invocation.
fn root_named_before_the_digest(tmp: &Path, id: &str, title: &str) -> (PathBuf, PathBuf) {
    let project = tmp.join("widget");
    let root = project.join("panta");
    fs::create_dir_all(&root).unwrap();
    let plan = root.join(format!("{PRE_DIGEST}{}", plan::PLAN_SUFFIX));
    fs::write(&plan, finished_plan_at_the_pre_digest_stem(title)).unwrap();
    // rhei's per-plan writer lock: a permanent sibling sidecar of the plan's
    // path, so it is named after the path and not after the work.
    fs::write(
        root.join(format!("{PRE_DIGEST}{}.lock", plan::PLAN_SUFFIX)),
        "",
    )
    .unwrap();
    let results = root.join("runtime/results");
    fs::create_dir_all(&results).unwrap();
    fs::write(
        results.join(format!("{PRE_DIGEST}.task-work-1.md")),
        "## Result\n\nthe window was widened\n",
    )
    .unwrap();
    let artifacts = root.join("runtime/ephor");
    fs::create_dir_all(&artifacts).unwrap();
    fs::write(
        artifacts.join(format!("{PRE_DIGEST}.reply.md")),
        "a reply nobody has posted\n",
    )
    .unwrap();
    let logs = root.join("runtime/logs");
    fs::create_dir_all(&logs).unwrap();
    fs::write(logs.join(past_runs_transcript()), "what the agent said\n").unwrap();
    let _ = id;
    (project, root)
}

/// The plan a machine has on disk once this matter's first ticket has finished,
/// at the stem it had before the digest (§FS-005-dispatch.3.1).
///
/// Two places in it begin with the stem, and only one of them is a reference to
/// it: the result block names the ticket and links the file written under that
/// name, while the ticket's prose names the plan file this matter had before the
/// digest — a sentence that stays true whatever the plan is called now, and that
/// a carry-over replacing every occurrence of the stem would make false.
fn finished_plan_at_the_pre_digest_stem(title: &str) -> String {
    format!(
        "# Rhei: {title}\n\
         **States:** ephor-work\n\n\
         ## Tasks\n\n\
         ### Task task-work-1: {title}\n\
         **State:** done\n\
         **Provides:** finding\n\n\
         The window resets per attempt, which is not what the docs say.\n\
         Before the digest this matter's plan was {PRE_DIGEST}{}.\n\n\
         > **Result:** \
         [{PRE_DIGEST}.task-work-1](runtime/results/{PRE_DIGEST}.task-work-1.md)\n",
        plan::PLAN_SUFFIX,
    )
}

/// A transcript a past run left under `runtime/logs/`. It has the stem inside its
/// name but does not begin with it — the invocation it is named after does — which
/// is why the carry-over leaves it where it is (§FS-005-dispatch.3.1).
fn past_runs_transcript() -> String {
    format!("task-{PRE_DIGEST}.task-work-1-fix-cld.log")
}

/// The one edit a carry-over may make inside a plan's bytes: the result block's
/// label and the path it links, both moved from `from` to `to`
/// (§FS-005-dispatch.3.1). Applied to the bytes a plan had before, this is the
/// whole of what it may have afterwards.
fn with_the_result_block_at(text: &str, ticket: &str, from: &str, to: &str) -> String {
    text.replace(
        &format!("[{from}.{ticket}](runtime/results/{from}.{ticket}.md)"),
        &format!("[{to}.{ticket}](runtime/results/{to}.{ticket}.md)"),
    )
}

/// A ledger holding one entry for `id`, recording the pre-digest stem.
fn ledger_naming_the_pre_digest_stem(id: &str, title: &str, root: &Path) -> Ledger {
    let mut ledger = empty_ledger();
    ledger.entries.insert(
        id.to_string(),
        Entry {
            retirements: Vec::new(),
            project: "widget".to_string(),
            title: title.to_string(),
            url: None,
            root: root.to_path_buf(),
            checkout: root.parent().unwrap().to_path_buf(),
            branch: None,
            plan_id: PRE_DIGEST.to_string(),
            plan: root.join(format!("{PRE_DIGEST}{}", plan::PLAN_SUFFIX)),
            dispatches: Vec::new(),
            pool: None,
        },
    );
    ledger
}

/// The report itself, end to end (agent-grounds/ephor#127). Two matters whose
/// ids differ only in punctuation, dispatched into **one shared work root**
/// with nothing minted and really written: two plan files, one ticket each, and
/// neither ticket ordered behind the other.
///
/// A shared stem does not merely misname a file. The second matter's ticket is
/// written into the first matter's record and ordered after it
/// (§FS-005-dispatch.5), so a run will not reach it until work about something
/// else is finished — and both dispatches exit saying they opened the work
/// (§FS-005-dispatch.3).
#[test]
fn two_matters_that_read_down_to_one_slug_get_two_plans() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let project = tmp.path().join("widget");
    fs::create_dir_all(&project).unwrap();
    let root = project.join("panta");

    let mut dispatcher = issue_43_dispatcher(&project, empty_ledger());
    for (id, title, _) in COLLIDING {
        dispatcher
            .dispatch(
                &matter(id, title),
                &issue_43_recipe("task-work"),
                None,
                false,
            )
            .expect("both matters are handed over");
    }
    dispatcher.save().unwrap();

    // One plan per matter, and the names §FS-005-dispatch.2 pins.
    assert_eq!(
        plans_in(&root),
        vec![
            format!("{}{}", COLLIDING[0].2, plan::PLAN_SUFFIX),
            format!("{}{}", COLLIDING[1].2, plan::PLAN_SUFFIX),
        ],
        "two matters that read down to one slug share a plan file"
    );

    for (id, title, stem) in COLLIDING {
        let path = root.join(format!("{stem}{}", plan::PLAN_SUFFIX));
        let text = fs::read_to_string(&path).expect("this matter has a plan of its own");
        assert!(text.contains(title), "{stem} is not about {title}");
        assert_eq!(
            text.matches("### Task ").count(),
            1,
            "{stem} carries more than this matter's own ticket:\n{text}"
        );
        assert!(
            !text.contains("**Prior:**"),
            "this matter's only ticket waits on another matter's:\n{text}"
        );
        // And the other matter is nowhere in it, neither as an id nor as a
        // title: the plan is the record of one matter's work.
        let other = COLLIDING.iter().find(|(other, _, _)| *other != id).unwrap();
        assert!(!text.contains(other.0), "{stem} records {}", other.0);
        assert!(!text.contains(other.1), "{stem} is about {} too", other.1);

        // What ephor recorded and what is on disk are the same file.
        let entry = &dispatcher.ledger.entries[id];
        assert_eq!(entry.plan_id, stem);
        assert_eq!(entry.plan, path);
    }
}

/// A ticket's `**Prior:**` never names a ticket about a different matter
/// (§FS-005-dispatch.5). Injective stems make the reported symptom unreachable,
/// but that is a consequence rather than a guarantee: a plan can still hold a
/// ticket about another matter — an older ephor wrote one, or a hand did — and
/// the ordering is read from the `id` the ticket itself records
/// (§FS-005-dispatch.8) rather than from whichever ticket came last.
///
/// A reopen of the *same* matter still chains, which is the half that says this
/// is a filter and not a removal.
#[test]
fn a_prior_never_names_a_ticket_about_another_matter() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let project = tmp.path().join("widget");
    fs::create_dir_all(&project).unwrap();
    let root = project.join("panta");
    let (id, title, _) = COLLIDING[0];

    // A plan standing where this matter's work belongs, holding one ticket
    // about something else entirely.
    let mut dispatcher = issue_43_dispatcher(&project, empty_ledger());
    let path = plan_about(&mut dispatcher, &root, "rhei:other.9", &plan::plan_id(id));
    let before = fs::read_to_string(&path).unwrap();
    assert!(
        before.contains("rhei:other.9"),
        "the fixture must hold a ticket about another matter:\n{before}"
    );

    // This matter's first ticket is appended to it, and waits on nothing. The
    // sections are taken after the heading so that the metadata block above
    // them — which records every matter's title — cannot answer for a ticket.
    dispatcher
        .dispatch(
            &matter(id, title),
            &issue_43_recipe("task-work"),
            None,
            false,
        )
        .expect("this matter is handed over");
    let text = fs::read_to_string(&path).unwrap();
    let mine = ticket_about(&text, title).expect("this matter's ticket was written");
    assert!(
        !mine.contains("**Prior:**"),
        "this matter's ticket waits on a ticket about another matter:\n{mine}"
    );
    let mine_id = mine.split(':').next().unwrap().trim().to_string();

    // And a reopen of this same matter does chain, to this matter's own last
    // ticket and to no other.
    dispatcher
        .dispatch(
            &matter(id, title),
            &issue_43_recipe("task-work"),
            None,
            false,
        )
        .expect("this matter is reopened");
    let text = fs::read_to_string(&path).unwrap();
    let last = text
        .split("### Task ")
        .skip(1)
        .last()
        .expect("a reopened ticket was written")
        .to_string();
    assert!(
        last.contains(&format!("**Prior:** Task {mine_id}")),
        "a reopen did not chain to this matter's own last ticket ({mine_id}):\n{last}"
    );
}

/// A plan named before the digest is carried over, once: the plan file, the
/// result the runtime wrote and the reply nobody posted all move to the stem the
/// matter's id renders now, the result block inside the plan is rewritten to name
/// them there, and the recorded name moves with them (§FS-005-dispatch.3.1).
///
/// Together is the whole of it, and that includes the bytes. A record naming a
/// file that is not there is the one outcome a rename must not produce — and the
/// plan's own result block is such a record, so the plan's bytes do change. They
/// change **only** where they name the stem: the ticket's prose, which names the
/// file this matter had before the digest, is a sentence that is still true and is
/// left alone. A second pass moves nothing — the question is answered by looking,
/// so there is nothing written down about whether it has run.
#[test]
fn a_plan_named_before_the_digest_is_carried_over() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let (id, title, digested) = COLLIDING[0];
    let (project, root) = root_named_before_the_digest(tmp.path(), id, title);
    let was = fs::read_to_string(root.join(format!("{PRE_DIGEST}{}", plan::PLAN_SUFFIX))).unwrap();
    let mut dispatcher = issue_43_dispatcher(
        &project,
        ledger_naming_the_pre_digest_stem(id, title, &root),
    );

    let moved = dispatcher
        .carry_over_plan_names()
        .expect("a root named before the digest is carried over");

    // The plan, under its new name, with the one record inside it that names the
    // stem rewritten and nothing else in the file touched.
    let now = root.join(format!("{digested}{}", plan::PLAN_SUFFIX));
    assert_eq!(
        plans_in(&root),
        vec![format!("{digested}{}", plan::PLAN_SUFFIX)],
        "the plan was not carried over, or was left behind at both names"
    );
    let only_the_stem = with_the_result_block_at(&was, "task-work-1", PRE_DIGEST, digested);
    assert_ne!(
        only_the_stem, was,
        "the fixture plan carries no result block, so this assertion pins nothing"
    );
    assert_eq!(
        fs::read_to_string(&now).unwrap(),
        only_the_stem,
        "the plan's bytes are not its old bytes with the result block moved to the \
         new stem and nothing else changed"
    );

    // The runtime's result and the reply nobody posted, keyed by the same stem.
    assert!(
        root.join(format!("runtime/results/{digested}.task-work-1.md"))
            .exists(),
        "the recorded result was not carried over"
    );
    assert!(
        !root
            .join(format!("runtime/results/{PRE_DIGEST}.task-work-1.md"))
            .exists(),
        "the recorded result was left behind at its old name"
    );
    assert!(
        root.join(format!("runtime/ephor/{digested}.reply.md"))
            .exists(),
        "the unposted reply was not carried over"
    );
    assert!(
        !root
            .join(format!("runtime/ephor/{PRE_DIGEST}.reply.md"))
            .exists(),
        "the unposted reply was left behind at its old name"
    );

    // And ephor's own record moved in the same step, so nothing reads as gone.
    let entry = &dispatcher.ledger.entries[id];
    assert_eq!(entry.plan_id, digested);
    assert_eq!(entry.plan, now);

    // It is a fact only ephor knows, so it is said (§REQ-002-parity).
    assert_eq!(
        moved.len(),
        1,
        "what was carried over was not reported: {moved:?}"
    );
    let said = &moved[0];
    assert!(
        said.contains(PRE_DIGEST),
        "the report does not say what moved: {said}"
    );
    assert!(
        said.contains(digested),
        "the report does not say where it went: {said}"
    );

    // Idempotent: a second pass finds nothing left to do and says so.
    let again = dispatcher
        .carry_over_plan_names()
        .expect("a second pass is a no-op");
    assert!(
        again.is_empty(),
        "a carried-over root was carried over twice: {again:?}"
    );
    assert_eq!(
        plans_in(&root),
        vec![format!("{digested}{}", plan::PLAN_SUFFIX)]
    );
    assert_eq!(dispatcher.ledger.entries[id].plan_id, digested);
}

/// A plan the carry-over is **not** moving is rewritten too, where it names the
/// stem that moved: its ordering and the export it consumes are the same kind of
/// record as the moved plan's own result block (§FS-005-dispatch.3.1).
///
/// The runtime resolves an ordering and a consumed export across the whole
/// project, so a reference left at the old stem names a ticket in no plan — and
/// the refusal that follows is about the **root**, which is how one carried-over
/// matter takes every plan beside it down. The export the reference reads moves in
/// the same commit, because rewriting a consumer to read a file nobody moved would
/// answer the validation and lose the work.
#[test]
fn a_plan_beside_the_one_carried_over_is_rewritten_where_it_names_the_old_stem() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let (id, title, digested) = COLLIDING[0];
    let (project, root) = root_named_before_the_digest(tmp.path(), id, title);

    // The export the finished ticket handed on, keyed by the same stem under a
    // third runtime directory that no list of names in ephor mentions.
    let handed_on = root.join(format!("runtime/exports/{PRE_DIGEST}.task-work-1"));
    fs::create_dir_all(&handed_on).unwrap();
    fs::write(handed_on.join("finding.md"), "what the ticket found\n").unwrap();

    // Another matter's plan, which nothing moves, waiting on the ticket that is
    // about to be renamed under it and reading what that ticket produced.
    let beside = root.join(format!("other-matter{}", plan::PLAN_SUFFIX));
    fs::write(
        &beside,
        format!(
            "# Rhei: another matter entirely\n\
             **States:** ephor-work\n\n\
             ## Tasks\n\n\
             ### Task other-1: something unrelated\n\
             **State:** fix\n\
             **Prior:** Task {PRE_DIGEST}.task-work-1\n\
             **Consumes:** {PRE_DIGEST}.task-work-1:finding\n\n\
             Nothing to do with the plan that is carried over, except \
             that it waits on it.\n"
        ),
    )
    .unwrap();
    let was_beside = fs::read_to_string(&beside).unwrap();
    let mut dispatcher = issue_43_dispatcher(
        &project,
        ledger_naming_the_pre_digest_stem(id, title, &root),
    );

    dispatcher
        .carry_over_plan_names()
        .expect("a root named before the digest is carried over");

    // The plan beside it is still where it was, and every reference in it that
    // named the old stem names the new one — and nothing else in it moved.
    let expected = was_beside
        .replace(
            &format!("**Prior:** Task {PRE_DIGEST}.task-work-1"),
            &format!("**Prior:** Task {digested}.task-work-1"),
        )
        .replace(
            &format!("**Consumes:** {PRE_DIGEST}.task-work-1:finding"),
            &format!("**Consumes:** {digested}.task-work-1:finding"),
        );
    assert_eq!(
        fs::read_to_string(&beside).unwrap(),
        expected,
        "the plan beside the one carried over still names the stem that moved, \
         or was rewritten somewhere it does not name it"
    );

    // And the export those references read moved with the ticket that wrote it.
    assert!(
        root.join(format!("runtime/exports/{digested}.task-work-1/finding.md"))
            .exists(),
        "the export the ticket handed on was not carried over"
    );
    assert!(
        !root
            .join(format!("runtime/exports/{PRE_DIGEST}.task-work-1"))
            .exists(),
        "the export the ticket handed on was left behind at its old name"
    );
}

/// The plan's writer sidecar moves with the plan, and what a past run wrote about
/// itself does not (§FS-005-dispatch.3.1).
///
/// A file left behind at a name nothing names any more is the second outcome the
/// rule forbids, and the runtime's per-plan sidecar is the one in plain sight: it
/// is named after the plan's path rather than after the work, so it sits beside
/// the plan in the work root and matches neither half of a move set swept out of
/// the runtime directory. A transcript is the case the same reasoning leaves
/// alone: it is named after the invocation that wrote it, that invocation ran
/// under the old name, and renaming it would falsify the only thing it says.
#[test]
fn the_plans_writer_sidecar_moves_with_it_and_a_past_runs_transcript_stays() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let (id, title, digested) = COLLIDING[0];
    let (project, root) = root_named_before_the_digest(tmp.path(), id, title);
    let mut dispatcher = issue_43_dispatcher(
        &project,
        ledger_naming_the_pre_digest_stem(id, title, &root),
    );

    dispatcher
        .carry_over_plan_names()
        .expect("a root named before the digest is carried over");

    assert!(
        root.join(format!("{digested}{}.lock", plan::PLAN_SUFFIX))
            .exists(),
        "the plan's writer sidecar was not carried over"
    );
    assert!(
        !root
            .join(format!("{PRE_DIGEST}{}.lock", plan::PLAN_SUFFIX))
            .exists(),
        "the plan's writer sidecar was left behind at a name nothing names any more"
    );
    assert!(
        root.join("runtime/logs")
            .join(past_runs_transcript())
            .exists(),
        "a past run's transcript was moved; it is named after the invocation that \
         wrote it, not after the stem"
    );
}

/// A root a run is holding waits (§FS-005-dispatch.3.1). Moving a plan out from
/// under a live run is the one way the carry-over could lose work, and there is
/// nothing to gain by hurrying it — so nothing moves while the root's run lock
/// is held, and the next pass with no run there moves it.
#[test]
fn a_root_a_run_is_holding_is_carried_over_later() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let (id, title, digested) = COLLIDING[0];
    let (project, root) = root_named_before_the_digest(tmp.path(), id, title);
    let mut dispatcher = issue_43_dispatcher(
        &project,
        ledger_naming_the_pre_digest_stem(id, title, &root),
    );

    // A run is there, in the only way the watch can tell (§FS-005-dispatch.15.2).
    fs::create_dir_all(root.join(".rhei")).unwrap();
    fs::write(root.join(".rhei/run.lock"), "").unwrap();
    let holder = fs::File::open(root.join(".rhei/run.lock")).unwrap();
    holder.lock().unwrap();
    assert!(
        runtime::watch::live(&dispatcher.global, &root),
        "the fixture did not make the root read as live"
    );

    let held = dispatcher
        .carry_over_plan_names()
        .expect("a held root is not an error");
    assert!(
        held.is_empty(),
        "a held root was reported as carried over: {held:?}"
    );
    assert_eq!(
        plans_in(&root),
        vec![format!("{PRE_DIGEST}{}", plan::PLAN_SUFFIX)],
        "a plan was moved out from under a live run"
    );
    assert_eq!(dispatcher.ledger.entries[id].plan_id, PRE_DIGEST);

    // The run ends, and the next pass carries it over.
    holder.unlock().unwrap();
    drop(holder);
    let moved = dispatcher
        .carry_over_plan_names()
        .expect("the root is carried over once no run is there");
    assert_eq!(
        moved.len(),
        1,
        "the root was not carried over later: {moved:?}"
    );
    assert_eq!(
        plans_in(&root),
        vec![format!("{digested}{}", plan::PLAN_SUFFIX)]
    );
    assert_eq!(dispatcher.ledger.entries[id].plan_id, digested);
}

/// Where the digested name **and** a pre-digest name each hold a plan about one
/// matter, the carry-over refuses and names both files (§FS-005-dispatch.3).
///
/// Only a mixed pair of binaries reaches this: an older ephor writing into a
/// root that has already been carried over recomputes the pre-digest stem and
/// opens a second plan. Which of two records of the same work to go on with is
/// the reader's call and not ephor's, so it stops, says both paths, and moves
/// and writes nothing.
#[test]
fn both_names_holding_a_plan_is_refused_by_name() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let (id, title, digested) = COLLIDING[0];
    let (project, root) = root_named_before_the_digest(tmp.path(), id, title);
    let old = root.join(format!("{PRE_DIGEST}{}", plan::PLAN_SUFFIX));
    let new = root.join(format!("{digested}{}", plan::PLAN_SUFFIX));
    fs::write(&new, format!("# Rhei: {title}\n\n## Tasks\n")).unwrap();
    let before = (
        fs::read_to_string(&old).unwrap(),
        fs::read_to_string(&new).unwrap(),
    );
    let mut dispatcher = issue_43_dispatcher(
        &project,
        ledger_naming_the_pre_digest_stem(id, title, &root),
    );

    let err = dispatcher
        .carry_over_plan_names()
        .expect_err("two plans about one matter is refused, not resolved");

    let says = err.to_string();
    assert!(
        says.contains(&old.display().to_string()),
        "the refusal must name the plan it found at the old stem: {says}"
    );
    assert!(
        says.contains(&new.display().to_string()),
        "the refusal must name the plan it found at the new stem: {says}"
    );

    // And nothing moved, nothing was written, and the record still says what it
    // said: a refusal leaves the reader exactly what they had.
    assert_eq!(fs::read_to_string(&old).unwrap(), before.0);
    assert_eq!(fs::read_to_string(&new).unwrap(), before.1);
    assert_eq!(dispatcher.ledger.entries[id].plan_id, PRE_DIGEST);
}

/// A carry-over never writes over a file already at the new name: where a
/// result is at the pre-digest stem **and** at the digested one, the matter is
/// refused by name and neither file's bytes move (§FS-005-dispatch.3.1).
///
/// This is the shape the both-names refusal walks its reader into. Told to keep
/// one of two plan files and remove the other, a reader is not told about the
/// results and the artifacts keyed by the same two stems — so the next write
/// verb finds one plan and two results, and a rename would destroy the newer of
/// them silently and for good.
#[test]
fn a_carry_over_onto_a_name_that_is_taken_is_refused_by_name() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let (id, title, digested) = COLLIDING[0];
    let (project, root) = root_named_before_the_digest(tmp.path(), id, title);

    // The reader has done what the both-names refusal told them: kept the plan
    // at the digested name and removed the one at the pre-digest stem. The
    // results of both ephors are still there, one under each stem.
    let old_plan = root.join(format!("{PRE_DIGEST}{}", plan::PLAN_SUFFIX));
    fs::rename(
        &old_plan,
        root.join(format!("{digested}{}", plan::PLAN_SUFFIX)),
    )
    .unwrap();
    let old_result = root.join(format!("runtime/results/{PRE_DIGEST}.task-work-1.md"));
    let new_result = root.join(format!("runtime/results/{digested}.task-work-1.md"));
    fs::write(&new_result, "what the newer binary's run left").unwrap();
    let before = (
        fs::read_to_string(&old_result).unwrap(),
        fs::read_to_string(&new_result).unwrap(),
    );
    let mut dispatcher = issue_43_dispatcher(
        &project,
        ledger_naming_the_pre_digest_stem(id, title, &root),
    );

    let err = dispatcher
        .carry_over_plan_names()
        .expect_err("a carry-over that would write over a file is refused, not made");

    let says = err.to_string();
    assert!(
        says.contains(&old_result.display().to_string()),
        "the refusal must name the file it would have moved: {says}"
    );
    assert!(
        says.contains(&new_result.display().to_string()),
        "the refusal must name the file it would have written over: {says}"
    );

    // Neither file moved, neither was written over, and the record still says
    // what it said: a refusal leaves the reader exactly what they had.
    assert_eq!(fs::read_to_string(&old_result).unwrap(), before.0);
    assert_eq!(fs::read_to_string(&new_result).unwrap(), before.1);
    assert_eq!(dispatcher.ledger.entries[id].plan_id, PRE_DIGEST);

    // And once the reader has separated them, the rest is carried over.
    fs::remove_file(&old_result).unwrap();
    let moved = dispatcher
        .carry_over_plan_names()
        .expect("the root is carried over once no name is taken");
    assert_eq!(
        moved.len(),
        1,
        "the root was not carried over once the collision was resolved: {moved:?}"
    );
    assert_eq!(dispatcher.ledger.entries[id].plan_id, digested);
    assert_eq!(
        fs::read_to_string(&new_result).unwrap(),
        before.1,
        "the newer result was written over after all"
    );
}

/// A line that merely looks like one of those records is left exactly as it was:
/// the carry-over rewrites what the runtime reads as a reference and **only**
/// that (§FS-005-dispatch.3.1).
///
/// The runtime has two rules and each field is held to its own. A result block is
/// a block quote read behind exactly one marker, so a ticket's prose quoting the
/// result block of the plan it reports on — the shape every report about a plan
/// has, this one included — is a record of what another plan said rather than a
/// reference, and an unquoted `**Result:**` is not a result block either. The
/// three metadata fields are read from the trimmed line and never behind a marker
/// at any depth, so a quoted one is prose too. A plan whose bytes changed in any
/// of those places would have been edited rather than carried over, which is the
/// same guarantee as the moved plan's own prose sentence.
#[test]
fn a_line_the_runtime_does_not_read_as_a_reference_is_left_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let (id, title, digested) = COLLIDING[0];
    let (project, root) = root_named_before_the_digest(tmp.path(), id, title);

    // A plan in the same root whose body quotes what another plan records, and
    // names a field of its own that the runtime reads as nothing.
    let quoting = root.join(format!("quoting{}", plan::PLAN_SUFFIX));
    fs::write(
        &quoting,
        format!(
            "# Rhei: a report about the plan beside it\n\
             **States:** ephor-work\n\n\
             ## Tasks\n\n\
             ### Task quoting-1: what the report said\n\
             **State:** fix\n\n\
             The report quoted the finished ticket's own record verbatim, and the \
             ordering above it:\n\n\
             >     > **Result:** \
             [{PRE_DIGEST}.task-work-1](runtime/results/{PRE_DIGEST}.task-work-1.md)\n\
             >     **Prior:** Task {PRE_DIGEST}.task-work-1\n\n\
             A field nobody quoted is not a result block to the runtime either:\n\n\
             **Result:** \
             [{PRE_DIGEST}.task-work-1](runtime/results/{PRE_DIGEST}.task-work-1.md)\n"
        ),
    )
    .unwrap();
    let was_quoting = fs::read_to_string(&quoting).unwrap();
    let mut dispatcher = issue_43_dispatcher(
        &project,
        ledger_naming_the_pre_digest_stem(id, title, &root),
    );

    dispatcher
        .carry_over_plan_names()
        .expect("a root named before the digest is carried over");

    assert_eq!(
        fs::read_to_string(&quoting).unwrap(),
        was_quoting,
        "a line the runtime does not read as a reference was rewritten, so a plan \
         was edited rather than carried over"
    );

    // And the one line in the root that *is* a reference moved, so the fixture
    // is not passing by making the carry-over do nothing at all.
    assert!(
        fs::read_to_string(root.join(format!("{digested}{}", plan::PLAN_SUFFIX)))
            .unwrap()
            .contains(&format!("> **Result:** [{digested}.task-work-1]")),
        "the moved plan's own result block was not carried over"
    );
}

/// A stem-keyed line inside a fenced block is an example and is left alone
/// (§FS-005-dispatch.3.1).
///
/// The runtime makes every line inside a fence text before a field or a result
/// block is recognised, so it reads no reference out of one — a plan explaining
/// what a finished ticket's record looks like is documentation, and rewriting it
/// would edit the plan rather than carry it over. Pinned on a bare fence, which
/// is the shape both readers agree on.
#[test]
fn a_stem_keyed_line_inside_a_fence_is_left_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let (id, title, _) = COLLIDING[0];
    let (project, root) = root_named_before_the_digest(tmp.path(), id, title);

    let showing = root.join(format!("showing{}", plan::PLAN_SUFFIX));
    fs::write(
        &showing,
        format!(
            "# Rhei: what a finished ticket's record looks like\n\
             **States:** ephor-work\n\n\
             ## Tasks\n\n\
             ### Task showing-1: the shape, for a reader\n\
             **State:** fix\n\n\
             A finished ticket records where its result went, and the ticket after \
             it waits on the ticket by name:\n\n\
             ```\n\
             > **Result:** \
             [{PRE_DIGEST}.task-work-1](runtime/results/{PRE_DIGEST}.task-work-1.md)\n\
             **Prior:** Task {PRE_DIGEST}.task-work-1\n\
             ```\n\n\
             Neither line above claims anything.\n"
        ),
    )
    .unwrap();
    let was_showing = fs::read_to_string(&showing).unwrap();
    let mut dispatcher = issue_43_dispatcher(
        &project,
        ledger_naming_the_pre_digest_stem(id, title, &root),
    );

    dispatcher
        .carry_over_plan_names()
        .expect("a root named before the digest is carried over");

    assert_eq!(
        fs::read_to_string(&showing).unwrap(),
        was_showing,
        "a fenced example was rewritten, so a plan was edited rather than carried over"
    );
}

/// A plan source the carry-over cannot read stops nothing, and the reader is told
/// (§FS-005-dispatch.3.1).
///
/// What cannot move stops only itself, and a source whose bytes are not text
/// holds no reference the runtime reads either — so refusing the entry for it
/// would hold a matter back over a file the carry-over has nothing to do with,
/// every turn, on a migration that is meant to happen once. The refusal is kept
/// for a reference that was read and could not be written back.
#[test]
fn a_plan_source_that_cannot_be_read_stops_nothing_and_is_said() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let (id, title, digested) = COLLIDING[0];
    let (project, root) = root_named_before_the_digest(tmp.path(), id, title);

    // A plan file in the root whose bytes are not text and which names nothing
    // about the stem that is moving.
    let unreadable = root.join(format!("unrelated{}", plan::PLAN_SUFFIX));
    fs::write(&unreadable, [b'#', b' ', 0xff, b'\n']).unwrap();
    let mut dispatcher = issue_43_dispatcher(
        &project,
        ledger_naming_the_pre_digest_stem(id, title, &root),
    );

    let moved = dispatcher
        .carry_over_plan_names()
        .expect("a source that cannot be read is not a refusal");

    assert_eq!(
        moved.len(),
        1,
        "a source the carry-over cannot read held the matter back: {moved:?}"
    );
    assert_eq!(
        plans_in(&root),
        vec![
            format!("{digested}{}", plan::PLAN_SUFFIX),
            format!("unrelated{}", plan::PLAN_SUFFIX),
        ],
        "the plan was not carried over past a source that cannot be read"
    );
    assert_eq!(dispatcher.ledger.entries[id].plan_id, digested);

    // It is a fact only ephor has, so it is said, and it names the file
    // (§REQ-002-parity).
    assert!(
        dispatcher
            .notes()
            .iter()
            .any(|note| note.contains(&unreadable.display().to_string())),
        "the source that was passed over was not named: {:?}",
        dispatcher.notes()
    );
}

/// An entry that moved nothing a reader misses but rewrote a plan still says so
/// (§FS-005-dispatch.3.1, §REQ-002-parity).
///
/// A rewritten reference is a path a reader had, in the bytes rather than in a
/// name, so the carry-over that changed it is as much a fact only ephor has as a
/// rename is — and the ticket this rule comes from was filed because the damage
/// was silent when it happened. The other half stands with it: a root whose only
/// move is the writer sidecar and whose plans name nothing has nothing to report,
/// and reports nothing.
#[test]
fn an_entry_that_only_rewrote_a_plan_is_still_reported() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let (id, title, digested) = COLLIDING[0];
    let (project, root) = root_named_before_the_digest(tmp.path(), id, title);

    // This matter's plan and everything a run wrote for it are gone — a root a
    // hand has cleaned out — so the only thing left to move is the writer
    // sidecar, which no reader ever names.
    fs::remove_file(root.join(format!("{PRE_DIGEST}{}", plan::PLAN_SUFFIX))).unwrap();
    fs::remove_file(root.join(format!("runtime/results/{PRE_DIGEST}.task-work-1.md"))).unwrap();
    fs::remove_file(root.join(format!("runtime/ephor/{PRE_DIGEST}.reply.md"))).unwrap();
    // And another matter's plan, which nothing moves, waits on the ticket that
    // was written under the old stem.
    let beside = root.join(format!("other-matter{}", plan::PLAN_SUFFIX));
    fs::write(
        &beside,
        format!(
            "# Rhei: another matter entirely\n\
             **States:** ephor-work\n\n\
             ## Tasks\n\n\
             ### Task other-1: something unrelated\n\
             **State:** fix\n\
             **Prior:** Task {PRE_DIGEST}.task-work-1\n\n\
             It waits on a ticket whose stem is about to move.\n"
        ),
    )
    .unwrap();

    // A second matter whose root holds the sidecar and nothing else: no plan
    // there names the stem, so nothing about it is a fact a reader could want.
    let (quiet_id, quiet_title, _) = COLLIDING[1];
    let quiet = tmp.path().join("quiet/widget/panta");
    fs::create_dir_all(&quiet).unwrap();
    fs::write(
        quiet.join(format!("{PRE_DIGEST}{}.lock", plan::PLAN_SUFFIX)),
        "",
    )
    .unwrap();
    let mut ledger = ledger_naming_the_pre_digest_stem(id, title, &root);
    ledger
        .entries
        .extend(ledger_naming_the_pre_digest_stem(quiet_id, quiet_title, &quiet).entries);
    let mut dispatcher = issue_43_dispatcher(&project, ledger);

    let moved = dispatcher
        .carry_over_plan_names()
        .expect("both roots are carried over");

    assert!(
        fs::read_to_string(&beside)
            .unwrap()
            .contains(&format!("**Prior:** Task {digested}.task-work-1")),
        "the plan beside it still names the stem that moved"
    );
    assert_eq!(
        moved.len(),
        1,
        "a carry-over that rewrote a plan was silent, or one that moved only a \
         sidecar spoke: {moved:?}"
    );
    assert!(
        moved[0].contains(&root.display().to_string()),
        "what was reported is not the root whose plan was rewritten: {}",
        moved[0]
    );
    assert_eq!(
        dispatcher.ledger.entries[quiet_id].plan_id,
        plan::plan_id(quiet_id)
    );
}

/// A writer's sidecar already at the digested name does not hold the matter back:
/// it holds no work, so the rename replaces it (§FS-005-dispatch.3.1).
///
/// The refusal it would otherwise fall into asks a person which of two records of
/// the same work to keep, and an empty advisory lock is not a record of work.
/// Nothing removes one either — the runtime calls it permanent — so the matter
/// would stay refused, and its dispatch stopped, until a hand deleted a file
/// nobody reads. The plan behind a live writer is refused by its own pair, so a
/// sidecar met at the new name on its own is stale by construction.
#[test]
fn a_writer_sidecar_at_the_digested_name_does_not_hold_the_matter_back() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let (id, title, digested) = COLLIDING[0];
    let (project, root) = root_named_before_the_digest(tmp.path(), id, title);
    let taken = root.join(format!("{digested}{}.lock", plan::PLAN_SUFFIX));
    fs::write(&taken, "what an older run left").unwrap();
    let mut dispatcher = issue_43_dispatcher(
        &project,
        ledger_naming_the_pre_digest_stem(id, title, &root),
    );

    let moved = dispatcher
        .carry_over_plan_names()
        .expect("a sidecar at the new name is not a refusal");

    assert_eq!(
        moved.len(),
        1,
        "an empty lock file held the matter back: {moved:?}"
    );
    assert_eq!(
        plans_in(&root),
        vec![format!("{digested}{}", plan::PLAN_SUFFIX)],
        "the plan was not carried over"
    );
    assert!(
        fs::read_to_string(&taken).unwrap().is_empty(),
        "the sidecar the plan brought with it is not the one at the new name"
    );
    assert!(
        !root
            .join(format!("{PRE_DIGEST}{}.lock", plan::PLAN_SUFFIX))
            .exists(),
        "the plan's writer sidecar was left behind at a name nothing names any more"
    );
    assert_eq!(dispatcher.ledger.entries[id].plan_id, digested);
}

/// What a carry-over wrote over is put back when the commit unwinds
/// (§FS-005-dispatch.4, §FS-005-dispatch.3.1).
///
/// A sidecar at the digested name is the one file a carry-over may replace, so
/// the entry's hand-off is what has to hold: the file is journalled before the
/// rename like every other destination, and an error anywhere after it puts the
/// bytes back. Without that, the one pair let past the collision refusal would be
/// the one pair a failed carry-over loses.
#[cfg(unix)]
#[test]
fn a_sidecar_written_over_comes_back_when_the_carry_over_unwinds() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let (id, title, digested) = COLLIDING[0];
    let (project, root) = root_named_before_the_digest(tmp.path(), id, title);
    let taken = root.join(format!("{digested}{}.lock", plan::PLAN_SUFFIX));
    fs::write(&taken, "what an older run left").unwrap();
    let was_taken = fs::read_to_string(&taken).unwrap();

    // The plan and its sidecar move first and the results after them, so a
    // results directory nothing may be written in fails this entry once the
    // sidecar has already been written over.
    let results = root.join("runtime/results");
    fs::set_permissions(&results, fs::Permissions::from_mode(0o555)).unwrap();
    let mut dispatcher = issue_43_dispatcher(
        &project,
        ledger_naming_the_pre_digest_stem(id, title, &root),
    );

    let err = dispatcher
        .carry_over_plan_names()
        .expect_err("a result that cannot move stops its own entry");

    fs::set_permissions(&results, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        err.to_string().contains(
            &results
                .join(format!("{PRE_DIGEST}.task-work-1.md"))
                .display()
                .to_string()
        ),
        "the refusal does not name the file it could not carry over: {err}"
    );
    assert_eq!(
        fs::read_to_string(&taken).unwrap(),
        was_taken,
        "the file the carry-over wrote over was not put back"
    );
    assert_eq!(
        plans_in(&root),
        vec![format!("{PRE_DIGEST}{}", plan::PLAN_SUFFIX)],
        "the plan did not come back to the name the record still gives it"
    );
    assert!(
        root.join(format!("{PRE_DIGEST}{}.lock", plan::PLAN_SUFFIX))
            .exists(),
        "the plan's own writer sidecar did not come back"
    );
    assert_eq!(dispatcher.ledger.entries[id].plan_id, PRE_DIGEST);
}

/// A sidecar the carry-over may replace is one no writer can be holding: where a
/// plan stands at the new name, the matter is held and the pair is said
/// (§FS-005-dispatch.3.1).
///
/// The sidecar is exempt from the collision refusal because an empty lock file
/// holds no work — but it is what a writer takes to say it is writing the plan
/// beside it, so replacing one while that plan is there could leave two writers
/// each holding a lock on the plan. A hand that renamed a plan to the digested
/// name and left the old lock behind is how a root reaches this, so the exemption
/// is read off the plan rather than off the file's emptiness.
#[test]
fn a_sidecar_under_a_plan_that_stands_at_the_new_name_still_holds_the_matter_back() {
    let tmp = tempfile::tempdir().unwrap();
    let _ledger_path = ledger::use_test_path(tmp.path().join("state/work.json"));
    let (id, title, digested) = COLLIDING[0];
    let (project, root) = root_named_before_the_digest(tmp.path(), id, title);

    // What a hand repairing this root by itself leaves: the plan carried over to
    // the digested name, its writer's sidecar beside it, and the old lock file
    // still there. The record has not been moved, so ephor still has the entry.
    fs::rename(
        root.join(format!("{PRE_DIGEST}{}", plan::PLAN_SUFFIX)),
        root.join(format!("{digested}{}", plan::PLAN_SUFFIX)),
    )
    .unwrap();
    let writing = root.join(format!("{digested}{}.lock", plan::PLAN_SUFFIX));
    fs::write(&writing, "").unwrap();
    let mut dispatcher = issue_43_dispatcher(
        &project,
        ledger_naming_the_pre_digest_stem(id, title, &root),
    );

    let err = dispatcher
        .carry_over_plan_names()
        .expect_err("a sidecar beside a plan that stands there is not replaced");

    assert!(
        err.to_string().contains(&writing.display().to_string()),
        "the refusal does not name the sidecar it would have written over: {err}"
    );
    assert!(
        root.join(format!("{PRE_DIGEST}{}.lock", plan::PLAN_SUFFIX))
            .exists(),
        "the old sidecar was moved onto a sidecar a writer may hold"
    );
    assert_eq!(dispatcher.ledger.entries[id].plan_id, PRE_DIGEST);
}

/// A full concurrency ceiling is held as data — scope, id, key, limit and the
/// count its key is over — and the sentence rendered from it is the one the
/// sweep always said (§FS-005-dispatch.24.2).
#[test]
fn a_full_ceiling_is_held_as_data_and_says_what_it_always_said() {
    // The site's working ceiling: the count is the active roots, not the live.
    let site = Capacity::new(
        Ceilings {
            site: Limits {
                concurrent: Some(9),
                active: Some(1),
            },
            site_as_configured: Some(9),
            ..Ceilings::default()
        },
        LiveRuns {
            global: Counts {
                live: 3,
                active: 1,
                parked: 2,
                polling: 0,
            },
            ..LiveRuns::default()
        },
    );
    let hold = site.hold(&["widget".to_string()]).expect("full");
    assert_eq!(
        hold.data(),
        serde_json::json!({
            "kind": "concurrency", "scope": "site", "key": "max_active",
            "limit": 1, "count": 1
        })
    );
    assert_eq!(
        hold.says(),
        "global work.max_active 1 is full (1 active run(s), 2 parked)"
    );

    // A project's own working ceiling names the project.
    let project = Capacity::new(
        Ceilings {
            projects: BTreeMap::from([(
                "widget".to_string(),
                Limits {
                    concurrent: Some(9),
                    active: Some(2),
                },
            )]),
            ..Ceilings::default()
        },
        LiveRuns {
            global: Counts {
                live: 2,
                active: 2,
                parked: 0,
                polling: 0,
            },
            projects: BTreeMap::from([(
                "widget".to_string(),
                Counts {
                    live: 2,
                    active: 2,
                    parked: 0,
                    polling: 0,
                },
            )]),
            ..LiveRuns::default()
        },
    );
    let hold = project.hold(&["widget".to_string()]).expect("full");
    assert_eq!(
        hold.data(),
        serde_json::json!({
            "kind": "concurrency", "scope": "project", "id": "widget",
            "key": "max_active", "limit": 2, "count": 2
        })
    );
    assert_eq!(
        hold.says(),
        "projects.widget.work.max_active 2 is full (2 active run(s), 0 parked)"
    );

    // A project's flight ceiling, and an organization's, which bounds flight
    // alone. The outermost full one is the hold.
    let nested = |site: usize| Ceilings {
        site: flight(site),
        site_as_configured: Some(site),
        organizations: BTreeMap::from([("acme".to_string(), 1)]),
        projects: BTreeMap::from([("widget".to_string(), flight(1))]),
        membership: BTreeMap::from([("widget".to_string(), "acme".to_string())]),
    };
    let live = || LiveRuns {
        global: working(1),
        organizations: BTreeMap::from([("acme".to_string(), 1)]),
        projects: working_each(BTreeMap::from([("widget".to_string(), 1)])),
    };
    let organization = Capacity::new(nested(9), live())
        .hold(&["widget".to_string()])
        .expect("full");
    assert_eq!(
        organization.data(),
        serde_json::json!({
            "kind": "concurrency", "scope": "organization", "id": "acme",
            "key": "max_concurrent", "limit": 1, "count": 1
        })
    );
    assert_eq!(
        organization.says(),
        "organizations.acme.work.max_concurrent 1 is full (1 live run(s))"
    );
    let site = Capacity::new(nested(1), live())
        .hold(&["widget".to_string()])
        .expect("full");
    assert_eq!(
        site.data(),
        serde_json::json!({
            "kind": "concurrency", "scope": "site",
            "key": "max_concurrent", "limit": 1, "count": 1
        })
    );
    assert_eq!(
        site.says(),
        "global work.max_concurrent 1 is full (1 live run(s))"
    );
    let inner = Capacity::new(
        Ceilings {
            site: flight(9),
            site_as_configured: Some(9),
            projects: BTreeMap::from([("widget".to_string(), flight(1))]),
            ..Ceilings::default()
        },
        live(),
    )
    .hold(&["widget".to_string()])
    .expect("full");
    assert_eq!(
        inner.data(),
        serde_json::json!({
            "kind": "concurrency", "scope": "project", "id": "widget",
            "key": "max_concurrent", "limit": 1, "count": 1
        })
    );
    assert_eq!(
        inner.says(),
        "projects.widget.work.max_concurrent 1 is full (1 live run(s))"
    );
}

/// A checkout a live run holds is held as `tree`, naming the root the run was
/// started from and the run where it published an id — and the sentence is
/// the one every surface says about it (§FS-005-dispatch.24.2).
#[test]
fn a_held_checkout_is_held_as_data_and_says_what_it_always_said() {
    let tmp = tempfile::tempdir().unwrap();
    let held = tmp.path().join("panta");
    due_root(&held, &ticket_at("fix-gate-1", "collect"));
    let holder = hold(&held);

    let hold = held_in_this_checkout(&work_config(), &held);
    assert_eq!(hold.says(), live_in_this_checkout(&work_config(), &held));
    assert_eq!(hold.data()["kind"], "tree");
    assert_eq!(hold.data()["root"], held.to_string_lossy().as_ref());

    let named = Hold::Tree {
        root: held.clone(),
        run: Some("acme-run-7".to_string()),
    };
    assert_eq!(named.says(), "a run is live in this checkout: acme-run-7");
    assert_eq!(
        named.data(),
        serde_json::json!({
            "kind": "tree", "root": held.to_string_lossy(), "run": "acme-run-7"
        })
    );
    drop(holder);
}

/// The rest and the stop are two holds, because they promise two different
/// things: `rested` names the instant the root is tried again, `stopped` names
/// no instant at all. Each says the sentence it always said
/// (§FS-005-dispatch.24.2).
#[test]
fn the_rest_and_the_stop_are_two_holds_and_say_what_they_always_said() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    let at: DateTime<Utc> = "2026-09-05T10:00:00Z".parse().unwrap();
    let sweep = |ledger: &Ledger, now| {
        due_among(
            &work_config(),
            std::slice::from_ref(&group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            ledger,
            now,
            Reach::Sweep,
        )
    };

    last_run(&root, "acme-run-1", "failed", false);
    let due = sweep(&remembering(&root, "acme-run-1", 1, at), at);
    let hold = due[0].hold().expect("rested");
    assert_eq!(
        hold.data(),
        serde_json::json!({
            "kind": "rested", "run": "acme-run-1", "count": 1,
            "until": "2026-09-05T10:05:00Z"
        })
    );
    assert_eq!(
        hold.says(),
        "the last run here (acme-run-1) advanced nothing — this root is tried again in 5m"
    );
    assert_eq!(due[0].passed_over().as_deref(), Some(hold.says().as_str()));

    last_run(&root, "acme-run-3", "failed", false);
    let due = sweep(&remembering(&root, "acme-run-2", 2, at), at);
    let hold = due[0].hold().expect("stopped");
    assert_eq!(
        hold.data(),
        serde_json::json!({ "kind": "stopped", "run": "acme-run-3", "count": 3 })
    );
    assert_eq!(
        hold.says(),
        "3 runs in a row here advanced nothing, the last of them acme-run-3 — nothing more \
         will be started on this root until a run advances there or you start one by hand"
    );
}

/// The reader's exclusion is held as the value they gave, and it is the first
/// hold even where the root is resting as well (§FS-005-dispatch.24.2).
#[test]
fn the_readers_exclusion_is_held_as_the_value_given() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let group = due_root(&root, &ticket_at("fix-gate-1", "collect"));
    last_run(&root, "acme-run-1", "failed", false);
    let due = due_among(
        &work_config(),
        std::slice::from_ref(&group),
        &asking(&["fix-gate"]),
        &laying(&[]),
        &empty_ledger(),
        Utc::now(),
        Reach::Sweep,
    );
    let excluded = Excluded::of(vec![(root.clone(), "github:acme/widget#7".to_string())]).mark(due);
    let hold = excluded[0].hold().expect("excluded");
    assert_eq!(
        hold.data(),
        serde_json::json!({ "kind": "excluded", "except": "github:acme/widget#7" })
    );
    assert_eq!(
        hold.says(),
        "--except github:acme/widget#7 — left out of this sweep at your asking"
    );
}

/// A site that lists `chatgw` as the person's own, with `root` as the root
/// their work goes in (§FS-018-private-sources.1).
fn issue_191_site(root: Option<&Path>) -> WorkConfig {
    WorkConfig {
        private: Some(recipe::PrivateSources {
            sources: vec!["chatgw".to_string()],
            root: root.map(|root| root.to_string_lossy().into_owned()),
        }),
        ..work_config()
    }
}

/// A message `chatgw` heard, about widget.
fn issue_191_item() -> crate::feed::model::Item {
    crate::feed::model::Item {
        id: "chatgw:signal/you#1".to_string(),
        source: "chatgw".to_string(),
        ..issue_43_item()
    }
}

/// The private rung answers first and alone: a recipe's own `root` loses to
/// it at the write and at the preview alike, and a source the site does not
/// list climbs the ladder it always did (§FS-018-private-sources.2,
/// §FS-005-dispatch.6.1).
#[test]
fn issue_191_the_private_root_outranks_a_recipes_own() {
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("widget");
    fs::create_dir_all(&project).unwrap();
    let mine = tmp.path().join("me/private/widget");
    let mut dispatcher = issue_43_dispatcher(&project, empty_ledger());
    dispatcher.global = issue_191_site(Some(&tmp.path().join("me/private/{project}")));
    let item = issue_191_item();

    let site = dispatcher
        .site_for(&item, "answer", false, None, Some("{root}/answers"))
        .expect("a private root is a root");
    assert_eq!(site.dir, mine);
    assert_eq!(
        dispatcher.work_root_for(&item, None, Some("{root}/answers")),
        Some(mine)
    );

    let unlisted = issue_43_item();
    let site = dispatcher
        .site_for(&unlisted, "answer", false, None, Some("{root}/answers"))
        .unwrap();
    assert_eq!(site.dir, project.join("answers"));
}

/// Neither refusal falls back to the ladder, because the ladder is the leak:
/// no root declared is refused naming the key and the source, and a root
/// inside the project's own is refused naming the key, what it rendered and
/// the root that holds it — at the write, and as nothing at the preview
/// (§FS-018-private-sources.2).
#[test]
fn issue_191_the_private_rung_refuses_by_name_and_never_falls_back() {
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("widget");
    fs::create_dir_all(&project).unwrap();
    let mut dispatcher = issue_43_dispatcher(&project, empty_ledger());
    let item = issue_191_item();

    dispatcher.global = issue_191_site(None);
    let why = dispatcher
        .site_for(&item, "answer", false, None, None)
        .err()
        .expect("refused")
        .to_string();
    assert!(
        why.contains("work.private.root") && why.contains("chatgw"),
        "{why}"
    );
    assert_eq!(dispatcher.work_root_for(&item, None, None), None);

    dispatcher.global = issue_191_site(Some(Path::new("{root}/private")));
    let why = dispatcher
        .site_for(&item, "answer", false, None, None)
        .err()
        .expect("refused")
        .to_string();
    for word in [
        "work.private.root",
        &*project.join("private").to_string_lossy(),
        &*project.to_string_lossy(),
    ] {
        assert!(why.contains(word), "names {word}: {why}");
    }
    assert_eq!(dispatcher.work_root_for(&item, None, None), None);
}

/// A plan in `root` holding `tickets`, its `fix-gate-1` recorded as about a
/// matter `source` reported where one is given (§FS-005-dispatch.8).
fn issue_191_plan(
    root: &Path,
    plan_id: &str,
    tickets: &str,
    source: Option<&str>,
) -> runtime::watch::PlanRef {
    let path = root.join(format!("{plan_id}.rhei.md"));
    fs::write(
        &path,
        format!("# Rhei: t\n**States:** m\n\n## Tasks\n\n{tickets}"),
    )
    .unwrap();
    if let Some(source) = source {
        let mut plan = Plan::read(&path).unwrap().unwrap();
        plan.set_metadata(
            "fix-gate-1",
            &[
                ("source", source.to_string()),
                ("id", format!("{source}:{plan_id}")),
            ],
        );
        plan.save().unwrap();
    }
    runtime::watch::PlanRef {
        project: "widget".to_string(),
        plan_id: plan_id.to_string(),
        path,
        item: Some(format!("{}:{plan_id}", source.unwrap_or("forge"))),
        title: String::new(),
    }
}

/// The mixed root: a plan about a private matter is never handed to a
/// sweep's run, whatever else it holds, and the root is due for its other
/// plans alone — so the runner is pointed at those and at nothing it would
/// carry the private message into. Left with nothing but the private plan,
/// the root is passed over with the `private` hold, naming each ticket it
/// keeps as `person` does, and no verdict is read of a run nobody started
/// (§FS-018-private-sources.3, §FS-005-dispatch.24, §FS-005-dispatch.24.2).
#[test]
fn issue_191_a_mixed_root_runs_its_other_plans_and_never_the_private_one() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let mut group = due_root(&root, &ticket_at("fix-gate-1", "fix"));
    group.plans.push(issue_191_plan(
        &root,
        "chatgw-dm",
        &format!(
            "{}{}",
            ticket_at("fix-gate-1", "fix"),
            ticket_at("fix-gate-2", "collect")
        ),
        Some("chatgw"),
    ));
    let site = issue_191_site(Some(&tmp.path().join("me")));
    let read = |group: &runtime::watch::RootPlans| {
        due_among(
            &site,
            std::slice::from_ref(group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            &empty_ledger(),
            Utc::now(),
            Reach::Sweep,
        )
    };

    let due = read(&group);
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].plans, vec!["widget-42".to_string()]);
    assert_eq!(due[0].tickets, vec!["widget-42.fix-gate-1".to_string()]);
    assert!(due[0].hold().is_none(), "{:?}", due[0].hold());
    let invocation = runtime::invocation(&due[0].root, &due[0].plans, &[]);
    assert!(
        invocation.contains("--rhei 'widget-42'") && !invocation.contains("chatgw-dm"),
        "{invocation}"
    );

    group.plans.retain(|plan| plan.plan_id == "chatgw-dm");
    let due = read(&group);
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].plans, vec!["chatgw-dm".to_string()]);
    assert!(due[0].verdict.is_none());
    let hold = due[0].hold().expect("held");
    assert_eq!(
        hold.data(),
        serde_json::json!({
            "kind": "private",
            "source": "chatgw",
            "tickets": [
                { "ticket": "chatgw-dm.fix-gate-1", "state": "fix" },
                { "ticket": "chatgw-dm.fix-gate-2", "state": "collect" }
            ]
        })
    );
    let says = hold.says();
    assert!(
        says.contains("chatgw") && says.contains("private"),
        "{says}"
    );
}

/// The hold is asked first: nothing a sweep could wait for lifts it, so it
/// outranks the reader's own `--except` and a gate in its tree. The key is
/// the person's and is never held by it (§FS-005-dispatch.24.2,
/// §FS-005-dispatch.30).
#[test]
fn issue_191_the_private_hold_is_asked_first_and_never_of_the_key() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let mut group = due_root(&root, "");
    group.plans = vec![issue_191_plan(
        &root,
        "chatgw-dm",
        &format!(
            "{}{}",
            ticket_at("fix-gate-1", "fix"),
            subtask_at("fix-gate-1.triage", "needs-human")
        ),
        Some("chatgw"),
    )];
    let site = issue_191_site(Some(&tmp.path().join("me")));
    let read = |reach| {
        due_among(
            &site,
            std::slice::from_ref(&group),
            &asking(&["fix-gate"]),
            &laying(&[]),
            &empty_ledger(),
            Utc::now(),
            reach,
        )
    };
    let due = Excluded::of(vec![(root.clone(), "panta".to_string())]).mark(read(Reach::Sweep));
    assert_eq!(due[0].hold().map(Hold::kind), Some("private"));

    let named = read(Reach::Key(Some("chatgw:chatgw-dm")));
    assert_eq!(named.len(), 1);
    assert!(named[0].private.is_none());
    assert_eq!(named[0].plans, vec!["chatgw-dm".to_string()]);

    // A site that lists nothing starts it as it always did.
    let due = due_among(
        &work_config(),
        std::slice::from_ref(&group),
        &asking(&["fix-gate"]),
        &laying(&[]),
        &empty_ledger(),
        Utc::now(),
        Reach::Sweep,
    );
    assert_eq!(due[0].hold().map(Hold::kind), Some("person"));
}

/// The board finds a private plan by looking, as it finds one under any
/// other root: the private root joins the roots each placement enumerates
/// (§FS-005-dispatch.15, §FS-018-private-sources.2).
#[test]
fn issue_191_the_private_root_is_enumerated() {
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("widget");
    fs::create_dir_all(&project).unwrap();
    let mine = tmp.path().join("me/private/widget");
    plant(&mine, "chatgw-dm.rhei.md", "private work");
    let groups = enumerate_roots(
        &issue_191_site(Some(&tmp.path().join("me/private/{project}"))),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &[placement("widget", &project, None)],
        &empty_ledger(),
    );
    let found: Vec<&Path> = groups
        .iter()
        .flat_map(|group| group.plans.iter().map(|plan| plan.path.as_path()))
        .collect();
    assert_eq!(
        found,
        vec![fs::canonicalize(&mine).unwrap().join("chatgw-dm.rhei.md")]
    );
}

/// What a sweep that would have written work says about a private matter:
/// the `private` hold with its source and no tickets, since none was written;
/// a source the site does not list is no business of the hold's
/// (§FS-018-private-sources.3, §FS-005-dispatch.24.2).
#[test]
fn issue_191_a_sweep_passes_a_private_matter_over_naming_its_source() {
    let tmp = tempfile::tempdir().unwrap();
    let mut dispatcher = issue_43_dispatcher(tmp.path(), empty_ledger());
    dispatcher.global = issue_191_site(Some(tmp.path()));
    let hold = dispatcher
        .swept_past(&issue_191_item())
        .expect("a private matter");
    assert_eq!(
        hold.data(),
        serde_json::json!({ "kind": "private", "source": "chatgw" })
    );
    assert!(dispatcher.swept_past(&issue_43_item()).is_none());
    let outcome = Outcome::PassedOver {
        recipe: "answer".to_string(),
        hold: hold.clone(),
    };
    assert_eq!(outcome.describe(), hold.says());
}

/// Git at `dir`, quietly, with an identity of its own.
fn issue_191_git(dir: &Path, args: &[&str]) -> String {
    let out = crate::git::command()
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-C"])
        .arg(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// A `branch` template would make a workspace for a private matter among the
/// project's checkouts, named from the matter — here the correspondent — and
/// made by the project's own checkout command, which would be handed the whole
/// message. It is refused by name before anything runs: no directory, no
/// branch, no summons, and no root to preview. A source the site does not
/// list still mints, and a workspace already on disk is used as it is
/// (§FS-018-private-sources.2, §FS-005-dispatch.25).
#[test]
fn issue_191_a_private_matter_mints_no_workspace() {
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("widget");
    fs::create_dir_all(&project).unwrap();
    issue_191_git(&project, &["init", "-q", "-b", "main"]);
    issue_191_git(&project, &["commit", "-q", "--allow-empty", "-m", "first"]);
    let mut dispatcher = issue_43_dispatcher(&project, empty_ledger());
    dispatcher.placements.insert(
        "widget".to_string(),
        Some(Placement {
            main_branch: Some("main".to_string()),
            ..placement("widget", &project, Some("{project_root}/{branch}"))
        }),
    );
    dispatcher.global = issue_191_site(Some(&tmp.path().join("me/{project}")));
    let summoned = tmp.path().join("summoned");
    dispatcher.checkouts.insert(
        "widget".to_string(),
        crate::feed::config::CheckoutConfig {
            icon: String::new(),
            description: String::new(),
            command: format!("env > '{}'", summoned.display()),
        },
    );
    let recipe: Recipe = serde_json::from_value(serde_json::json!({
        "id": "answer",
        "description": "draft a reply",
        "state": "fix",
        "brief": "Draft a reply to {title}.",
        "branch": "answer/{title}"
    }))
    .unwrap();
    let item = crate::feed::model::Item {
        title: "Dana".to_string(),
        ..issue_191_item()
    };
    let workspace = project.join("answer/Dana");

    for bound in [true, false] {
        if !bound {
            dispatcher.checkouts.clear();
        }
        let why = dispatcher
            .dispatch(&item, &recipe, None, false)
            .expect_err("refused")
            .to_string();
        for word in [
            "chatgw",
            "private",
            "'answer'",
            "\"branch\": \"answer/{title}\"",
            &*workspace.to_string_lossy(),
        ] {
            assert!(why.contains(word), "names {word}: {why}");
        }
        assert!(!project.join("answer").exists(), "made nothing");
        assert!(!summoned.exists(), "summoned nobody");
        assert_eq!(
            issue_191_git(&project, &["branch", "--list", "answer/*"]),
            ""
        );
        assert!(!tmp.path().join("me").exists(), "wrote no plan");
    }
    assert_eq!(
        dispatcher.work_root_for(&item, Some("answer/{title}"), None),
        None
    );

    let unlisted = crate::feed::model::Item {
        title: "Dana".to_string(),
        ..issue_43_item()
    };
    let site = dispatcher
        .site_for(&unlisted, "answer", false, Some("answer/{title}"), None)
        .expect("an unlisted source mints as ever");
    assert_eq!(site.mint, Some(workspace.clone()));

    fs::create_dir_all(&workspace).unwrap();
    let site = dispatcher
        .site_for(&item, "answer", false, Some("answer/{title}"), None)
        .expect("a workspace on disk is used as it is");
    assert_eq!(site.mint, None);
    assert_eq!(site.checkout.workspace, workspace);
    assert_eq!(site.dir, tmp.path().join("me/widget"));
}

/// A plain `work run` names no matter, so for a private one it is a sweep:
/// a root holding only a private plan is passed over with the `private` hold
/// naming each ticket it keeps, a mixed root runs its other plans alone, and
/// a run naming the private matter still starts it. Blind to `autorun` as
/// ever (§FS-018-private-sources.3, §FS-005-dispatch.30).
#[test]
fn issue_191_a_plain_run_passes_a_private_plan_over() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("panta");
    let mut group = due_root(&root, &ticket_at("fix-gate-1", "fix"));
    group.plans.push(issue_191_plan(
        &root,
        "chatgw-dm",
        &format!(
            "{}{}",
            ticket_at("fix-gate-1", "fix"),
            ticket_at("fix-gate-2", "collect")
        ),
        Some("chatgw"),
    ));
    let site = issue_191_site(Some(&tmp.path().join("me")));
    let read = |group: &runtime::watch::RootPlans, reach| {
        due_among(
            &site,
            std::slice::from_ref(group),
            &BTreeMap::new(),
            &BTreeMap::new(),
            &empty_ledger(),
            Utc::now(),
            reach,
        )
    };

    let due = read(&group, Reach::Key(None));
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].plans, vec!["widget-42".to_string()]);
    assert_eq!(due[0].tickets, vec!["widget-42.fix-gate-1".to_string()]);
    assert!(due[0].hold().is_none(), "{:?}", due[0].hold());

    let named = read(&group, Reach::Key(Some("chatgw:chatgw-dm")));
    assert_eq!(named.len(), 1);
    assert_eq!(named[0].plans, vec!["chatgw-dm".to_string()]);
    assert!(named[0].hold().is_none(), "{:?}", named[0].hold());

    group.plans.retain(|plan| plan.plan_id == "chatgw-dm");
    let due = read(&group, Reach::Key(None));
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].plans, vec!["chatgw-dm".to_string()]);
    assert_eq!(
        due[0].hold().map(Hold::data),
        Some(serde_json::json!({
            "kind": "private",
            "source": "chatgw",
            "tickets": [
                { "ticket": "chatgw-dm.fix-gate-1", "state": "fix" },
                { "ticket": "chatgw-dm.fix-gate-2", "state": "collect" }
            ]
        }))
    );
    assert!(due[0].refusal.is_none());

    let named = read(&group, Reach::Key(Some("chatgw:chatgw-dm")));
    assert_eq!(named[0].plans, vec!["chatgw-dm".to_string()]);
    assert!(named[0].private.is_none());
}

/// A recipe named for a finished matter is refused because the matter is
/// finished, not for a selector field that would also have refused it
/// (§FS-005-dispatch.27.1).
#[test]
fn a_recipe_named_for_a_finished_matter_says_the_matter_is_finished() {
    let tmp = tempfile::tempdir().unwrap();
    let mut dispatcher = issue_43_dispatcher(tmp.path(), empty_ledger());
    dispatcher.global.recipes = vec![serde_json::from_value(serde_json::json!({
        "id": "issue-work", "description": "work the issue", "brief": "Work {title}.",
        "needs_checkout": false, "when": { "kinds": ["issue"] }
    }))
    .unwrap()];
    let mut merged = issue_43_item();
    merged.kind = crate::feed::model::ItemKind::Pr;
    merged.state = Some("merged".to_string());
    assert!(merged.is_finished());

    let says = dispatcher.why_not_offered(&merged, "issue-work");
    assert!(
        says.contains("issue-work") && says.contains(&merged.id),
        "{says}"
    );
    assert!(says.contains("finished"), "{says}");
    assert!(
        !says.contains("selector") && !says.contains("kind"),
        "a selector field was named for a finished matter: {says}"
    );
}

/// A name that is a workflow entry rather than a recipe is pointed at the door
/// that lays it, not told it is unconfigured (§FS-005-dispatch.27.1).
#[test]
fn a_workflow_entry_named_as_a_recipe_is_pointed_at_work_lay() {
    let tmp = tempfile::tempdir().unwrap();
    let mut dispatcher = issue_43_dispatcher(tmp.path(), empty_ledger());
    // Unplaced, so no runtime is asked for the workflows it carries; the entry is configured.
    dispatcher.placements.insert("widget".to_string(), None);
    dispatcher.actions = vec![serde_json::from_value(serde_json::json!({
        "id": "lay-it", "icon": "⛬", "description": "lay the fix",
        "workflow": "supervised-ticket-fix"
    }))
    .unwrap()];
    let item = issue_43_item();

    let says = dispatcher.why_not_offered(&item, "lay-it");
    assert!(says.contains("lay-it") && says.contains(&item.id), "{says}");
    assert!(says.contains("work lay"), "{says}");
    assert!(
        !says.contains("does not apply") && !says.contains("work ask"),
        "{says}"
    );

    // A name that is neither keeps its own sentence and its own door.
    let unknown = dispatcher.why_not_offered(&item, "no-such-entry");
    assert!(
        unknown.contains("work ask") && !unknown.contains("work lay"),
        "{unknown}"
    );
}

/// One order answers for every root and for `ephor work states`: the project's
/// own machine, else the site's, else the shipped one, each saying which rung
/// answered (§FS-005-dispatch.6, §FS-011-command-line.7).
#[test]
fn the_state_machine_resolves_project_then_site_then_shipped() {
    let tmp = tempfile::tempdir().unwrap();
    let site_path = tmp.path().join("site.states.yaml");
    let own_path = tmp.path().join("own.states.yaml");
    fs::write(&site_path, "# site\n").unwrap();
    fs::write(&own_path, "# own\n").unwrap();
    let own = ProjectWorkConfig {
        states: Some(own_path.to_string_lossy().into_owned()),
        ..ProjectWorkConfig::default()
    };
    let bare = ProjectWorkConfig::default();
    let site = WorkConfig {
        states: Some(site_path.to_string_lossy().into_owned()),
        ..WorkConfig::default()
    };

    let machine = StateMachine::resolve(&site, Some(("demo", Some(&own)))).unwrap();
    assert_eq!(
        (machine.tier, machine.text.as_str(), machine.path.as_deref()),
        (MachineTier::Project, "# own\n", Some(own_path.as_path()))
    );
    assert_eq!(machine.project.as_deref(), Some("demo"));
    assert_eq!(machine.source(), "configured");

    let machine = StateMachine::resolve(&site, Some(("other", Some(&bare)))).unwrap();
    assert_eq!(
        (machine.tier, machine.text.as_str()),
        (MachineTier::Site, "# site\n")
    );
    let machine = StateMachine::resolve(&site, None).unwrap();
    assert_eq!((machine.tier, machine.project), (MachineTier::Site, None));

    let machine = StateMachine::resolve(&WorkConfig::default(), Some(("other", None))).unwrap();
    assert_eq!(machine.tier, MachineTier::Shipped);
    assert_eq!(machine.text, plan::SHIPPED_STATES);
    assert_eq!((machine.source(), machine.path), ("shipped", None));

    // The answer names every override, sorted, whoever was asked about.
    let projects = [("zeta", &own), ("other", &bare), ("alpha", &own)];
    let answer = StatesAnswer::resolve(&WorkConfig::default(), projects, None).unwrap();
    assert_eq!(answer.machine.tier, MachineTier::Shipped);
    let named: Vec<&str> = answer
        .overrides
        .iter()
        .map(|over| over.project.as_str())
        .collect();
    assert_eq!(named, ["alpha", "zeta"]);
    let answer = StatesAnswer::resolve(&site, projects, Some("zeta")).unwrap();
    assert_eq!(answer.machine.tier, MachineTier::Project);
    assert_eq!(answer.overrides.len(), 2);
}

/// A root with no machine that will read names the command that installs
/// one: `--project <id>` where all its plans are one project's, the bare
/// form where they are several projects' (§FS-011-command-line.7).
#[test]
fn no_machine_here_names_the_project_when_the_root_has_one() {
    let root = Path::new("/work/demo");
    let one: BTreeSet<&str> = ["demo"].into_iter().collect();
    let said = no_machine_here(root, &one);
    assert!(
        said.contains("'ephor work states --project demo > /work/demo/states.yaml'"),
        "{said}"
    );
    let several: BTreeSet<&str> = ["alpha", "beta"].into_iter().collect();
    let said = no_machine_here(root, &several);
    assert!(
        said.contains("'ephor work states > /work/demo/states.yaml'"),
        "{said}"
    );
    let said = no_machine_here(root, &BTreeSet::new());
    assert!(said.contains("'ephor work states > "), "{said}");
}
