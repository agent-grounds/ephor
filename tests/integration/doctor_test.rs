//! `ephor doctor` and `ephor capabilities` (§FS-010-doctor): the ladder made
//! answerable, and the site's health said in an exit code.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use predicates::prelude::*;
use serde_json::{json, Value};

use common::*;

/// A forge as an executable on PATH, answering the capability set
/// (§FS-001-forge-interface.2).
const FORGE: &str = r#"#!/bin/sh
case "$1" in
  capabilities) printf '{"pull_requests":true}' ;;
  pull-requests)
    printf '[{"id":"acme/widget/1","repo":"acme/widget","number":"1","title":"A change",'
    printf '"url":null,"branch":null,"updated_at":"2026-01-01T00:00:00Z","role":"author",'
    printf '"state":"open","reasons":["authored"],"cited":false,"threads":[]}]' ;;
  *) printf '[]' ;;
esac
"#;

const UNREACHABLE: &str = "#!/bin/sh\necho 'could not resolve host: forge.invalid' >&2\nexit 1\n";

fn ephor(tmp: &Path) -> assert_cmd::Command {
    let mut cmd = ephor_cmd();
    cmd.env(
        "PATH",
        format!(
            "{}:{}",
            tmp.join("bin").to_string_lossy(),
            std::env::var("PATH").unwrap_or_default()
        ),
    );
    cmd.env("XDG_STATE_HOME", tmp.join("state"));
    cmd.env("XDG_DATA_HOME", tmp.join("data"));
    cmd.env("EPHOR_REGISTRY", tmp.join("workspaces.json"));
    cmd.env("EPHOR_STATUS_CONFIG", tmp.join("status.json"));
    cmd
}

/// A site with two projects: one whose root is on disk, one whose registry row
/// points at a directory that is not there.
fn fixture(tmp: &Path, providers: Value) {
    fixture_with_work(tmp, providers, json!({}));
}

/// The same site, with the work configuration said explicitly — the roster
/// tests bind their own runner so the machine's does not answer for them.
fn fixture_with_work(tmp: &Path, providers: Value, work: Value) {
    let bin = tmp.join("bin");
    fs::create_dir_all(&bin).unwrap();
    make_executable(&bin.join("ephor-forge-demo"), FORGE);
    make_executable(&bin.join("ephor-forge-dead"), UNREACHABLE);
    fs::create_dir_all(tmp.join("project")).unwrap();

    let template = write_template(tmp);
    write_registry(
        &tmp.join("workspaces.json"),
        &json!({
            "project_types": base_project_types(&template),
            "hook_sets": [],
            "projects": [
                {
                    "id": "widget",
                    "type": "monorepo",
                    "display_name": "Widget",
                    "root": tmp.join("project").to_string_lossy(),
                    "main_branch": "main"
                },
                {
                    "id": "ghost",
                    "type": "monorepo",
                    "display_name": "Ghost",
                    "root": tmp.join("nowhere").to_string_lossy(),
                    "main_branch": "main"
                }
            ]
        }),
    );
    fs::write(
        tmp.join("status.json"),
        serde_json::to_string_pretty(&json!({
            "defaults": { "ttl_seconds": 0, "provider_timeout_seconds": 10 },
            "work": work,
            "projects": {
                "widget": { "providers": providers },
                "ghost": { "providers": [{ "provider": "demo" }] }
            }
        }))
        .unwrap(),
    )
    .unwrap();
}

