//! Resolving `--source` and `--only` over the selected projects, before any
//! data call (§FS-011-command-line.9.2).

use serde_json::json;

use super::*;

fn config() -> StatusConfig {
    serde_json::from_value(json!({
        "sources": [{ "provider": "gmail" }, { "provider": "gdev", "block": "site" }],
        "projects": {
            "graal": { "providers": [
                { "provider": "gdev", "block": "a" },
                { "provider": "github-prs", "repos": ["acme/app"] }
            ] },
            "mail": { "providers": [{ "provider": "gmail" }] },
            "native": { "providers": [{ "provider": "github-prs", "repos": ["acme/app"] }] },
            "bare": { "providers": [] }
        }
    }))
    .unwrap()
}

fn resolved(over: &[&str], source: &str, only: Option<&'static str>) -> Result<Narrowing> {
    let config = config();
    let names: Vec<String> = over.iter().map(|project| project.to_string()).collect();
    let selected: Vec<(&String, &ProjectFeedConfig)> = names
        .iter()
        .map(|project| (project, &config.projects[project.as_str()]))
        .collect();
    resolve(&config, &selected, source, only)
}

fn bindings(narrowing: &Narrowing) -> Vec<(&str, Binding)> {
    narrowing
        .projects
        .iter()
        .map(|(project, binding)| (project.as_str(), *binding))
        .collect()
}

/// Each selected project uses its own binding of the name where it has one,
/// and the site's otherwise; one that neither reaches is skipped and named,
/// not refused (§FS-011-command-line.9.2, §FS-001-forge-interface.9).
#[test]
fn each_project_asks_its_own_binding_then_the_sites_or_is_skipped() {
    let gdev = resolved(&["graal", "bare"], "gdev", None).unwrap();
    assert_eq!(
        bindings(&gdev),
        [("graal", Binding::Own), ("bare", Binding::Site)]
    );
    assert!(gdev.asks_the_site());
    assert!(matches!(gdev.ask("graal"), Some(Ask::Source("gdev"))));
    assert!(
        gdev.ask("bare").is_none(),
        "the site's binding is asked once, apart"
    );
    assert!(gdev.skipped().is_empty());

    let prs = resolved(&["graal", "mail", "bare"], "github-prs", None).unwrap();
    assert_eq!(
        bindings(&prs),
        [
            ("graal", Binding::Own),
            ("mail", Binding::Unbound),
            ("bare", Binding::Unbound)
        ]
    );
    assert!(!prs.asks_the_site());
    assert_eq!(prs.skipped(), ["mail", "bare"]);

    // A project's own binding of a name the site also binds is the one meant.
    let gmail = resolved(&["mail", "bare"], "gmail", None).unwrap();
    assert_eq!(
        bindings(&gmail),
        [("mail", Binding::Own), ("bare", Binding::Site)]
    );
}

/// The refusals that need no probe, each decided from the configuration
/// alone (§FS-011-command-line.9.2 refusals 3, 4 and 6).
#[test]
fn what_nothing_finer_or_nothing_at_all_answers_is_refused() {
    let refused = |over: &[&str], source: &str, only: Option<&'static str>| {
        resolved(over, source, only)
            .err()
            .unwrap_or_else(|| panic!("--source {source} --only {only:?} over {over:?}"))
            .to_string()
    };
    // 3: a native provider and a task store answer whole.
    assert!(refused(&["graal"], "github-prs", Some("issues")).contains("a native provider"));
    assert!(refused(&["graal"], "rhei", Some("issues")).contains("a task store"));
    // 4: one project in scope reaches the source through the site.
    let site = refused(&["graal", "bare"], "gdev", Some("issues"));
    assert!(site.contains("'bare'") && site.contains("site"), "{site}");
    // 6: nothing in scope binds the name, and a task store says why.
    assert!(refused(&["bare"], "nosuch", None).contains("'nosuch'"));
    assert!(refused(&["bare"], "rhei", None).contains("task store"));
}

