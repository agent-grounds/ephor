//! E2E-025-named-run-refusals: one named run has one answer on every surface.
//!
//! A reader can start a matter's work from `ephor work run --item …` or from
//! the work screen's `R` key, and those are one ability rather than two guard
//! sequences (§FS-005-dispatch.30). Root validity is settled before live-run
//! safety, `--force` lifts only the latter, and a full budget is warned about
//! only for groups that passed root validation into ordinary start and safety
//! handling (§FS-015-spend-ceiling.6).

#[path = "../support.rs"]
mod support;

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use support::*;

const ITEM: &str = "acme:app/1";
const OTHER_ITEM: &str = "acme:app/2";
const ROOT_REFUSAL: &str = "no state machine that will read";
const LIVE_REFUSAL: &str = "a run is live in this checkout";
const SPEND_WARNING: &str = "max_spend 0 USD per 24h admits no new autorun starts";

const ACME_FORGE: &str = r#"#!/usr/bin/env bash
set -euo pipefail
cat > /dev/null
case "${1:?subcommand}" in
  capabilities)
    printf '%s' '{"pull_requests":true,"conversation":true,"gate":true}'
    ;;
  pull-requests)
    printf '%s' '[
      { "id": "app/1", "repo": "app", "number": "1",
        "title": "Reproduce refusal ordering", "url": "https://acme.example/pr/1",
        "updated_at": "2026-09-12T10:00:00Z",
        "role": "author", "state": "open", "cited": false,
        "threads": [],
        "gate": { "repos": [{ "repo": "app", "passed": 0, "failed": 1, "running": 0 }] } }
    ]'
    ;;
  *)
    printf '%s' '[]'
    ;;
esac
"#;

/// The marker is the assertion: a refusal may ask the runner what it offers,
/// but it must never cross the `run` seam (§FS-005-dispatch.30). A forced run
/// does cross it and reports itself finished so the next matrix row is clean.
const ACME_RUNTIME: &str = r#"#!/usr/bin/env bash
set -euo pipefail
case "${1:-}" in
  templates)
    printf '%s' '[]'
    ;;
  run)
    if [ "${2:-}" = "--help" ]; then
      printf '%s\n' '      --headless  Detach the run'
    else
      : > "$HOME/runtime.started"
      printf '%s\n' '{"id":"fixture-run","status":"finished","exit_code":0}'
    fi
    ;;
  *)
    printf '%s\n' 'runtime fixture received an unexpected request' >&2
    exit 9
    ;;
esac
"#;

fn configured(max_spend: bool) -> Value {
    let mut work = json!({
        "runner": "acme-runtime",
        "recipes": [{
            "id": "fix-gate",
            "icon": "x",
            "description": "fix the gate",
            "state": "fix",
            "needs_checkout": false,
            "when": { "kinds": ["pr"] },
            "brief": "Fix {title}."
        }]
    });
    if max_spend {
        work["max_spend"] = json!({ "amount": 0, "currency": "USD", "per": "24h" });
    }
    json!({
        "projects": { PROJECT: { "providers": [
            { "provider": "acme", "user": "you", "repos": ["app"] }
        ] } },
        "work": work
    })
}

fn ticketed(max_spend: bool) -> World {
    let world = World::new();
    world.stub("ephor-forge-acme", ACME_FORGE);
    world.stub("acme-runtime", ACME_RUNTIME);
    // Fetch before the budget is written so fixture construction cannot be
    // mistaken for the warning behavior this scenario pins.
    world.configure(configured(false));
    world.ephor().args(["refresh", PROJECT]).assert().success();
    world.configure(configured(max_spend));
    world
        .ephor()
        .args(["work", "dispatch", "--item", ITEM, "--recipe", "fix-gate"])
        .assert()
        .success();
    world
}