/// The ladder is answerable on its own, without a sweep and without asking a
/// forge anything (§FS-010-doctor.2).
#[test]
fn capabilities_prints_one_projects_rungs_and_why_the_missing_ones_are_missing() {
    let tmp = tempdir();
    fixture(tmp.path(), json!([{ "provider": "demo" }]));

    ephor(tmp.path())
        .args(["capabilities", "widget"])
        .assert()
        .success()
        // Held, and missing with the sentence the menu refuses with.
        .stdout(predicate::str::contains("observable"))
        .stdout(predicate::str::contains("branch_root_template"));

    // The alias is the short one a reader types.
    ephor(tmp.path())
        .args(["caps", "widget"])
        .assert()
        .success();

    // An unknown project is refused by name rather than answering emptily.
    ephor(tmp.path())
        .args(["capabilities", "nonesuch"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("nonesuch"));
}

/// `--registry` names the registry the answer is about, on every subcommand
/// that offers it (§FS-001-forge-interface.5).
///
/// It is a global flag, but the subcommands that resolve the registry for
/// themselves used to read the configured one regardless — so the answer came
/// back about a file the reader had not named, wearing the label of the one
/// they had. Every test in this tree drives ephor through `EPHOR_REGISTRY`,
/// which is exactly why nobody caught it; this one uses the flag, and points
/// the environment somewhere else so that agreeing by accident is not
/// available.
#[test]
fn the_registry_flag_names_the_registry_the_answer_is_about() {
    let tmp = tempdir();
    fixture(tmp.path(), json!([{ "provider": "demo" }]));

    // A second registry, differing in one visible rung: `widget` here has the
    // branch workspaces it does not have in the first.
    let template = write_template(tmp.path());
    let other = tmp.path().join("other.json");
    write_registry(
        &other,
        &json!({
            "project_types": base_project_types(&template),
            "hook_sets": [],
            "projects": [
                {
                    "id": "widget",
                    "type": "monorepo",
                    "display_name": "Widget",
                    "root": tmp.path().join("project").to_string_lossy(),
                    "branch_root_template": "{project_root}/{branch}",
                    "main_branch": "main"
                }
            ]
        }),
    );

    // The environment still names the first registry, where the rung is
    // missing; the flag names the second, where it is held. The reason
    // sentence is what tells them apart — it is printed only when the rung is
    // missing, so its absence is the answer coming from the file that was
    // named.
    let named = other.to_string_lossy().into_owned();
    ephor(tmp.path())
        .args(["capabilities", "widget", "--registry", &named])
        .assert()
        .success()
        .stdout(predicate::str::contains("branch-addressable"))
        .stdout(predicate::str::contains("branch_root_template").not());

    // Before the subcommand is the same statement, and clap accepts both.
    ephor(tmp.path())
        .args(["--registry", &named, "capabilities", "widget"])
        .assert()
        .success()
        .stdout(predicate::str::contains("branch_root_template").not());

    // And with no flag, the configured registry is still what answers.
    ephor(tmp.path())
        .args(["capabilities", "widget"])
        .assert()
        .success()
        .stdout(predicate::str::contains("branch_root_template"));
}

/// The rung reasons `capabilities` prints are the capability table's own —
/// doctor composes and never judges (§FS-010-doctor.1). If these two ever
/// disagree, a reader holding both has neither.
#[test]
fn the_ladder_and_the_diagnosis_give_the_same_sentence() {
    let tmp = tempdir();
    fixture(tmp.path(), json!([{ "provider": "demo" }]));
    // Against the same world: `doctor` refreshes and `capabilities` reads the
    // cache, so a project nobody has refreshed is a different world rather
    // than a different opinion.
    ephor(tmp.path())
        .args(["refresh", "widget"])
        .assert()
        .success();

    let ladder = ephor(tmp.path())
        .args(["capabilities", "widget", "--json"])
        .output()
        .unwrap();
    let ladder: Value = serde_json::from_slice(&ladder.stdout).unwrap();

    let diagnosed = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget", "--json"])
        .output()
        .unwrap();
    let diagnosed: Value = serde_json::from_slice(&diagnosed.stdout).unwrap();

    assert_eq!(
        ladder["projects"][0]["missing"],
        diagnosed["projects"][0]["missing"]
    );
    assert_eq!(
        ladder["projects"][0]["held"],
        diagnosed["projects"][0]["held"]
    );
    // And the roster both print is the same one (§FS-005-dispatch.14).
    assert_eq!(ladder["roster"], diagnosed["roster"]);
}

/// A refresh nobody has run is not every source having failed. The two ask
/// different things of the reader — one is a command to run, the other is a
/// configuration or a network to look at — so the ladder says which
/// (§FS-006-project-interface.10).
#[test]
fn a_project_nobody_has_refreshed_says_so_rather_than_claiming_silence() {
    let tmp = tempdir();
    fixture(tmp.path(), json!([{ "provider": "demo" }]));

    let out = ephor(tmp.path())
        .args(["capabilities", "widget", "--json"])
        .output()
        .unwrap();
    let rows: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(rows["projects"][0]["sources"]["answering"], Value::Null);
    let why = rows["projects"][0]["missing"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["rung"] == "observable")
        .expect("observable is missing before anything has been asked");
    assert!(
        why["why"]
            .as_str()
            .unwrap()
            .contains("no refresh has produced a cache"),
        "{why}"
    );

    // Once one has, the rung holds and the sentence is gone.
    ephor(tmp.path())
        .args(["refresh", "widget"])
        .assert()
        .success();
    let out = ephor(tmp.path())
        .args(["capabilities", "widget", "--json"])
        .output()
        .unwrap();
    let rows: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(rows["projects"][0]["sources"]["answering"], 1);
    assert!(rows["projects"][0]["held"]
        .as_array()
        .unwrap()
        .contains(&json!("observable")));
}

/// Asking every source of every project takes as long as the slowest forge,
/// and a diagnostic that prints nothing until it finishes is one a reader
/// kills half way through and reports as hung (§FS-010-doctor.3). It narrates
/// on the error stream, so what a program reads stays the report.
#[test]
fn it_says_what_it_is_doing_while_it_does_it_without_saying_it_to_a_parser() {
    let tmp = tempdir();
    fixture(tmp.path(), json!([{ "provider": "demo" }]));

    let out = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget"])
        .output()
        .unwrap();
    let narration = String::from_utf8_lossy(&out.stderr);
    // The project is announced before it is asked, and answered when it comes
    // back — so a slow forge is a line already on screen rather than silence.
    assert!(narration.contains("widget"), "{narration}");
    assert!(narration.contains("item(s)"), "{narration}");

    // And under --json none of it reaches stdout, which is the contract a
    // timer parses.
    let out = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget", "--json"])
        .output()
        .unwrap();
    serde_json::from_slice::<Value>(&out.stdout).expect("stdout is the report and nothing else");
    assert!(
        out.stderr.is_empty(),
        "narration under --json: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// §FS-005-dispatch.24: an autorun ceiling written over an organization no
/// registry row places a project inside reaches nothing, so `doctor` names the
/// block it sits in in the same words an unknown project id is named in — for
/// reaching nobody rather than for bounding nobody, since the key beside it may
/// be a root or a recipe. It is not an error — the site is as healthy as it was
/// — but the bound its author believes they set is not there, and a ceiling may
/// never quietly be nothing. An id the
/// registry declares that no project has joined is the same emptiness by
/// another route and is named the same way; the report itself is unchanged,
/// because this is narration and not a project's health.
#[test]
fn a_ceiling_over_an_organization_holding_no_project_is_named() {
    let tmp = tempdir();
    fixture(tmp.path(), json!([{ "provider": "demo" }]));
    let registry_path = tmp.path().join("workspaces.json");
    let mut registry: Value =
        serde_json::from_str(&fs::read_to_string(&registry_path).unwrap()).unwrap();
    registry["organizations"] = json!([{ "id": "emptyguild", "name": "The Empty Guild" }]);
    fs::write(
        &registry_path,
        serde_json::to_string_pretty(&registry).unwrap(),
    )
    .unwrap();
    let path = tmp.path().join("status.json");
    let mut config: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    config["organizations"] = json!({
        "emptyguild": { "work": { "max_concurrent": 1 } },
        "nosuchorg": { "work": { "max_concurrent": 1 } }
    });
    fs::write(&path, serde_json::to_string_pretty(&config).unwrap()).unwrap();

    let out = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget"])
        .output()
        .unwrap();
    let narration = String::from_utf8_lossy(&out.stderr);
    for organization in ["emptyguild", "nosuchorg"] {
        assert!(
            narration.contains(&format!(
                "Feed config references organization '{organization}' \
                 (no registry row places a project in it)."
            )),
            "{narration}"
        );
    }
    assert!(out.status.success(), "{narration}");

    // Narration only: the ceiling is nobody's health, so `--json` carries the
    // report and nothing else and the exit stays 0.
    let json_out = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget", "--json"])
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&json_out.stdout).unwrap();
    assert!(!report.to_string().contains("emptyguild"), "{report}");
    assert!(json_out.status.success(), "{report}");
}

/// §FS-005-dispatch.24: membership is the project row's `organization` field
/// and nothing else, so a registry that declares no `organizations` array —
/// which the validator permits, and which this fixture writes — still puts its
/// project inside the organization its row names. `doctor` reads that same
/// membership, so it never calls such a ceiling empty: the line and the
/// ceiling cannot disagree about who a key binds.
#[test]
fn a_ceiling_an_organizations_own_row_joins_is_not_called_empty() {
    let tmp = tempdir();
    fixture(tmp.path(), json!([{ "provider": "demo" }]));
    let registry_path = tmp.path().join("workspaces.json");
    let mut registry: Value =
        serde_json::from_str(&fs::read_to_string(&registry_path).unwrap()).unwrap();
    registry["projects"][0]["organization"] = json!("acme");
    fs::write(
        &registry_path,
        serde_json::to_string_pretty(&registry).unwrap(),
    )
    .unwrap();
    let path = tmp.path().join("status.json");
    let mut config: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    config["organizations"] = json!({ "acme": { "work": { "max_concurrent": 1 } } });
    fs::write(&path, serde_json::to_string_pretty(&config).unwrap()).unwrap();

    let out = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget"])
        .output()
        .unwrap();
    let narration = String::from_utf8_lossy(&out.stderr);
    assert!(!narration.contains("reaches nobody"), "{narration}");
    assert!(out.status.success(), "{narration}");
}

/// §FS-005-dispatch.24, §FS-005-dispatch.1: an organization block carries the
/// recipes its projects share as well as their ceiling and their work root, so
/// what `doctor` says about a block no registry row reaches is about the block
/// rather than about a ceiling. A block that writes only recipes is named for
/// reaching nobody — naming it a ceiling would report a bound its author never
/// wrote.
#[test]
fn issue_119_a_block_that_writes_only_recipes_is_named_for_reaching_nobody() {
    let tmp = tempdir();
    fixture(tmp.path(), json!([{ "provider": "demo" }]));
    let path = tmp.path().join("status.json");
    let mut config: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    config["organizations"] = json!({
        "nosuchorg": { "work": { "recipes": [{
            "id": "sweep-pins",
            "description": "sweep the pins",
            "brief": "Sweep the pins on {title}.",
            "when": { "kinds": ["pr"] }
        }] } }
    });
    fs::write(&path, serde_json::to_string_pretty(&config).unwrap()).unwrap();

    let out = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget"])
        .output()
        .unwrap();
    let narration = String::from_utf8_lossy(&out.stderr);
    assert!(
        narration.contains("nosuchorg (an organization work block)"),
        "{narration}"
    );
    assert!(
        narration.contains(
            "reaches nobody — Feed config references organization 'nosuchorg' \
             (no registry row places a project in it)."
        ),
        "{narration}"
    );
    assert!(out.status.success(), "{narration}");
}

/// A private source no source binds makes nothing private, so the site is told
/// which name matches nothing — and only that one: `demo` is bound by a project
/// and is not named (§FS-018-private-sources.1). It is said, not failed: the
/// feed is whole either way.
#[test]
fn issue_191_a_private_source_nothing_binds_is_named() {
    let tmp = tempdir();
    fixture_with_work(
        tmp.path(),
        json!([{ "provider": "demo" }]),
        json!({ "private": {
            "sources": ["demo", "mailgw"],
            "root": tmp.path().join("private/{project}").to_string_lossy()
        } }),
    );

    let out = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget"])
        .output()
        .unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let named: Vec<&str> = said
        .lines()
        .filter(|line| line.contains("work.private"))
        .collect();
    assert!(
        named.iter().any(|line| line.contains("mailgw")),
        "the unbound private source is named: {said}"
    );
    assert!(
        !named.iter().any(|line| line.contains("demo")),
        "a bound private source is not: {said}"
    );
    assert!(out.status.success(), "{said}");
}

/// The self pass narrates by being incremental rather than by describing
/// itself twice: each check is its own line as it finishes, so the progress
/// and the report are one thing (§FS-010-doctor.3).
#[test]
fn the_self_pass_reports_each_check_as_it_finishes() {
    let out = ephor_cmd()
        .args(["doctor", "--self-only"])
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&out.stdout);
    assert!(report.contains("ephor itself"), "{report}");
    // Ten checks, each on its own line, and none of them said twice.
    let ticked = report.matches("  ✓ ").count();
    assert!(ticked >= 10, "only {ticked} checks reported: {report}");
    assert!(
        !report.contains("walking the seams"),
        "the report narrated itself as well: {report}"
    );
}

/// A source that did not answer is named, split into the kind of not-answered
/// it was, and makes the run exit `4` (§FS-001-forge-interface.6,
/// §FS-010-doctor.5).
#[test]
fn a_lost_source_is_named_with_its_kind_and_the_run_exits_degraded() {
    let tmp = tempdir();
    fixture(
        tmp.path(),
        json!([{ "provider": "demo" }, { "provider": "dead" }]),
    );

    ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget"])
        .assert()
        .code(4)
        .stdout(predicate::str::contains("dead: unreachable"))
        .stdout(predicate::str::contains("degraded"));

    let out = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget", "--json"])
        .output()
        .unwrap();
    let rows: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(rows["projects"][0]["health"], "degraded");
    assert_eq!(rows["projects"][0]["sources"]["answering"], 1);
    assert_eq!(rows["projects"][0]["sources"]["configured"], 2);
    // Asked, not configured: a project's sources are what wrote a slot, which
    // includes a probed task store and a site-level shared source. Reporting
    // the configured count as the denominator said more answered than were
    // asked (§FS-006-project-interface.7).
    assert_eq!(rows["projects"][0]["sources"]["asked"], 2);
    // The distinction is the whole point: a network to wait out asks nothing
    // of the reader, where every other failure sends them to change something.
    assert_eq!(rows["projects"][0]["silent"][0]["unreachable"], true);
}

/// Losing every source is its own condition, not a worse degrade
/// (§FS-010-doctor.5).
#[test]
fn losing_every_source_is_unreachable_rather_than_degraded() {
    let tmp = tempdir();
    fixture(tmp.path(), json!([{ "provider": "dead" }]));

    ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget"])
        .assert()
        .code(3)
        .stdout(predicate::str::contains("unreachable"));
}

/// A registry row naming a root that is not there is a fault, not a shape:
/// it is a row nobody updated after a directory moved, and it is exactly the
/// quiet rot a weekly run exists to find (§FS-010-doctor).
#[test]
fn a_root_that_is_not_on_disk_is_a_fault_and_leads_the_reasons() {
    let tmp = tempdir();
    fixture(tmp.path(), json!([{ "provider": "demo" }]));

    ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "ghost"])
        .assert()
        .code(4)
        .stdout(predicate::str::contains("is not on disk"));

    // And the project whose root is there, watched by a source that answers,
    // is well — the rungs it simply does not have are not faults.
    ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget"])
        .assert()
        .success()
        .stdout(predicate::str::contains("well"));
}

