//! E2E-096-a-refresh-asks-one-branchs-pull-requests: a status line keeps one
//! branch's pull request current for the cost of that branch
//! (§FS-011-command-line.9.2.1).
//!
//! The scenario is issue #276's. A project watches `gdev`, a forge extension
//! that reports pull requests on several heads through two configuration
//! blocks and has declared it can be asked by head
//! (§FS-001-forge-interface.1), and `acme`, a second forge that has not. A
//! reader wants a terminal header showing the pull request of the branch they
//! are on, its gate and its waiting threads, every few minutes. Before this
//! change the narrowest question ephor could ask was `--source gdev --only
//! pull-requests`: every pull request with its threads and gate, which is ten
//! minutes on the reporter's project.
//!
//! What this case pins:
//!
//! - `refresh <project> --branch fix/foo` asks each declaring gdev block one
//!   `pull-requests` call carrying `head`, and nothing else; acme is never
//!   handed `head` and is named rather than asked;
//! - the answer is a history of its own (§FS-001-forge-interface.6.1.1): the
//!   fix/foo row shows what it said, every other row is as it was, the project
//!   still reads as old as it is (§FS-011-command-line.12), and an unheld
//!   sweep still refetches the project before it reads
//!   (§FS-004-quick-actions.6.1);
//! - a complete branch answer retires a pull request that left its head, and
//!   the next whole refresh decides every row again;
//! - a failed branch refresh keeps its last good answer, marks only its rows
//!   stale, and says so on the source's error line;
//! - an answer holding a pull request off its head, or one with no head, fails
//!   and stores nothing (§FS-001-forge-interface.2);
//! - "newer" is when each run began asking: a whole refresh that began before
//!   a branch refresh does not override it, though it finished later;
//! - every refusal is decided before any data call, and `refresh --json`
//!   carries `head` (§FS-011-command-line.7).
//!
//! Every forge call lands in one log (`tests/e2e/fixtures/capability-forge.py`),
//! so "what was asked" is read off the log rather than inferred from the feed.
//!
//! Red until #276 is implemented: `ephor refresh` does not know `--branch`, and
//! no request carries `head`. `implement` removes each `#[ignore]`.

#[path = "../support.rs"]
mod support;

use std::process::Output;
use std::thread::sleep;
use std::time::Duration;

use serde_json::{json, Value};

use support::*;

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/e2e/fixtures/capability-forge.py"
);
const ORG: &str = "foundation";
const STAMP: &str = "2026-07-30T12:00:00Z";
const FOO: &str = "fix/foo";
const ASKED: &str = "fix/foo's pull requests, their threads and gate";

fn install_forges(world: &World) {
    for source in ["gdev", "acme"] {
        world.stub(
            &format!("ephor-forge-{source}"),
            &format!(
                "#!/usr/bin/env bash\nexec python3 '{FIXTURE}' {source} '{}' '{}' \"$@\"\n",
                log_path(world).display(),
                control_path(world).display(),
            ),
        );
    }
}

fn bound_blocks() -> Value {
    json!([
        { "provider": "gdev", "block": "a", "repos": ["G"] },
        { "provider": "gdev", "block": "b", "repos": ["G"] },
        { "provider": "acme", "repos": ["app"] }
    ])
}

/// What gdev declares when it can be asked by head.
fn gdev_by_head() -> Value {
    json!({"pull_requests": true, "pull_requests_by_head": true, "conversation": true,
           "gate": true, "branch_gate": true, "issues": true, "notices": true})
}

/// The project, in an organization so the rebase sweep can be pointed at it,
/// watching gdev and acme under `ttl` seconds, with gdev reporting `pulls`.
fn watching(ttl: u64, pulls: Value) -> World {
    let world = World::new();
    world.organize(ORG, "Foundation");
    install_forges(&world);
    world.configure(json!({
        "defaults": { "ttl_seconds": ttl },
        "projects": { PROJECT: { "providers": bound_blocks() } }
    }));
    control(&world, json!({ "pulls": { "gdev": pulls } }));
    world
}