fn historical_ticketed() -> World {
    let world = World::new();
    world.stub("ephor-forge-acme", ACME_FORGE);
    world.stub("acme-runtime", ACME_RUNTIME);
    let at = |root: &str, max_spend: bool| {
        let mut work = json!({
            "root": root,
            "recipes": [{
                "id": "fix-gate", "icon": "x", "description": "fix the gate",
                "state": "fix", "needs_checkout": false,
                "root": root, "when": { "kinds": ["pr"] },
                "brief": "Fix {title}."
            }]
        });
        if max_spend {
            work["max_spend"] = json!({ "amount": 0, "currency": "USD", "per": "24h" });
        }
        json!({
            "projects": { PROJECT: {
                "providers": [
                    { "provider": "acme", "user": "you", "repos": ["app"] }
                ],
                "work": work
            } },
            "work": { "runner": "acme-runtime", "root": "{root}/site-panta" }
        })
    };

    world.configure(at("{root}/root-a", false));
    world.ephor().args(["refresh", PROJECT]).assert().success();
    world
        .ephor()
        .args(["work", "dispatch", "--item", ITEM, "--recipe", "fix-gate"])
        .assert()
        .success();
    world.configure(at("{root}/root-b", false));
    world
        .ephor()
        .args([
            "work", "dispatch", "--item", ITEM, "--recipe", "fix-gate", "--again",
        ])
        .assert()
        .success();

    let ledger = read_json(&world.path().join("state/ephor/work.json"));
    let latest = PathBuf::from(
        ledger["entries"][ITEM]["plan"]
            .as_str()
            .expect("the latest item-level plan"),
    );
    fs::remove_file(latest).expect("remove only the current plan");
    world.configure(at("{root}/root-b", true));
    world
}

fn root(world: &World) -> PathBuf {
    world.forest().join("panta")
}

fn marker(world: &World) -> PathBuf {
    world.path().join("runtime.started")
}

fn unreadable(world: &World) {
    fs::remove_file(root(world).join("states.yaml")).expect("remove the root's machine");
}

fn hold(root: &Path) -> fs::File {
    fs::create_dir_all(root.join(".rhei")).expect("the runtime directory");
    fs::write(root.join(".rhei/run.lock"), "").expect("the run lock");
    let holder = fs::File::open(root.join(".rhei/run.lock")).expect("open the run lock");
    holder.lock().expect("hold the run lock");
    holder
}