/// The self pass reaches no forge and reads nothing of the reader's, so it is
/// the half that works on a machine with no site at all (§FS-010-doctor.3).
/// This is also the check that catches ephor being wrong rather than the world
/// being away, which is why it is its own exit code.
#[test]
fn the_self_pass_walks_the_seams_against_a_site_it_made_up() {
    // No registry, no configuration, no PATH of ours: what `--self-only`
    // promises is that none of that is read.
    let mut cmd = ephor_cmd();
    cmd.env_remove("EPHOR_REGISTRY");
    cmd.env_remove("EPHOR_STATUS_CONFIG");
    cmd.env("XDG_STATE_HOME", "/nonexistent-doctor-state");
    cmd.env("XDG_DATA_HOME", "/nonexistent-doctor-data");

    let out = cmd
        .args(["doctor", "--self-only", "--json"])
        .output()
        .unwrap();
    // One document with both passes under their own keys, even where only one
    // ran: `ephor doctor --json` used to print the site's and then the self's
    // as two objects on one stream, which is not JSON at all
    // (§FS-011-command-line.7).
    let document: Value = serde_json::from_slice(&out.stdout).unwrap();
    let report = &document["self"];
    assert_eq!(
        report["passed"],
        true,
        "the self pass failed: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(
        document.get("projects").is_none(),
        "--self-only leaves the site half out: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert_eq!(out.status.code(), Some(0));

    // Every seam the spec names is walked, not just the cheap ones.
    let names: Vec<String> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|check| check["check"].as_str().unwrap().to_string())
        .collect();
    for expected in [
        "the published schemas print",
        "a forge out of process answers a refresh",
        "a source that fails is reported, not silent",
        "a branch workspace is checked out",
        "a trailing branch is replayed",
        "an item becomes a ticket, and the ledger reads it back",
        "a task store is read where it lives",
    ] {
        assert!(names.iter().any(|name| name == expected), "{names:?}");
    }
}

