//! E2E-100: a runner written as a path is read as one
//! (§FS-006-project-interface.10.1).
//!
//! The scenario is agent-grounds/ephor#301's. A person binds the runtime in
//! their site configuration the way they write every other path in it, home
//! relative so the file travels between machines: `$HOME/bin/rhei-runner`, or
//! `~/bin/rhei-runner`. The file is there and executable. The *workable* rung
//! must hold exactly as it does for the same file written as an absolute path:
//! `doctor --project` lists the rung, and `work run --project` runs rather than
//! refusing with "<runner> is not on PATH".
//!
//! What this case pins:
//!
//! - `$HOME/...` and `~/...` are expanded before the rung asks, so both hold
//!   it where the absolute spelling does (the absolute spelling is the
//!   control, and holds today);
//! - a runner written as a path that names no file is refused by that path,
//!   never as "not on PATH", because `PATH` is not what was read;
//! - a bare name that is not installed keeps the "not on PATH" sentence (the
//!   control for the wording, and it holds today).
//!
//! The roster beneath the runner names agents of its own that are not on
//! `PATH`; the assertions read the runner's sentence alone.
//!
//! The world's `HOME` is the world itself (`support.rs`), so `$HOME/bin` and
//! `~/bin` name a directory inside it and nothing of the machine is read.

#[path = "../support.rs"]
mod support;

use serde_json::json;
use support::*;

/// A world watching `demo` through one answering source, with an executable
/// runtime stub at `$HOME/bin/rhei-runner` and `work.runner` set to `runner`.
fn bound_to(runner: &str) -> World {
    let world = World::new();
    world.stub(
        "status-reporter",
        &answering(
            json!({"v": 1, "matters": [{
                "key": "demo", "kind": "status", "title": "demo ok", "state": "open"
            }]}),
            0,
        ),
    );
    let bin = world.path().join("bin");
    std::fs::create_dir_all(&bin).expect("the home's bin directory");
    let stub = bin.join("rhei-runner");
    std::fs::write(&stub, "#!/bin/sh\nexit 0\n").expect("the runtime stub");
    make_executable(&stub);
    world.configure(json!({
        "work": {"runner": runner},
        "projects": {PROJECT: {"providers": [{
            "provider": "custom-status", "format": "answer", "command": "status-reporter"
        }]}}
    }));
    world.ephor().args(["refresh", PROJECT]).assert().success();
    world
}

#[cfg(unix)]
fn make_executable(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .expect("make the stub executable");
}

#[cfg(not(unix))]
fn make_executable(_path: &std::path::Path) {}