fn run(world: &World, args: &[&str]) -> Output {
    world.ephor().args(args).output().expect("ephor runs")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn check_refusal(
    failures: &mut Vec<String>,
    label: &str,
    output: &Output,
    wanted: &str,
    unwanted: &str,
) {
    let said = stderr(output);
    if output.status.code() != Some(1) {
        failures.push(format!(
            "{label}: established refusal exit changed from 1: {:?}",
            output.status.code()
        ));
    }
    if !said.contains(wanted) {
        failures.push(format!("{label}: missing {wanted:?} in stderr:\n{said}"));
    }
    if said.contains(unwanted) {
        failures.push(format!("{label}: selected {unwanted:?} instead:\n{said}"));
    }
}

fn check_json_reading(
    failures: &mut Vec<String>,
    label: &str,
    output: &Output,
    refused: usize,
) -> Option<Value> {
    let reading: Value = match serde_json::from_slice(&output.stdout) {
        Ok(reading) => reading,
        Err(error) => {
            failures.push(format!(
                "{label}: stdout is not the established work-run JSON shape: {error}\n{}",
                String::from_utf8_lossy(&output.stdout)
            ));
            return None;
        }
    };
    let problems = ephor::api::schema::holds("work-run", &reading);
    if !problems.is_empty() {
        failures.push(format!(
            "{label}: work-run JSON no longer matches its schema: {problems:?}\n{reading}"
        ));
    }
    if reading["refused"] != json!(refused) || reading["failed"] != json!(0) {
        failures.push(format!(
            "{label}: expected refused={refused} and failed=0 without changing the reading: {reading}"
        ));
    }
    Some(reading)
}

/// Root refusal, live safety, `--force`, and warning eligibility are one
/// ordered matrix (§FS-005-dispatch.30, §FS-015-spend-ceiling.6). The checks
/// are accumulated so a pre-fix run records every wrong cell, not merely the
/// first one encountered.
#[test]
fn issue_90_named_run_decision_orders_root_live_force_and_warning_eligibility() {
    let mut failures = Vec::new();

    let broken = ticketed(true);
    unreadable(&broken);
    let _broken_holder = hold(&root(&broken));
    for (label, force) in [
        ("root plus live lock", false),
        ("root plus live lock under --force", true),
    ] {
        let mut args = vec!["work", "run", "--item", ITEM, "--json"];
        if force {
            args.push("--force");
        }
        let output = run(&broken, &args);
        check_refusal(&mut failures, label, &output, ROOT_REFUSAL, LIVE_REFUSAL);
        check_json_reading(&mut failures, label, &output, 1);
        if stderr(&output).contains(SPEND_WARNING) {
            failures.push(format!(
                "{label}: an all-root-refused selection emitted a spend warning:\n{}",
                stderr(&output)
            ));
        }
    }
    if marker(&broken).exists() {
        failures.push("a root refusal launched the runtime, including under --force".to_string());
    }

    let valid = ticketed(true);
    let valid_holder = hold(&root(&valid));
    let held = run(&valid, &["work", "run", "--item", ITEM, "--json"]);
    check_refusal(
        &mut failures,
        "valid root plus live lock",
        &held,
        LIVE_REFUSAL,
        ROOT_REFUSAL,
    );
    check_json_reading(&mut failures, "valid root plus live lock", &held, 1);
    if !stderr(&held).contains(SPEND_WARNING) {
        failures.push(format!(
            "valid root plus live lock lost warning eligibility:\n{}",
            stderr(&held)
        ));
    }
    if marker(&valid).exists() {
        failures.push("an unforced live refusal launched the runtime".to_string());
    }
    let forced = run(
        &valid,
        &["work", "run", "--item", ITEM, "--json", "--force"],
    );
    if !forced.status.success() {
        failures.push(format!(
            "--force did not lift the live-run refusal:\n{}",
            stderr(&forced)
        ));
    }
    if !marker(&valid).exists() {
        failures.push("--force lifted the live refusal but did not launch the runtime".to_string());
    }
    if let Some(reading) = check_json_reading(&mut failures, "forced valid root", &forced, 0) {
        if reading["runs"][0]["outcome"] != "done"
            || reading["runs"][0]["plans"] != json!(["acme-app-1-bad8e85a"])
        {
            failures.push(format!(
                "--force changed the successful launch or its plan selection: {reading}"
            ));
        }
    }
    drop(valid_holder);

    let mixed = ticketed(false);
    add_root_refused_project(&mixed);
    let _ordinary_holder = hold(&root(&mixed));
    set_project_budget(&mixed, "broken", true);
    let filtered = run(&mixed, &["--act", "work", "run", "--json"]);
    check_json_reading(&mut failures, "mixed filtered budget", &filtered, 2);
    if stderr(&filtered).contains("projects.broken.work.max_spend") {
        failures.push(format!(
            "a root-refused project entered the mixed-selection budget lookup:\n{}",
            stderr(&filtered)
        ));
    }
    set_project_budget(&mixed, PROJECT, true);
    set_project_budget(&mixed, "broken", false);
    let eligible = run(&mixed, &["--act", "work", "run", "--json"]);
    check_json_reading(&mut failures, "mixed eligible budget", &eligible, 2);
    if !stderr(&eligible).contains("projects.demo.work.max_spend") {
        failures.push(format!(
            "the ordinary live-refused group in a mixed selection was not warning-eligible:\n{}",
            stderr(&eligible)
        ));
    }
    if marker(&mixed).exists() {
        failures.push("the mixed selection launched through either refusal".to_string());
    }

    assert!(
        failures.is_empty(),
        "the named-run decision matrix drifted:\n- {}",
        failures.join("\n- ")
    );
}

/// A plain run attributes an earlier committed placement to the project whose
/// recorded plan actually contributes runnable work. Moving the item-level
/// placement does not lose its project budget, while the matrix above keeps
/// unreadable copied plans out (§FS-005-dispatch.15.1,
/// §FS-005-dispatch.30, §FS-015-spend-ceiling.6).
#[test]
fn issue_43_a_historical_runnable_root_keeps_its_project_spend_warning() {
    let world = historical_ticketed();
    let historical = world.forest().join("root-a");
    let _holder = hold(&historical);
    let output = run(&world, &["work", "run", "--json"]);
    let mut failures = Vec::new();
    check_refusal(
        &mut failures,
        "historical root plus live lock",
        &output,
        LIVE_REFUSAL,
        ROOT_REFUSAL,
    );
    check_json_reading(&mut failures, "historical root plus live lock", &output, 1);
    if !stderr(&output).contains("projects.demo.work.max_spend")
        || !stderr(&output).contains(SPEND_WARNING)
    {
        failures.push(format!(
            "the historical runnable root lost its project spend warning:\n{}",
            stderr(&output)
        ));
    }
    if marker(&world).exists() {
        failures.push("the historical live refusal launched the runtime".to_string());
    }
    assert!(
        failures.is_empty(),
        "historical-root attribution drifted:\n- {}",
        failures.join("\n- ")
    );
}

/// The ticket's original one-item reproducer, as a repository scenario: one
/// unreadable root, one held run lock, and one zero spend ceiling. Both
/// reader-facing surfaces must render the root decision and start nothing
/// (§FS-005-dispatch.30, §FS-015-spend-ceiling.6).
#[cfg(unix)]
#[test]
fn issue_90_cli_and_work_screen_render_the_same_root_refusal() {
    let world = ticketed(true);
    unreadable(&world);
    let _holder = hold(&root(&world));
    let mut failures = Vec::new();

    let cli = run(&world, &["work", "run", "--item", ITEM]);
    check_refusal(&mut failures, "command", &cli, ROOT_REFUSAL, LIVE_REFUSAL);
    if stderr(&cli).contains(SPEND_WARNING) {
        failures.push(format!(
            "command emitted a warning over an all-root-refused selection:\n{}",
            stderr(&cli)
        ));
    }

    let tui = screen(&world);
    let transcript = terminal_text(&tui.stdout);
    if !tui.status.success() {
        failures.push(format!(
            "the work screen did not preserve its successful terminal exit: {:?}\n{transcript}\n{}",
            tui.status.code(),
            stderr(&tui)
        ));
    }
    if !terminal_has(&transcript, ROOT_REFUSAL) {
        failures.push(format!(
            "work screen omitted the root refusal:\n{transcript}"
        ));
    }
    if terminal_has(&transcript, LIVE_REFUSAL) {
        failures.push(format!(
            "work screen replaced the shared root decision with its live-run guard:\n{transcript}"
        ));
    }
    if terminal_has(&transcript, SPEND_WARNING) {
        failures.push(format!(
            "work screen emitted a warning over an all-root-refused selection:\n{transcript}"
        ));
    }
    if marker(&world).exists() {
        failures.push("either surface launched the runtime".to_string());
    }

    assert!(
        failures.is_empty(),
        "the two named-run surfaces did not render one decision:\n- {}",
        failures.join("\n- ")
    );
}

/// A stand-in for the work screen, as `screen`'s driver sees it leave: it
/// takes keys in raw mode and echoes each one, and after the second `q` it
/// closes its terminal and lingers before exiting 0. It enters raw mode
/// without flushing its input, as the work screen does, so a key typed before
/// it got there is kept. Run with anything other than `tui --overview`, as
/// `settle` runs it, it exits at once.
#[cfg(unix)]
const LINGERING_TUI: &str = r#"#!/usr/bin/env python3
import os, sys, termios, time, tty
if sys.argv[1:] != ["tui", "--overview"]:
    sys.exit(2)
tty.setraw(0, termios.TCSANOW)
os.write(1, b"stand-in ready")
quits = 0
while quits < 2:
    key = os.read(0, 1)
    if not key:
        os._exit(3)
    os.write(1, b"\r\nkey " + key)
    if key == b"q":
        quits += 1
for fd in (0, 1, 2):
    os.close(fd)
time.sleep(0.3)
os._exit(0)
"#;

/// The pty driver reports the work screen's own exit, however the screen
/// leaves its terminal (agent-grounds/ephor#210). A process that exits has its
/// descriptors closed before it can be reaped, so the pty master can read
/// end-of-file while the child still polls as running. On a loaded macOS
/// runner the work screen's clean exit fell into that window and
/// `issue_90_cli_and_work_screen_render_the_same_root_refusal` read it as 124,
/// the deadline's status, four seconds into a fifteen-second deadline. The
/// stand-in closes its terminal and lingers 0.3 s before exiting 0, which puts
/// every platform in that window on purpose.
#[cfg(unix)]
#[test]
fn issue_210_the_pty_driver_keeps_a_clean_exit_that_closes_its_terminal_first() {
    let world = World::new();
    let tui = world.stub("lingering-tui", LINGERING_TUI);
    settle(&tui);

    let started = std::time::Instant::now();
    let driven = Command::new("python3")
        .arg("-c")
        .arg(PTY_DRIVER)
        .arg(&tui)
        // The stand-in's first frame (§REQ-003-test-isolation.6); it has no load to wait out.
        .arg("stand-in ready")
        .output()
        .expect("drive the stand-in through a pseudo-terminal");
    let took = started.elapsed();
    let transcript = String::from_utf8_lossy(&driven.stdout);

    assert_eq!(
        transcript.matches("key ").count(),
        5,
        "the stand-in did not take all of `jwRqq`, so its exit says nothing about the driver:\n\
         {transcript}\n{}",
        stderr(&driven)
    );
    assert_eq!(
        driven.status.code(),
        Some(0),
        "the driver reported {:?} after {:.1}s for a program that exited 0 once it had closed \
         its terminal; 124 is the 15 s deadline's status alone:\n{transcript}\n{}",
        driven.status.code(),
        took.as_secs_f64(),
        stderr(&driven)
    );
}

/// The text the pty driver waits for before its first key
/// (§REQ-003-test-isolation.6): a token of the start screen's header,
/// ` ephor stream (<mode>)`, which `tui --overview` draws in its first frame
/// whatever the world holds and the loading frame never draws. It is the word
/// alone because the loading frame's header already says ` ephor`, so a
/// renderer that writes only the cells that changed writes `stream` without it.
#[cfg(unix)]
const START_SCREEN: &str = "stream";

/// A stand-in for `ephor tui` that loads, as §FS-019-waiting.5.1 says it does:
/// it enters raw mode, draws a loading line in ephor's words, and for two
/// seconds reads and drops every key, including any typed into the terminal
/// before it got there; a `q` in that time quits it with success. Then it
/// draws the start screen's header and, like `LINGERING_TUI`, echoes each key
/// and exits 0 after the second `q`. How long it loads is its own and not the
/// machine's, so a driver that types into the load is caught on any machine.
/// Run with anything other than `tui --overview`, as `settle` runs it, it
/// exits at once.
#[cfg(unix)]
const LOADING_TUI: &str = r#"#!/usr/bin/env python3
import os, select, sys, termios, time, tty
if sys.argv[1:] != ["tui", "--overview"]:
    sys.exit(2)
tty.setraw(0, termios.TCSANOW)
os.write(1, "\x1b[2J\x1b[H ephor\r\n Reading the registry…".encode())
loaded = time.monotonic() + 2.0
while True:
    left = loaded - time.monotonic()
    if left <= 0:
        break
    ready, _, _ = select.select([0], [], [], left)
    if ready:
        key = os.read(0, 1)
        if not key:
            os._exit(3)
        if key in (b"q", b"\x03"):
            os._exit(0)
os.write(1, b"\x1b[2J\x1b[H ephor stream (unread)")
quits = 0
while quits < 2:
    key = os.read(0, 1)
    if not key:
        os._exit(3)
    os.write(1, b"\r\nkey " + key)
    if key == b"q":
        quits += 1
os._exit(0)
"#;

/// The pty driver types nothing until the interface has loaded
/// (§REQ-003-test-isolation.6, agent-grounds/ephor#279). `ephor tui` drops
/// every key but `q` and `ctrl-c` while its session loads
/// (§FS-019-waiting.5.1), and on a loaded machine the load outlasted the
/// driver's fixed half-second settle, so `j`, `w` and `R` were dropped, the
/// work screen never opened, and
/// `issue_90_cli_and_work_screen_render_the_same_root_refusal` read the feed
/// screen instead. The stand-in loads for two seconds on any machine; the
/// driver is told the start screen's text and must wait for it, so all five
/// of `jwRqq` reach the loaded screen and the stand-in's exit 0 comes back.
#[cfg(unix)]
#[test]
fn issue_279_the_pty_driver_types_nothing_until_the_interface_has_loaded() {
    let world = World::new();
    let tui = world.stub("loading-tui", LOADING_TUI);
    settle(&tui);

    let started = std::time::Instant::now();
    let driven = Command::new("python3")
        .arg("-c")
        .arg(PTY_DRIVER)
        .arg(&tui)
        .arg(START_SCREEN)
        .output()
        .expect("drive the loading stand-in through a pseudo-terminal");
    let took = started.elapsed();
    let transcript = String::from_utf8_lossy(&driven.stdout);
    let taken = transcript
        .split_once(START_SCREEN)
        .map_or(0, |(_, after)| after.matches("key ").count());

    assert_eq!(
        taken,
        5,
        "the stand-in took {taken} of `jwRqq` after it loaded: the driver typed into the \
         loading frame, which drops every key but `q` (§FS-019-waiting.5.1), instead of \
         waiting for {START_SCREEN:?}:\n{transcript}\n{}",
        stderr(&driven)
    );
    assert_eq!(
        driven.status.code(),
        Some(0),
        "the driver reported {:?} after {:.1}s for a stand-in that loaded in 2 s and exited 0:\n\
         {transcript}\n{}",
        driven.status.code(),
        took.as_secs_f64(),
        stderr(&driven)
    );
}

/// A load that outlasts the pty driver's deadline ends the case with 124 and
/// one line naming the text the driver waited for (§REQ-003-test-isolation.6),
/// so it reads as a load that never ended and not as a screen that showed the
/// wrong thing. The driver's deadline is set to one second, under the
/// stand-in's two-second load, so the pin costs a second rather than the
/// default fifteen, and the driver types nothing into the load.
#[cfg(unix)]
#[test]
fn issue_279_the_pty_driver_names_the_start_screen_its_deadline_came_before() {
    let world = World::new();
    let tui = world.stub("loading-tui", LOADING_TUI);
    settle(&tui);

    let started = std::time::Instant::now();
    let driven = Command::new("python3")
        .arg("-c")
        .arg(PTY_DRIVER)
        .arg(&tui)
        .arg(START_SCREEN)
        .arg("1")
        .output()
        .expect("drive the loading stand-in through a pseudo-terminal");
    let took = started.elapsed();
    let transcript = String::from_utf8_lossy(&driven.stdout);

    assert_eq!(
        driven.status.code(),
        Some(124),
        "the driver reported {:?} after {:.1}s for a stand-in still loading at its 1 s deadline; \
         a 0 means it typed a `q` into the load:\n{transcript}\n{}",
        driven.status.code(),
        took.as_secs_f64(),
        stderr(&driven)
    );
    assert_eq!(
        stderr(&driven),
        format!("pty driver: the start screen never drew {START_SCREEN:?} within 1 s\n"),
        "the deadline did not end the case with one line naming the text it waited for:\n\
         {transcript}"
    );
}

/// Run `jwRqq` through a real pseudo-terminal: down to the project, open its
/// work, press the run key, then leave both screens. The first key waits for
/// the start screen's header, `START_SCREEN` (§REQ-003-test-isolation.6):
/// until it is drawn `ephor tui` shows its loading frame, which drops every
/// key but `q` and `ctrl-c` (§FS-019-waiting.5.1), and on a loaded machine the
/// load outlasted the fixed half second the driver once waited, so the keys
/// meant for the work screen were dropped (agent-grounds/ephor#279). Once the
/// start screen is drawn the session keeps what is typed ahead of it, so each
/// later key waits out a fixed settle window only as pacing: a slower renderer
/// (seen under load on the macOS runner) gets to finish one redraw before the
/// next key lands mid-frame, the way a real reader's keystrokes are spaced out
/// rather than arriving as one burst. That window is fixed rather than "wait
/// for quiet" because the screen redraws on its own tick and is never actually
/// quiet.
///
/// The pty is unusually wide (see `COLS` on `terminal_text` below): the work
/// screen's header is one fixed row with no wrap, and the refusal names the
/// work root's absolute path twice. macOS hands out a `/private/var/folders/…`
/// world path far longer than Linux's `/tmp/…`, long enough on its own to
/// clip the message before the words this case checks for — a fact about
/// where the operating system puts a temp directory, not about the decision
/// under test, so the terminal is sized to never clip it rather than
/// narrowed to whatever a real reader's window happens to be. Python's
/// standard-library PTY is the test-only scaffold; the ephor binary and
/// every seam it calls are the real path under test.
#[cfg(unix)]
fn screen(world: &World) -> Output {
    let ephor = world.ephor_raw();
    let mut command = Command::new("python3");
    // The removals too, so the `ephor` the driver starts inherits no `GIT_*`
    // (§REQ-003-test-isolation.3.3).
    for (key, value) in ephor.get_envs() {
        match value {
            Some(value) => command.env(key, value),
            None => command.env_remove(key),
        };
    }
    command
        .env("NO_COLOR", "1")
        .arg("-c")
        .arg(PTY_DRIVER)
        .arg(ephor.get_program())
        .arg(START_SCREEN)
        .output()
        .expect("drive the work screen through a pseudo-terminal")
}

/// The pseudo-terminal driver `screen` runs, kept apart so that the driver
/// itself can be pinned against stand-ins for the work screen (see
/// `issue_210_the_pty_driver_keeps_a_clean_exit_that_closes_its_terminal_first`
/// and `issue_279_the_pty_driver_types_nothing_until_the_interface_has_loaded`).
/// `python3 -c PTY_DRIVER <program> <ready-text> [<deadline-seconds>]` runs
/// `<program> tui --overview` on the pty — the keys below are the overview's,
/// and the interface opens on the Waiting screen unless told otherwise
/// (§FS-019-waiting.5) — types `jwRqq` into it, writes everything the terminal
/// received to its own stdout, and exits with the program's own status; 124
/// means its deadline, 15 s unless the third argument says otherwise, came
/// first.
///
/// It types nothing until `<ready-text>` is in what the terminal has received
/// so far (§REQ-003-test-isolation.6): `ephor tui` draws a loading frame while
/// its session opens and drops every key but `q` and `ctrl-c` there
/// (§FS-019-waiting.5.1), and how long that takes belongs to the machine. The
/// text is matched in all the bytes received, never in one read, so a read
/// boundary cannot split it. A program that leaves before drawing it is
/// reported by its own status, as ever; a deadline that comes first ends the
/// run with 124 and one stderr line naming the text, so a load that never ends
/// reads as that rather than as a screen that showed the wrong thing.
///
/// An end of file on the master ends the reading but not the wait: the driver
/// then waits for the program, up to that same deadline, before it reports
/// anything.
#[cfg(unix)]
const PTY_DRIVER: &str = r#"import fcntl, os, pty, select, struct, subprocess, sys, termios, time
if len(sys.argv) not in (3, 4):
    sys.exit("usage: PTY_DRIVER <program> <ready-text> [<deadline-seconds>]")
ready_text = sys.argv[2]
limit = float(sys.argv[3]) if len(sys.argv) == 4 else 15
master, slave = pty.openpty()
fcntl.ioctl(master, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 400, 0, 0))
child = subprocess.Popen([sys.argv[1], "tui", "--overview"], stdin=slave, stdout=slave, stderr=slave)
os.close(slave)
chunks = []
deadline = time.monotonic() + limit