/// Nothing of the reader's is written (§FS-010-doctor.4): the self pass makes
/// a temporary place and takes it away again.
#[test]
fn the_self_pass_leaves_nothing_behind() {
    let tmp = tempdir();
    fixture(tmp.path(), json!([{ "provider": "demo" }]));
    let state = tmp.path().join("state");
    // The scratch site goes wherever temporary things go, so this run gets a
    // temporary place of its own — otherwise the assertion below reads every
    // other test's scratch site as this one's leftovers.
    let scratch = tmp.path().join("tmpdir");
    fs::create_dir_all(&scratch).unwrap();

    ephor(tmp.path())
        .env("TMPDIR", &scratch)
        .args(["doctor", "--self-only"])
        .assert()
        .success();

    // The reader's state directory was never touched: no feed cache, no
    // ledger, nothing.
    assert!(
        !state.exists(),
        "the self pass wrote into the reader's state"
    );
    // And what it made for itself is gone.
    let leftovers: Vec<_> = fs::read_dir(&scratch).unwrap().flatten().collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

/// `git -C <dir> <args>`, run by the test itself, with what it printed and how
/// it ended. A command that fails is part of the answer rather than a panic:
/// once `core.bare` is set, `ls-files` in the main checkout fails, and that
/// failure is the damage the assertion has to show.
fn git_reads(dir: &Path, args: &[&str]) -> String {
    let out = git_command()
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    format!(
        "$ git {}\n{}{}{}\n",
        args.join(" "),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
        out.status
    )
}

/// The test's own `git`, required to succeed, committing as nobody's local
/// `[user]`: an identity in the repository's configuration would hide the one
/// the defect writes there.
fn git_does(dir: &Path, args: &[&str]) {
    let out = git_command()
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=owner",
            "-c",
            "user.email=owner@example.org",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?} in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// What a run can change of a repository it was not asked to touch
/// (§REQ-003-test-isolation.1): its configuration, branches and `HEAD`, the
/// index of the checkout at `dir`, and its worktrees.
fn repository_state(dir: &Path) -> String {
    [
        &["config", "--local", "--list"][..],
        &["for-each-ref", "--format=%(refname) %(objectname)"],
        &["symbolic-ref", "HEAD"],
        &["rev-parse", "HEAD"],
        &["ls-files", "--stage"],
        &["worktree", "list", "--porcelain"],
    ]
    .iter()
    .map(|args| git_reads(dir, args))
    .collect()
}

/// A repository of the test's own, on `main` with one tracked file committed,
/// so that its index is a file with an entry in it.
fn repository(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    git_does(dir, &["init", "-q", "--initial-branch=main"]);
    fs::write(dir.join("tracked.txt"), "the owner's\n").unwrap();
    git_does(dir, &["add", "tracked.txt"]);
    git_does(dir, &["commit", "-q", "-m", "base"]);
}

/// `ephor doctor --self-only` with git's repository variables naming
/// `git_dir`, the way a hook hands them on. The harness takes off whatever this
/// process inherited, and the two set here come after that and are kept
/// (§REQ-003-test-isolation.3.2). The scratch site goes under `tmp`.
fn doctor_under(tmp: &Path, work_tree: &Path, git_dir: &Path) -> std::process::Output {
    let scratch = tmp.join("tmpdir");
    fs::create_dir_all(&scratch).unwrap();
    let mut cmd = ephor_cmd();
    cmd.env_remove("EPHOR_REGISTRY");
    cmd.env_remove("EPHOR_STATUS_CONFIG");
    cmd.env("XDG_STATE_HOME", tmp.join("state"));
    cmd.env("XDG_DATA_HOME", tmp.join("data"));
    cmd.env("TMPDIR", &scratch);
    cmd.env("GIT_DIR", git_dir);
    cmd.env("GIT_INDEX_FILE", git_dir.join("index"));
    // A hook runs at the top of the work tree being committed to.
    cmd.current_dir(work_tree);
    cmd.args(["doctor", "--self-only"]).output().unwrap()
}

/// The repository is the evidence, not only the exit code: what the defect does
/// is write, and a run that wrote and then exited 0 would still be the defect.
fn assert_untouched(what: &str, before: &str, after: &str, doctor: &std::process::Output) {
    assert!(
        before == after,
        "doctor --self-only changed {what} (exit {:?}).\n\
         doctor said:\n{}{}\n\
         --- before\n{before}\n--- after\n{after}",
        doctor.status.code(),
        String::from_utf8_lossy(&doctor.stdout),
        String::from_utf8_lossy(&doctor.stderr),
    );
}

/// Run with `GIT_DIR` and `GIT_INDEX_FILE` naming a plain repository, the self
/// pass answers as it does outside a hook and writes nothing into that
/// repository: no `[user]`, no commit on its branch, nothing staged, and no
/// worktree added by the `ephor checkout` it walks (§FS-010-doctor.4.1).
#[test]
fn issue_238_the_self_pass_writes_nothing_into_the_repository_git_dir_names() {
    let tmp = tempdir();
    let plain = tmp.path().join("plain");
    repository(&plain);
    let before = repository_state(&plain);

    let doctor = doctor_under(tmp.path(), &plain, &plain.join(".git"));

    assert_untouched(
        "the repository GIT_DIR names",
        &before,
        &repository_state(&plain),
        &doctor,
    );
    assert_eq!(
        doctor.status.code(),
        Some(0),
        "doctor --self-only under GIT_DIR failed where it passes outside one: {}",
        String::from_utf8_lossy(&doctor.stdout)
    );
}

/// The shape a hook really has in a linked worktree: `GIT_DIR` names the
/// worktree's directory inside the shared `.git`, so whatever follows it writes
/// the configuration every checkout of the project reads. The self pass leaves
/// `core.bare` false and adds no `[user]` there, moves no branch — the one being
/// committed to included — and adds no worktree (§FS-010-doctor.4.1).
#[test]
fn issue_238_the_self_pass_from_a_linked_worktrees_hook_leaves_the_shared_repository_alone() {
    let tmp = tempdir();
    let main = tmp.path().join("main");
    let worktree = tmp.path().join("wt");
    repository(&main);
    git_does(&main, &["worktree", "add", "-q", "-b", "topic", "../wt"]);
    let git_dir = main.join(".git").join("worktrees").join("wt");
    assert!(git_dir.is_dir(), "no gitdir for the linked worktree");
    let before = (repository_state(&main), repository_state(&worktree));

    let doctor = doctor_under(tmp.path(), &worktree, &git_dir);

    // Read from the file, not through discovery, which `core.bare` would bend.
    let shared_config = main.join(".git").join("config");
    let config = |args: &[&str]| {
        let out = git_command()
            .args(["config", "--file"])
            .arg(&shared_config)
            .args(args)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    assert_eq!(
        config(&["--get", "core.bare"]),
        "false",
        "doctor --self-only set core.bare in the shared .git (exit {:?}): {}",
        doctor.status.code(),
        String::from_utf8_lossy(&doctor.stdout)
    );
    assert_eq!(
        config(&["--get-regexp", r"^user\."]),
        "",
        "doctor --self-only wrote an identity into the shared .git"
    );
    assert_untouched(
        "the main checkout's repository",
        &before.0,
        &repository_state(&main),
        &doctor,
    );
    assert_untouched(
        "the linked worktree GIT_DIR names",
        &before.1,
        &repository_state(&worktree),
        &doctor,
    );
    assert_eq!(
        doctor.status.code(),
        Some(0),
        "doctor --self-only under a linked worktree's GIT_DIR failed where it passes \
         outside one: {}",
        String::from_utf8_lossy(&doctor.stdout)
    );
}

/// The roster is reportable before anything depends on it
/// (§FS-005-dispatch.14): each hand, what it resolves to, and why an
/// unavailable one is unavailable — shown with its reason, never hidden.
#[test]
fn the_roster_prints_each_hand_and_why_an_unavailable_one_is_unavailable() {
    let tmp = tempdir();
    fixture_with_work(
        tmp.path(),
        json!([{ "provider": "demo" }]),
        json!({ "runner": "runner-of-ours" }),
    );
    // A PATH of exactly this test's making: the runner and one agent's
    // command are there, every other agent's is not — so which hand is
    // available is this fixture's fact, not the machine's.
    let bin = tmp.path().join("bin");
    make_executable(&bin.join("runner-of-ours"), "#!/bin/sh\nexit 0\n");
    make_executable(&bin.join("claude"), "#!/bin/sh\nexit 0\n");
    let home = tmp.path().join("home");
    let settings = home.join(".config/rhei/settings.json");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(
        &settings,
        r#"{
            "agents": {
                "local": { "command": ["claude"], "modes": { "high": [] } }
            }
        }"#,
    )
    .unwrap();

    let out = ephor(tmp.path())
        .env("PATH", bin.to_string_lossy().to_string())
        .env("HOME", &home)
        .args(["capabilities", "widget"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let report = String::from_utf8_lossy(&out.stdout);
    // The section names the bound runner, since the roster is its knowledge.
    assert!(
        report.contains("who can be asked (runner-of-ours)"),
        "{report}"
    );
    // A hand whose agent is there resolves, with its efforts beside it.
    assert!(report.contains("✓ claude-code"), "{report}");
    assert!(report.contains("its own default model"), "{report}");
    assert!(report.contains("efforts: yolo"), "{report}");
    // One whose agent is not stays on the list with the computed reason.
    assert!(report.contains("✗ codex"), "{report}");
    assert!(report.contains("codex is not on PATH"), "{report}");
    // With agents but no model profiles, the text answer points to the
    // binding-owned way to create a model-carrying, nameable hand
    // (§FS-005-dispatch.14).
    assert!(
        report.contains("no model-carrying hands are configured"),
        "{report}"
    );
    assert!(
        report.contains("Rhei settings `models` registry"),
        "{report}"
    );
    assert!(report.contains("~/.config/rhei/settings.json"), "{report}");

    // The same roster, as the JSON a program reads.
    let out = ephor(tmp.path())
        .env("PATH", bin.to_string_lossy().to_string())
        .env("HOME", &home)
        .args(["capabilities", "widget", "--json"])
        .output()
        .unwrap();
    let rows: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        rows["roster"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect::<std::collections::BTreeSet<_>>(),
        ["hands", "refusal", "runner"].into_iter().collect(),
        "model-profile guidance does not change the JSON roster shape"
    );
    assert_eq!(rows["roster"]["runner"], "runner-of-ours");
    assert_eq!(rows["roster"]["refusal"], Value::Null);
    let hands = rows["roster"]["hands"].as_array().unwrap();
    let by_id = |id: &str| {
        hands
            .iter()
            .find(|hand| hand["id"] == id)
            .unwrap_or_else(|| panic!("no hand '{id}': {hands:?}"))
    };
    assert_eq!(by_id("claude-code")["available"], true);
    assert_eq!(by_id("claude-code")["efforts"], json!(["yolo"]));
    assert_eq!(by_id("codex")["available"], false);
    assert_eq!(by_id("codex")["why"], "codex is not on PATH");

    // Once a profile creates a model-carrying hand, the roster no longer
    // describes itself as agent-default-only.
    fs::write(
        settings,
        r#"{
            "agents": {
                "local": { "command": ["claude"], "modes": { "high": [] } }
            },
            "models": {
                "deep": {
                    "provider": "example", "model": "m-deep", "default_agent": "local"
                }
            }
        }"#,
    )
    .unwrap();
    let out = ephor(tmp.path())
        .env("PATH", bin.to_string_lossy().to_string())
        .env("HOME", &home)
        .args(["capabilities", "widget"])
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&out.stdout);
    assert!(report.contains("✓ deep"), "{report}");
    assert!(
        !report.contains("no model-carrying hands are configured"),
        "{report}"
    );
}

/// The degrade (§FS-005-dispatch.14): with the bound runtime not on `PATH`
/// the roster is empty and says so in the workable rung's own words — the
/// very sentence the rung shows — and every other rung still resolves, so a
/// site nobody hands work to is diagnosed, not broken.
#[test]
fn a_site_with_no_runtime_still_resolves_every_other_rung() {
    let tmp = tempdir();
    fixture_with_work(
        tmp.path(),
        json!([{ "provider": "demo" }]),
        json!({ "runner": "no-such-runtime-anywhere" }),
    );

    let out = ephor(tmp.path())
        .args(["capabilities", "widget"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let report = String::from_utf8_lossy(&out.stdout);
    // The empty roster is said, in the workable rung's words, naming the
    // bound runner rather than the shipped one.
    assert!(report.contains("who can be asked"), "{report}");
    assert!(
        report.contains("nobody — no-such-runtime-anywhere is not on PATH"),
        "{report}"
    );
    // And the ladder is still the ladder: every other rung resolved.
    assert!(report.contains("observable"), "{report}");

    let out = ephor(tmp.path())
        .args(["capabilities", "widget", "--json"])
        .output()
        .unwrap();
    let rows: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(rows["roster"]["hands"], json!([]));
    // One sentence, twice shown: the roster's refusal is the workable rung's
    // reason, because two sentences would drift (§FS-010-doctor.1).
    let workable = rows["projects"][0]["missing"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["rung"] == "workable")
        .expect("the workable rung is missing with the runner gone");
    assert_eq!(rows["roster"]["refusal"], workable["why"]);
    // Rungs that owe nothing to the runtime still hold.
    assert!(rows["projects"][0]["held"]
        .as_array()
        .unwrap()
        .contains(&json!("placed")));
}

/// A project still keeping tool configuration under the deprecated `.agents/`
/// name is named where a person looks (§FS-010-doctor.1,
/// §FS-006-project-interface.12).
///
/// `doctor` judges none of it: where a checkout keeps these files is the
/// probe's question and the probe's sentence, and `doctor` composes it beside
/// the ladder and the sources the way it composes everything else. So it is
/// news rather than a fault — the project is well, the exit code does not move,
/// and nothing about the old name stops the project doing anything
/// (§FS-006-project-interface.10). The report is in the machine form too,
/// because a fact only a person at a terminal can see is a fact nothing can act
/// on (§REQ-002-parity.3).
#[test]
fn doctor_names_a_project_still_keeping_its_tool_configuration_under_the_old_name() {
    let tmp = tempdir();
    fixture(tmp.path(), json!([{ "provider": "demo" }]));
    // A checkout on the layout every one of these files has moved off.
    let old = tmp.path().join("project/.agents");
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("grund.toml"), "project_name = \"widget\"\n").unwrap();
    fs::write(old.join("fissile.toml"), "fissile_config_version = 1\n").unwrap();

    let out = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget"])
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&out.stdout);
    assert!(
        report.contains(".agents/grund.toml") && report.contains(".agents/fissile.toml"),
        "doctor said nothing about a checkout still on the deprecated name:\n{report}"
    );
    // And where they belong now, so the line is actionable without a second
    // lookup.
    assert!(
        report.contains(".agent-grounds/fissile.toml"),
        "the report names the old path without naming the new one:\n{report}"
    );
    // News, not a fault: the project is well and the exit code is what it was.
    assert!(
        out.status.success(),
        "a deprecated path moved the exit code: {:?}",
        out.status.code()
    );

    // The same reading answers a program, per project.
    let out = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget", "--json"])
        .output()
        .unwrap();
    let rows: Value = serde_json::from_slice(&out.stdout).unwrap();
    let widget = rows["projects"][0].to_string();
    assert!(
        widget.contains(".agents/grund.toml") && widget.contains(".agents/fissile.toml"),
        "the machine form left the layout out: {widget}"
    );
    assert_eq!(rows["projects"][0]["health"], "well");

    // A checkout already on the new layout is not named at all: the report is
    // about the deprecated name and nothing else.
    fs::remove_dir_all(&old).unwrap();
    fs::write(
        tmp.path().join("project/grund.toml"),
        "project_name = \"widget\"\n",
    )
    .unwrap();
    let new = tmp.path().join("project/.agent-grounds");
    fs::create_dir_all(&new).unwrap();
    fs::write(new.join("fissile.toml"), "fissile_config_version = 1\n").unwrap();
    let out = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget"])
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&out.stdout);
    assert!(
        !report.contains(".agents/"),
        "a checkout on the new layout was reported anyway:\n{report}"
    );
}