/// Refusal 6 (§FS-011-command-line.9.2): `monitor` is ephor's own reading,
/// which nothing binds and `--source` cannot name (§FS-021-monitors.17.4).
#[test]
fn the_monitor_slot_is_not_a_source_to_name() {
    let refused = resolved(&["graal"], "monitor", None)
        .unwrap_err()
        .to_string();
    assert!(refused.contains("ephor's own reading"), "{refused}");
    assert!(crate::feed::providers::built_in("monitor"));
    assert!(!crate::feed::providers::may_carry_pull_requests("monitor"));
    let block = json!({ "provider": "monitor" });
    let refused = crate::feed::providers::build_provider(&block)
        .err()
        .unwrap()
        .0;
    assert!(refused.contains("not a provider block"), "{refused}");
}

fn branched(over: &[&str], all: bool, source: Option<&str>) -> String {
    let config = config();
    let names: Vec<String> = over.iter().map(|project| project.to_string()).collect();
    let selected: Vec<(&String, &ProjectFeedConfig)> = names
        .iter()
        .map(|project| (project, &config.projects[project.as_str()]))
        .collect();
    branch(&config, &selected, all, source, "fix/foo")
        .err()
        .unwrap_or_else(|| panic!("--branch over {over:?} with --source {source:?}"))
        .to_string()
}

/// The `--branch` refusals that need no probe, each decided from the flags
/// and the configuration alone (§FS-011-command-line.9.2.1 refusals 1–4, and
/// 6 where nothing the project binds is a forge reached out of process).
#[test]
fn what_one_branchs_pull_requests_cannot_be_asked_of_is_refused() {
    // 1: anything but one project, named.
    assert!(branched(&["graal", "mail"], false, None).contains("2 projects"));
    assert!(branched(&["graal"], true, None).contains("Name one project"));
    // 2: `--only` and `--monitors-now` beside it.
    let only = branch_flags(Some("fix/foo"), Some("pull-requests"), false)
        .unwrap_err()
        .to_string();
    assert!(only.contains("--only"), "{only}");
    let now = branch_flags(Some("fix/foo"), None, true)
        .unwrap_err()
        .to_string();
    assert!(now.contains("--monitors-now"), "{now}");
    assert!(branch_flags(None, Some("issues"), true).is_ok());
    assert!(branch_flags(Some("fix/foo"), None, false).is_ok());
    // 3: the site's binding.
    let site = branched(&["bare"], false, Some("gdev"));
    assert!(site.contains("'gdev'") && site.contains("site"), "{site}");
    // 4: a native provider, a task store, ephor's own reading.
    assert!(branched(&["graal"], false, Some("github-prs")).contains("native provider"));
    assert!(branched(&["graal"], false, Some("rhei")).contains("task store"));
    assert!(branched(&["graal"], false, Some("monitor")).contains("ephor's own reading"));
    // 6: nothing the project binds is a forge reached out of process.
    let none = branched(&["native"], false, None);
    assert!(none.contains("pull_requests_by_head"), "{none}");
}

/// Which forges are asked: one whose every block that answers pull requests
/// declared filtering by head, and at least one declared it or failed its
/// probe, which is a fetch failure rather than a refusal
/// (§FS-011-command-line.9.2.1 refusal 5).
#[test]
fn a_forge_is_asked_one_heads_pull_requests_only_where_every_block_filters_by_head() {
    let caps = |pull_requests: bool, by_head: bool| {
        Ok(Capabilities {
            pull_requests,
            pull_requests_by_head: by_head,
            ..Capabilities::default()
        })
    };
    let failed: std::result::Result<Capabilities, String> = Err("no answer".to_string());
    let (both, one, plain, issues) = (
        caps(true, true),
        caps(true, false),
        caps(true, false),
        caps(false, false),
    );
    assert!(by_head(&[&both, &both]));
    assert!(
        by_head(&[&both, &issues]),
        "a block with no pull requests is no obstacle"
    );
    assert!(
        !by_head(&[&both, &one]),
        "one block would pass for the source"
    );
    assert!(!by_head(&[&plain]));
    assert!(!by_head(&[&issues]), "none declares it");
    assert!(by_head(&[&failed]), "a failed probe is a fetch failure");
    assert!(!by_head(&[&failed, &plain]));
    assert!(!by_head(&[]));
}