def settle(seconds):
    # False once the terminal ended or the program left: nothing more will be drawn.
    end = min(time.monotonic() + seconds, deadline)
    while time.monotonic() < end:
        ready, _, _ = select.select([master], [], [], 0.05)
        if ready:
            try:
                chunk = os.read(master, 65536)
            except OSError:
                return False
            if not chunk:
                return False
            chunks.append(chunk)
        if child.poll() is not None:
            return False
    return True

def wait_for(text):
    # §REQ-003-test-isolation.6: in everything received, so no read boundary splits it.
    while text.encode() not in b"".join(chunks):
        if time.monotonic() >= deadline or not settle(0.05):
            return False
    return True

loaded = wait_for(ready_text)
if loaded:
    for key in b"jwRqq":
        os.write(master, bytes([key]))
        settle(0.5)

while time.monotonic() < deadline:
    ready, _, _ = select.select([master], [], [], 0.1)
    if ready:
        try:
            chunk = os.read(master, 65536)
        except OSError:
            break
        if not chunk:
            break
        chunks.append(chunk)
    if child.poll() is not None:
        break

try:
    status = child.wait(timeout=max(deadline - time.monotonic(), 0))
except subprocess.TimeoutExpired:
    child.terminate()
    child.wait(timeout=2)
    status = 124
    if ready_text.encode() not in b"".join(chunks):
        sys.stderr.write('pty driver: the start screen never drew "%s" within %g s\n' % (ready_text, limit))