/// What `ephor doctor --project demo` printed, standard output and error.
fn doctor(world: &World) -> String {
    let output = world
        .ephor()
        .args(["doctor", "--skip-self", "--project", PROJECT])
        .output()
        .expect("doctor runs");
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// `ephor work run --project demo`: its exit status and what it printed.
fn work_run(world: &World) -> (bool, String) {
    let output = world
        .ephor()
        .current_dir(world.path())
        .args(["work", "run", "--project", PROJECT])
        .output()
        .expect("work run runs");
    (
        output.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    )
}

/// The rung holds for `runner`: doctor's project line lists *workable*, no
/// surface says the runner is not on PATH, and `work run` is not refused.
fn holds_the_rung(runner: &str) {
    let world = bound_to(runner);
    let report = doctor(&world);
    let line = report
        .lines()
        .find(|line| line.contains("source(s) answering"))
        .unwrap_or_else(|| panic!("doctor printed no line for {PROJECT}:\n{report}"));
    assert!(
        line.contains("workable"),
        "runner {runner:?} names an executable file, so the workable rung holds; \
         doctor's project line was:\n{line}\n\nwhole report:\n{report}"
    );
    assert!(
        !report.contains("rhei-runner is not on PATH"),
        "doctor refused runner {runner:?} as not on PATH:\n{report}"
    );
    let (ok, said) = work_run(&world);
    assert!(
        ok && !said.contains("rhei-runner is not on PATH"),
        "work run refused runner {runner:?} (success: {ok}):\n{said}"
    );
}

#[test]
#[ignore = "red until #301: a runner written $HOME/... is used unexpanded and reported not on PATH; implement removes this"]
fn a_runner_written_under_home_holds_the_workable_rung() {
    holds_the_rung("$HOME/bin/rhei-runner");
}

#[test]
#[ignore = "red until #301: a runner written ${HOME}/... is used unexpanded and reported not on PATH; implement removes this"]
fn a_runner_written_with_braces_holds_the_workable_rung() {
    holds_the_rung("${HOME}/bin/rhei-runner");
}

#[test]
#[ignore = "red until #301: a runner written ~/... is used unexpanded and reported not on PATH; implement removes this"]
fn a_runner_written_with_a_tilde_holds_the_workable_rung() {
    holds_the_rung("~/bin/rhei-runner");
}

/// The control: the spelling that already works.
#[test]
fn a_runner_written_as_an_absolute_path_holds_the_workable_rung() {
    holds_the_rung_at_home(|home| home.join("bin").join("rhei-runner").display().to_string());
}

/// `holds_the_rung` for a runner spelled from the world's own home.
fn holds_the_rung_at_home(spell: impl Fn(&std::path::Path) -> String) {
    // The world's directory is only known once it exists, so the runner is
    // configured in a second pass over the same world.
    let world = bound_to("placeholder");
    let runner = spell(world.path());
    world.configure(json!({
        "work": {"runner": runner},
        "projects": {PROJECT: {"providers": [{
            "provider": "custom-status", "format": "answer", "command": "status-reporter"
        }]}}
    }));
    let report = doctor(&world);
    let line = report
        .lines()
        .find(|line| line.contains("source(s) answering"))
        .unwrap_or_else(|| panic!("doctor printed no line for {PROJECT}:\n{report}"));
    assert!(
        line.contains("workable") && !report.contains("rhei-runner is not on PATH"),
        "runner {runner:?} names an executable file, so the workable rung holds:\n{report}"
    );
    let (ok, said) = work_run(&world);
    assert!(ok, "work run refused runner {runner:?}:\n{said}");
}

/// A runner written as a path that names no file is refused by that path:
/// `doctor` and `work run` say what is missing, and neither says "not on
/// PATH", because PATH is never consulted for a path.
fn refused_by_its_path(runner: &str, named: &str) {
    let world = bound_to(runner);
    let report = doctor(&world);
    assert!(
        !report.contains("absent-runtime is not on PATH"),
        "runner {runner:?} is a path, so its refusal does not send the reader to PATH:\n{report}"
    );
    let (ok, said) = work_run(&world);
    assert!(
        !ok,
        "work run with a missing runner {runner:?} is refused:\n{said}"
    );
    assert!(
        said.contains(named),
        "work run's refusal names the path it looked at ({named}):\n{said}"
    );
    assert!(
        !said.contains("absent-runtime is not on PATH"),
        "runner {runner:?} is a path, so work run's refusal does not say \"not on PATH\":\n{said}"
    );
}

#[test]
#[ignore = "red until #301: a missing runner written as a path is refused as not on PATH; implement removes this"]
fn a_missing_runner_written_under_home_is_refused_by_its_path() {
    refused_by_its_path("$HOME/bin/absent-runtime", "bin/absent-runtime");
}

#[test]
#[ignore = "red until #301: a missing runner written as an absolute path is refused as not on PATH; implement removes this"]
fn a_missing_absolute_runner_is_refused_by_its_path() {
    let absent = "/nonexistent-ephor-301/bin/absent-runtime";
    refused_by_its_path(absent, absent);
}

/// The control for the wording: a bare name is looked up on PATH, and a bare
/// name that is not there is still said to be not on PATH.
#[test]
fn a_bare_runner_that_is_not_installed_is_not_on_path() {
    let world = bound_to("absent-runtime-ephor-301");
    let (ok, said) = work_run(&world);
    assert!(
        !ok,
        "work run with an uninstalled runner is refused:\n{said}"
    );
    assert!(
        said.contains("absent-runtime-ephor-301 is not on PATH"),
        "a bare runner that is not installed is said to be not on PATH:\n{said}"
    );
}