/// A gdev pull request `G/<number>` on `head`, with a thread waiting and a gate.
fn pull(number: &str, head: Option<&str>, title: &str) -> Value {
    let mut pull = json!({
        "id": format!("G/{number}"), "repo": "G", "number": number,
        "title": title, "url": format!("https://gdev.example/pr/{number}"),
        "updated_at": STAMP, "role": "author", "state": "open", "cited": false,
        "threads": [{"messages": [
            {"author": "Bo", "text": "does it reset?", "when": STAMP, "mine": false}]}],
        "gate": {"repos": [{"repo": "G", "passed": 4, "failed": 1, "running": 0}]},
    });
    if let Some(head) = head {
        pull["branch"] = json!(head);
    }
    pull
}

fn log_path(world: &World) -> std::path::PathBuf {
    world.path().join("forge.log")
}

fn control_path(world: &World) -> std::path::PathBuf {
    world.path().join("control.json")
}

/// Replace the control file, keeping gdev's declaration of `head` unless the
/// new one names gdev's capabilities itself.
fn control(world: &World, mut value: Value) {
    if value.get("capabilities").is_none() {
        value["capabilities"] = json!({ "gdev": gdev_by_head() });
    }
    write_json(&control_path(world), &value);
}

fn calls(world: &World) -> Vec<String> {
    std::fs::read_to_string(log_path(world))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

fn clear(world: &World) {
    std::fs::write(log_path(world), "").expect("the call log clears");
}

fn run(world: &World, args: &[&str]) -> Output {
    world.ephor_raw().args(args).output().expect("ephor runs")
}

fn said(output: &Output) -> String {
    format!(
        "exit {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

fn refresh(world: &World, extra: &[&str]) -> Output {
    let mut args = vec!["refresh", PROJECT];
    args.extend_from_slice(extra);
    run(world, &args)
}

fn refreshed(world: &World) {
    let output = refresh(world, &["--quiet"]);
    assert!(output.status.success(), "{}", said(&output));
}

/// The feed's rows for the project, by id, with their titles.
fn titles(world: &World) -> Vec<(String, String)> {
    let output = run(world, &["feed", "--workspace", PROJECT, "--json"]);
    assert!(output.status.success(), "{}", said(&output));
    let mut rows: Vec<(String, String)> = json_of(&output)
        .as_array()
        .unwrap_or_else(|| panic!("feed --json is a list: {}", said(&output)))
        .iter()
        .map(|row| {
            (
                row["id"].as_str().unwrap_or("").to_string(),
                row["title"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

fn row(id: &str, title: &str) -> (String, String) {
    (id.to_string(), title.to_string())
}

/// The lines `status --cached` prints, which carry a row's `(stale)` mark.
fn status_line(world: &World, title: &str) -> String {
    let output = run(world, &["status", PROJECT, "--cached"]);
    assert!(output.status.success(), "{}", said(&output));
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find(|line| line.contains(title))
        .unwrap_or_else(|| panic!("no row titled {title:?}: {}", said(&output)))
        .to_string()
}

/// gdev's branch histories in the cache, by head.
fn heads(world: &World) -> Vec<Value> {
    world.feed()["providers"]["gdev"]["heads"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// The `answers` a refresh run under `--json` says it asked.
fn answers(output: &Output) -> Vec<Value> {
    let reading = json_of(output);
    reading["projects"][0]["answers"]
        .as_array()
        .cloned()
        .unwrap_or_else(|| panic!("a branch refresh lists its answers: {reading:#}"))
}

/// The reproducer. One branch's pull requests are asked of the forge that
/// declared it can be asked by head, one call per block carrying `head`, and
/// nothing else; acme is named, not asked. The fix/foo row shows the newer
/// answer, every other row is as it was, the project still reads past its TTL,
/// and an unheld sweep still refetches the project whole
/// (§FS-011-command-line.9.2.1, §FS-001-forge-interface.6.1.1).
#[test]
#[ignore = "red until #276: `refresh --branch` asks one head's pull requests and nothing else; implement removes this"]
fn a_branch_refresh_asks_that_heads_pull_requests_and_nothing_else() {
    let world = watching(
        3,
        json!([
            pull("5", Some(FOO), "Retry window"),
            pull("6", Some("fix/bar"), "Cache key")
        ]),
    );
    refreshed(&world);
    sleep(Duration::from_secs(4));
    control(
        &world,
        json!({ "pulls": { "gdev": [
            pull("5", Some(FOO), "Retry window, gate green"),
            pull("6", Some("fix/bar"), "Cache key, edited"),
        ] } }),
    );

    clear(&world);
    let output = refresh(&world, &["--branch", FOO, "--json"]);
    assert_eq!(output.status.code(), Some(0), "{}", said(&output));

    let made = calls(&world);
    for line in &made {
        assert!(
            line == "gdev - capabilities"
                || line == "acme - capabilities"
                || line == &format!("gdev a pull-requests head={FOO}")
                || line == &format!("gdev b pull-requests head={FOO}"),
            "a branch refresh asked more than gdev's pull requests on {FOO}: {made:#?}"
        );
    }
    for block in ["a", "b"] {
        let asked = format!("gdev {block} pull-requests head={FOO}");
        assert_eq!(
            made.iter().filter(|line| **line == asked).count(),
            1,
            "{made:#?}"
        );
    }
    assert!(
        said(&output).contains("acme"),
        "the forge that did not declare it is named: {}",
        said(&output)
    );

    let asked = answers(&output);
    assert!(!asked.is_empty(), "{}", said(&output));
    for answer in &asked {
        assert_eq!(answer["source"], "gdev", "{answer:#}");
        assert_eq!(answer["capability"], "pull-requests", "{answer:#}");
        assert_eq!(answer["head"], FOO, "{answer:#}");
        assert_eq!(answer["ok"], true, "{answer:#}");
    }

    assert_eq!(
        titles(&world),
        [
            row("acme:app/9", "Acme change"),
            row("gdev:G/5", "Retry window, gate green"),
            row("gdev:G/6", "Cache key"),
        ],
        "only fix/foo's row moved"
    );

    let age = run(&world, &["feed", "--workspace", PROJECT]);
    assert!(
        stderr(&age).contains(&format!("{PROJECT} fetched")) && stderr(&age).contains("past its"),
        "a branch refresh made the project read fresh: {}",
        said(&age)
    );

    // What it says it asked, in words.
    let plain = refresh(&world, &["--branch", FOO]);
    assert_eq!(plain.status.code(), Some(0), "{}", said(&plain));
    assert!(said(&plain).contains(ASKED), "{}", said(&plain));
    assert!(!said(&plain).contains("stream"), "{}", said(&plain));

    clear(&world);
    let swept = run(&world, &["rebase", "--org", ORG, "--act"]);
    let made = calls(&world);
    assert!(
        made.iter().any(|line| line == "gdev a pull-requests"),
        "the sweep took a branch refresh for a current reading: {made:#?}\n{}",
        said(&swept)
    );
}

/// A complete branch answer decides its head's pull requests both ways: one
/// that closed is gone, one that moved onto the head is shown from it, and
/// nothing on another head moves. The next whole refresh decides every row
/// and drops the branch history (§FS-001-forge-interface.6.1.1).
#[test]
#[ignore = "red until #276: a branch answer retires what left its head until a whole refresh; implement removes this"]
fn a_branch_answer_retires_what_left_its_head_until_a_whole_refresh() {
    let world = watching(
        600,
        json!([
            pull("5", Some(FOO), "Retry window"),
            pull("6", Some("fix/bar"), "Cache key"),
            pull("7", Some("fix/bar"), "Moved later"),
        ]),
    );
    refreshed(&world);
    control(
        &world,
        json!({ "pulls": { "gdev": [
            pull("6", Some("fix/bar"), "Cache key, edited"),
            pull("7", Some(FOO), "Moved onto fix/foo"),
        ] } }),
    );

    let output = refresh(&world, &["--branch", FOO]);
    assert_eq!(output.status.code(), Some(0), "{}", said(&output));
    assert_eq!(
        titles(&world),
        [
            row("acme:app/9", "Acme change"),
            row("gdev:G/6", "Cache key"),
            row("gdev:G/7", "Moved onto fix/foo"),
        ]
    );
    let kept = heads(&world);
    assert_eq!(kept.len(), 1, "{:#}", world.feed());
    assert_eq!(kept[0]["head"], FOO, "{:#}", world.feed());

    refreshed(&world);
    assert!(heads(&world).is_empty(), "{:#}", world.feed());
    assert_eq!(
        titles(&world),
        [
            row("acme:app/9", "Acme change"),
            row("gdev:G/6", "Cache key, edited"),
            row("gdev:G/7", "Moved onto fix/foo"),
        ]
    );
}

/// A failed branch refresh exits 3, keeps its last good answer and marks only
/// its rows stale; the source's error line names the head
/// (§FS-001-forge-interface.6.1.1).
#[test]
#[ignore = "red until #276: a failed branch refresh keeps its last good and marks only its rows; implement removes this"]
fn a_failed_branch_refresh_keeps_its_last_good_and_marks_only_its_rows() {
    let world = watching(
        600,
        json!([
            pull("5", Some(FOO), "Retry window"),
            pull("6", Some("fix/bar"), "Cache key")
        ]),
    );
    refreshed(&world);
    control(
        &world,
        json!({ "pulls": { "gdev": [pull("5", Some(FOO), "Retry window, branch")] } }),
    );
    let answered = refresh(&world, &["--branch", FOO]);
    assert_eq!(answered.status.code(), Some(0), "{}", said(&answered));

    control(&world, json!({ "fail": ["gdev"] }));
    let failed = refresh(&world, &["--branch", FOO, "--json"]);
    assert_eq!(failed.status.code(), Some(3), "{}", said(&failed));
    assert!(
        answers(&failed)
            .iter()
            .all(|answer| answer["head"] == FOO && answer["ok"] == false),
        "{}",
        said(&failed)
    );

    assert!(status_line(&world, "Retry window, branch").contains("(stale)"));
    assert!(!status_line(&world, "Cache key").contains("(stale)"));
    let feed = run(&world, &["feed", "--workspace", PROJECT]);
    assert!(
        stderr(&feed).contains("fix/foo's pull requests") && stderr(&feed).contains("HTTP 503"),
        "the failed branch history's error is shown: {}",
        said(&feed)
    );
}

/// An answer asked by head that holds a pull request on another head, or one
/// with no head, is a failure, and nothing from it is stored
/// (§FS-001-forge-interface.2, §FS-001-forge-interface.6.1.1).
#[test]
#[ignore = "red until #276: an answer off its head fails and stores nothing; implement removes this"]
fn an_answer_off_its_head_fails_and_stores_nothing() {
    let pulls = json!([
        pull("5", Some(FOO), "Retry window"),
        pull("6", Some("fix/bar"), "Cache key")
    ]);
    let world = watching(600, pulls.clone());
    refreshed(&world);
    let before = titles(&world);

    for answered in [
        json!([
            pull("5", Some(FOO), "Retry window, off"),
            pull("6", Some("fix/bar"), "Cache key, off")
        ]),
        json!([
            pull("5", Some(FOO), "Retry window, off"),
            pull("9", None, "No head")
        ]),
    ] {
        control(
            &world,
            json!({ "pulls": { "gdev": answered }, "ignore_head": ["gdev"] }),
        );
        let output = refresh(&world, &["--branch", FOO]);
        assert_eq!(output.status.code(), Some(3), "{}", said(&output));
        assert!(
            !stderr(&output).contains("unexpected argument"),
            "{}",
            said(&output)
        );
        assert_eq!(
            titles(&world),
            before,
            "a malformed branch answer was stored"
        );
        assert!(
            heads(&world)
                .iter()
                .all(|head| head["matters"].as_array().is_none_or(Vec::is_empty)),
            "{:#}",
            world.feed()
        );
    }
}

/// "Newer" is when each run began asking: a whole refresh that began before a
/// branch refresh and finished after it does not override the branch's rows,
/// nor drop its history (the author's addition 1 on #276,
/// §FS-001-forge-interface.6.1.1).
#[test]
#[ignore = "red until #276: a whole refresh that began before a branch refresh does not override it; implement removes this"]
fn a_whole_refresh_that_began_first_does_not_override_a_branch_refresh() {
    let world = watching(600, json!([pull("5", Some(FOO), "Retry window, whole")]));
    refreshed(&world);
    control(
        &world,
        json!({ "pulls": { "gdev": [pull("5", Some(FOO), "Retry window, whole")] },
                "slow": { "gdev": 6 } }),
    );
    let mut whole = world
        .ephor_raw()
        .args(["refresh", PROJECT, "--quiet"])
        .spawn()
        .expect("the whole refresh starts");
    // The whole run has read gdev's pull requests and is waiting to print them.
    sleep(Duration::from_secs(2));
    control(
        &world,
        json!({ "pulls": { "gdev": [pull("5", Some(FOO), "Retry window, branch")] },
                "slow": { "gdev": 6 } }),
    );
    let branch = refresh(&world, &["--branch", FOO]);
    assert_eq!(branch.status.code(), Some(0), "{}", said(&branch));
    let finished = whole.wait().expect("the whole refresh ends");
    assert!(finished.success(), "the whole refresh: {finished:?}");

    assert_eq!(
        titles(&world)
            .into_iter()
            .filter(|(id, _)| id == "gdev:G/5")
            .collect::<Vec<_>>(),
        [row("gdev:G/5", "Retry window, branch")],
        "a whole run that began first overrode the branch answer"
    );
    assert_eq!(heads(&world).len(), 1, "{:#}", world.feed());
}

/// Every refusal of `--branch` exits 2 for its own reason, under `--json` as
/// an outcome with `ok` false, before any data call
/// (§FS-011-command-line.9.2.1).
#[test]
#[ignore = "red until #276: each `--branch` refusal is decided before any data call; implement removes this"]
fn every_branch_refusal_is_decided_before_any_data_call() {
    let world = watching(600, json!([pull("5", Some(FOO), "Retry window")]));
    let mut providers = bound_blocks();
    providers
        .as_array_mut()
        .expect("a list")
        .push(json!({ "provider": "github-prs", "repos": ["acme/app"] }));
    world.configure(json!({ "projects": { PROJECT: { "providers": providers } } }));

    let refuses = |world: &World, args: &[&str], names: &str| {
        clear(world);
        let mut args = args.to_vec();
        args.push("--json");
        let output = run(world, &args);
        let text = said(&output);
        assert_eq!(output.status.code(), Some(2), "{args:?} is refused: {text}");
        assert!(
            !stderr(&output).contains("unexpected argument"),
            "{args:?} is refused for its reason, not as an unknown flag: {text}"
        );
        assert_eq!(json_of(&output)["ok"], false, "{args:?}: {text}");
        assert!(
            text.contains(names),
            "{args:?}'s refusal names {names:?}: {text}"
        );
        let made = calls(world);
        assert!(
            made.iter().all(|line| line.ends_with(" capabilities")),
            "{args:?} made a data call before refusing: {made:#?}"
        );
    };

    let branch = ["--branch", FOO];
    refuses(
        &world,
        &[
            &["refresh", PROJECT][..],
            &branch,
            &["--only", "pull-requests"],
        ]
        .concat(),
        "--only",
    );
    refuses(
        &world,
        &[&["refresh", PROJECT][..], &branch, &["--monitors-now"]].concat(),
        "--monitors-now",
    );
    refuses(
        &world,
        &[
            &["refresh", PROJECT][..],
            &branch,
            &["--source", "github-prs"],
        ]
        .concat(),
        "github-prs",
    );
    refuses(
        &world,
        &[&["refresh", PROJECT][..], &branch, &["--source", "acme"]].concat(),
        "pull_requests_by_head",
    );

    // No forge the project binds itself declares it.
    control(
        &world,
        json!({ "capabilities": { "gdev": {"pull_requests": true} } }),
    );
    refuses(
        &world,
        &[&["refresh", PROJECT][..], &branch].concat(),
        "pull_requests_by_head",
    );

    // Two projects selected.
    let mut registry = world.registry_doc();
    let mut other = registry["projects"][0].clone();
    other["id"] = json!("other");
    registry["projects"].as_array_mut().unwrap().push(other);
    write_json(&world.registry_path(), &registry);
    refuses(&world, &[&["refresh"][..], &branch].concat(), "one project");

    // A source bound by the site.
    let site = World::new();
    install_forges(&site);
    control(&site, json!({}));
    site.configure(json!({
        "sources": [{ "provider": "gdev", "block": "a", "repos": ["G"] }],
        "projects": { PROJECT: { "providers": [] } }
    }));
    refuses(
        &site,
        &[&["refresh", PROJECT][..], &branch, &["--source", "gdev"]].concat(),
        "gdev",
    );
}