os.close(master)
sys.stdout.buffer.write(b"".join(chunks))
sys.exit(status)
"#;

/// Replay the raw stream onto a fixed grid the size of the pty (the
/// TIOCSWINSZ above) and read back the cells, rather than concatenating
/// bytes in write order. A full-screen renderer repaints by moving the
/// cursor and writing only the cells that changed, so two halves of one line
/// can be written with an unrelated, later-changing region of the screen (a
/// header clock, say) landing in between them; write order is not reading
/// order. Replaying cursor moves and erases onto a grid gets back what a
/// person watching the terminal actually saw. The assertion is on that
/// answer, not on a renderer's cursor movement.
fn terminal_text(bytes: &[u8]) -> String {
    const ROWS: usize = 24;
    const COLS: usize = 400;
    let mut grid = vec![vec![' '; COLS]; ROWS];
    let mut row = 0usize;
    let mut col = 0usize;

    let chars: Vec<char> = String::from_utf8_lossy(bytes).chars().collect();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c != '\u{1b}' {
            match c {
                '\r' => col = 0,
                '\n' => row = (row + 1).min(ROWS - 1),
                _ if (c as u32) < 0x20 => {}
                _ => {
                    if col >= COLS {
                        row = (row + 1).min(ROWS - 1);
                        col = 0;
                    }
                    grid[row][col] = c;
                    col += 1;
                }
            }
            at += 1;
            continue;
        }
        if chars.get(at + 1) != Some(&'[') {
            at += 1;
            continue;
        }
        let mut end = at + 2;
        while end < chars.len() && !('\u{40}'..='\u{7e}').contains(&chars[end]) {
            end += 1;
        }
        if end >= chars.len() {
            break;
        }
        let final_byte = chars[end];
        let params: Vec<Option<i64>> = chars[at + 2..end]
            .iter()
            .collect::<String>()
            .trim_start_matches('?')
            .split(';')
            .map(|param| param.parse::<i64>().ok())
            .collect();
        let moved_by = |index: usize| -> usize {
            params
                .get(index)
                .copied()
                .flatten()
                .filter(|value| *value > 0)
                .unwrap_or(1) as usize
        };
        let erase_mode =
            |index: usize| -> i64 { params.get(index).copied().flatten().unwrap_or(0) };
        match final_byte {
            'H' | 'f' => {
                row = (moved_by(0) - 1).min(ROWS - 1);
                col = (moved_by(1) - 1).min(COLS - 1);
            }
            'A' => row = row.saturating_sub(moved_by(0)),
            'B' => row = (row + moved_by(0)).min(ROWS - 1),
            'C' => col = (col + moved_by(0)).min(COLS - 1),
            'D' => col = col.saturating_sub(moved_by(0)),
            'J' => {
                if matches!(erase_mode(0), 2 | 3) {
                    grid = vec![vec![' '; COLS]; ROWS];
                }
            }
            'K' => match erase_mode(0) {
                0 => grid[row][col..].fill(' '),
                1 => grid[row][..=col].fill(' '),
                _ => grid[row].fill(' '),
            },
            'h' if erase_mode(0) == 1049 => grid = vec![vec![' '; COLS]; ROWS],
            _ => {}
        }
        at = end + 1;
    }

    grid.into_iter()
        .map(|line| line.into_iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

fn terminal_has(transcript: &str, phrase: &str) -> bool {
    let letters = |text: &str| {
        text.chars()
            .filter(|character| character.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    letters(transcript).contains(&letters(phrase))
}

/// Add another known matter in its own project by copying the dispatch's own
/// plan and ledger row. This keeps the mixed-selection check about named-run
/// classification rather than about a second dispatch implementation.
fn add_root_refused_project(world: &World) {
    let mut registry = world.registry_doc();
    let mut project = registry["projects"][0].clone();
    project["id"] = json!("broken");
    project["display_name"] = json!("Broken");
    project["root"] = json!(world.path().join("broken"));
    project["branches"] = json!([]);
    registry["projects"]
        .as_array_mut()
        .expect("project rows")
        .push(project);
    write_json(&world.registry_path(), &registry);

    let ledger_path = world.path().join("state/ephor/work.json");
    let mut ledger = read_json(&ledger_path);
    let mut copied = ledger["entries"][ITEM].clone();
    let source_plan = PathBuf::from(copied["plan"].as_str().expect("the dispatched plan's path"));
    let second_root = world.path().join("broken/panta");
    fs::create_dir_all(&second_root).expect("the second work root");
    let second_plan = second_root.join("acme-app-2-b9d8e6c7.rhei.md");
    fs::copy(source_plan, &second_plan).expect("copy the dispatched plan");
    copied["project"] = json!("broken");
    copied["root"] = json!(second_root);
    copied["checkout"] = json!(world.path().join("broken"));
    copied["branch"] = Value::Null;
    // This is a current dispatch in the destination project, not an item-level
    // legacy seed hiding source provenance (§FS-005-dispatch.30).
    let dispatches = copied["dispatches"]
        .as_array_mut()
        .expect("current dispatches");
    assert!(
        !dispatches.is_empty(),
        "the copied matter has current dispatches"
    );
    for dispatch in dispatches {
        dispatch["root"] = json!(second_root);
        dispatch["checkout"] = json!(world.path().join("broken"));
        dispatch["branch"] = Value::Null;
    }
    copied["plan_id"] = json!("acme-app-2-b9d8e6c7");
    copied["plan"] = json!(second_plan);
    ledger["entries"][OTHER_ITEM] = copied;
    write_json(&ledger_path, &ledger);

    let mut config = read_json(&world.config_path());
    config["projects"]["broken"] = json!({ "providers": [] });
    write_json(&world.config_path(), &config);
}

fn set_project_budget(world: &World, project: &str, full: bool) {
    let mut config = read_json(&world.config_path());
    config["projects"][project]["work"]["max_spend"] = match full {
        true => json!({ "amount": 0, "currency": "USD", "per": "24h" }),
        false => Value::Null,
    };
    write_json(&world.config_path(), &config);
}