/// Turn `widget` into the shape every branch-addressable project has: its
/// registry root becomes the *container* of checkouts and the checkout itself
/// is `<root>/main`. Returns that checkout.
fn branch_addressable(tmp: &Path) -> PathBuf {
    let registry = tmp.join("workspaces.json");
    let mut doc: Value = serde_json::from_slice(&fs::read(&registry).unwrap()).unwrap();
    doc["projects"][0]["branch_root_template"] = json!("{project_root}/{branch}");
    fs::write(&registry, serde_json::to_string_pretty(&doc).unwrap()).unwrap();
    let checkout = tmp.join("project/main");
    fs::create_dir_all(&checkout).unwrap();
    checkout
}

/// The layout is read in the project's *checkout*, not in the registry root
/// above it (§FS-006-project-interface.12, §FS-010-doctor.1).
///
/// A project carrying a `branch_root_template` keeps its root as the container
/// its workspaces sit in, so the toolchain's files are one level down in each
/// of them. That is the shape of every project in a real registry, and asking
/// the root instead answers about a directory no checkout ever writes: the old
/// name goes unreported where it is, and a stray file in the container gets
/// reported where nobody keeps one.
#[test]
fn doctor_reads_the_layout_where_the_checkout_is_rather_than_the_root_above_it() {
    let tmp = tempdir();
    fixture(tmp.path(), json!([{ "provider": "demo" }]));
    let checkout = branch_addressable(tmp.path());
    // The deprecated name in the checkout, where a project actually keeps it.
    let old = checkout.join(".agents");
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("grund.toml"), "project_name = \"widget\"\n").unwrap();
    // And a file in the container above it, which is nobody's layout.
    let above = tmp.path().join("project/.agents");
    fs::create_dir_all(&above).unwrap();
    fs::write(above.join("fissile.toml"), "fissile_config_version = 1\n").unwrap();

    let out = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget"])
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&out.stdout);
    assert!(
        report.contains(&old.join("grund.toml").display().to_string()),
        "the checkout's deprecated name went unreported:\n{report}"
    );
    assert!(
        !report.contains("fissile.toml"),
        "a file in the container above the checkout was read as the project's layout:\n{report}"
    );
    // Still news rather than a fault, in the templated shape as in the flat one.
    assert!(
        out.status.success(),
        "a deprecated path moved the exit code: {:?}",
        out.status.code()
    );

    // And the same reading answers a program (§REQ-002-parity.3).
    let out = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget", "--json"])
        .output()
        .unwrap();
    let rows: Value = serde_json::from_slice(&out.stdout).unwrap();
    let widget = rows["projects"][0].to_string();
    assert!(
        widget.contains("main/.agents/grund.toml"),
        "the machine form left the checkout's layout out: {widget}"
    );
    assert_eq!(rows["projects"][0]["health"], "well");
}

/// And where no checkout is on disk at all, the container answers for nothing
/// (§FS-006-project-interface.12, §FS-010-doctor.1).
///
/// A branch-addressable project's root is the container by the registry's own
/// word, so a file left there is not a layout any checkout keeps. Reporting it
/// would name a path nobody maintains and send a reader to fix it where it
/// cannot be fixed; the missing workspace is what `doctor` has to say instead.
#[test]
fn doctor_does_not_read_the_container_as_a_checkout_when_no_workspace_is_on_disk() {
    let tmp = tempdir();
    fixture(tmp.path(), json!([{ "provider": "demo" }]));
    let checkout = branch_addressable(tmp.path());
    // The container is on disk, but nothing is checked out under it.
    fs::remove_dir(&checkout).unwrap();
    let stray = tmp.path().join("project/.agents");
    fs::create_dir_all(&stray).unwrap();
    fs::write(stray.join("grund.toml"), "project_name = \"stray\"\n").unwrap();

    let out = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget", "--json"])
        .output()
        .unwrap();
    let rows: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        rows["projects"][0]["deprecated"],
        json!([]),
        "the container's own file was read as the project's layout: {}",
        rows["projects"][0]
    );
}

/// The doctor says how many deadlines the reader keeps and where, and where
/// the file does not read, the sentence every reading refuses with — as a
/// note, so the project stays well and the exit code does not move, as a
/// record of what the reader has read that does not read moves neither
/// (§FS-010-doctor.3, §FS-022-deadlines.5.4).
#[test]
fn doctor_names_the_readers_deadlines_and_a_store_that_does_not_read() {
    let tmp = tempdir();
    fixture(tmp.path(), json!([{ "provider": "demo" }]));
    let store = tmp.path().join("data/ephor/deadlines.json");

    let out = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget"])
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&out.stdout);
    assert!(
        report.contains(&format!("deadlines   0 kept · {}", store.display())),
        "{report}"
    );
    assert!(out.status.success(), "{:?}", out.status.code());

    fs::create_dir_all(store.parent().unwrap()).unwrap();
    fs::write(&store, "{ not json").unwrap();
    let out = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget"])
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&out.stdout);
    assert!(
        report.contains(&format!(
            "Cannot read the deadlines kept at {}: ",
            store.display()
        )) && report.contains("Nothing was changed; repair or move the file."),
        "{report}"
    );
    assert!(
        out.status.success(),
        "a store that does not read moved the exit code: {:?}\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    // Never rewritten by the doctor either.
    assert_eq!(fs::read_to_string(&store).unwrap(), "{ not json");

    // The same note in the machine form, and the project still well.
    let out = ephor(tmp.path())
        .args(["doctor", "--skip-self", "--project", "widget", "--json"])
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["projects"][0]["health"], "well");
    assert!(
        report["notes"].as_array().unwrap().iter().any(|note| note
            .as_str()
            .is_some_and(|note| note.starts_with("Cannot read the deadlines kept at"))),
        "{report}"
    );
    assert!(out.status.success(), "{:?}", out.status.code());
}
