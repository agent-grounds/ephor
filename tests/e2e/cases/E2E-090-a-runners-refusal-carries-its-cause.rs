//! E2E-090: a runner's refusal reaches the reader with its cause.
//!
//! A person asks `ephor work lay` for a workflow, and the bound runner refuses
//! to write it: its validator found the plan's tasks in states no machine
//! declares, and printed a report saying so. The report opens with a heading
//! and the place it was about, framed in box-drawing, and says what is wrong
//! only after them. The one line ephor prints must carry that cause, not the
//! frame around it, or the person has to run the runner again by hand to learn
//! why nothing was laid (§FS-005-dispatch.19.1).
//!
//! The runner here is a stub whose `instantiate` writes the shipped runtime's
//! own validation report, captured verbatim, to standard error and exits 1 —
//! once bare, and once behind two warnings of the length the runtime prints
//! under a real configuration, which arrive first because the runner's
//! standard error is captured with its standard output. A third stub prints a
//! warning the runtime wraps onto an indented second line ahead of a framed
//! refusal: the line ephor prints opens with that refusal, and nothing of the
//! warning's continuation stands in front of it.

#[path = "../support.rs"]
mod support;

use serde_json::json;
use support::*;

const ITEM: &str = "acme:app/803";

/// The shipped runtime's own validation report, captured verbatim.
const REPORT: &str = include_str!("../../../src/work/runtime/fixture_runner_refusal.txt");

/// Two warnings of the length the shipped runtime prints them.
const WARNINGS: &str = "warning: agents.agy declares no family, and 'agy' is not a built-in \
agent, so its invocations are not measured: each is charged the spend reserve as unmeasurable. \
Declare \"family\" to measure it; the measured families are claude-code, codex, pi.\n\
warning: agents.gmi declares no family, and 'gmi' is not a built-in agent, so its invocations \
are not measured: each is charged the spend reserve as unmeasurable. Declare \"family\" to \
measure it; the measured families are claude-code, codex, pi.\n";

/// A warning the shipped runtime wraps itself, its second line indented to
/// where the warning's own words begin, ahead of a framed refusal and the way
/// out it offers — what a runner printed in agent-grounds/ephor#284. Spelled
/// with `concat!` because a `\` line continuation would take the indentation.
const WRAPPED_WARNING_AHEAD_OF_A_REFUSAL: &str = concat!(
    "warning: travel for claude-code:opus now counts against 'plan.3'; it was\n",
    "         counted against 'plan.1', which this plan no longer has\n",
    "  × transition limit reached for Task plan.3: 12 of 12 edges spent\n",
    "  help: raise the transition limit or finish the task by hand\n",
);

/// A world watching one matter, with an entry for a workflow the bound runner
/// offers and refuses to instantiate, printing `printed` on standard error.
fn refusing(printed: &str) -> World {
    let world = World::new();
    assert!(git_command()
        .current_dir(world.forest())
        .args(["init", "-q"])
        .status()
        .expect("initialize the project checkout")
        .success());
    world.stub(
        "status-reporter",
        &answering(
            json!({"v": 1, "matters": [{
                "key": ITEM, "kind": "issue",
                "title": "Release notes omit the previous tag", "state": "open"
            }]}),
            0,
        ),
    );
    let refusal = world.path().join("refusal.txt");
    std::fs::write(&refusal, printed).expect("what the runner prints");
    let listing = json!([{
        "name": "wf", "version": "1.0.0", "source": "user", "path": "wf",
        "description": "work an issue",
        "inputs": [{
            "name": "ticket", "description": "t", "type": "string",
            "required": false, "default": "t", "validate": null
        }]
    }]);
    world.stub(
        "refusing-runtime",
        &format!(
            r#"#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >> '{log}'
case "$1" in
  templates) cat <<'LISTING'
{listing}
LISTING
    ;;
  instantiate) cat '{refusal}' >&2; exit 1 ;;
  *) exit 0 ;;
esac
"#,
            log = world.path().join("runtime.log").display(),
            refusal = refusal.display(),
        ),
    );
    world.configure(json!({
        "actions": [{
            "id": "implement", "icon": "*", "description": "work this issue",
            "workflow": "wf", "inputs": {}
        }],
        "work": {"runner": "refusing-runtime"},
        "projects": {PROJECT: {"providers": [{
            "provider": "custom-status", "format": "answer", "command": "status-reporter"
        }]}}
    }));
    world.ephor().args(["refresh", PROJECT]).assert().success();
    world
}

/// `ephor work lay implement --item <matter>`, refused by the runner: the
/// `ERROR:` line it printed.
fn refused_line(world: &World) -> String {
    let output = world
        .ephor()
        .current_dir(world.path())
        .args(["work", "lay", "implement", "--item", ITEM])
        .output()
        .expect("work lay runs");
    let log = std::fs::read_to_string(world.path().join("runtime.log")).unwrap_or_default();
    assert!(
        log.lines().any(|line| line.starts_with("instantiate ")),
        "ephor never asked the runner to instantiate:\n{log}"
    );
    assert!(
        !output.status.success(),
        "work lay exits non-zero when the runner refuses"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    stderr
        .lines()
        .find(|line| line.starts_with("ERROR:"))
        .unwrap_or_else(|| panic!("no ERROR: line in what work lay printed:\n{stderr}"))
        .to_string()
}

/// The report's heading and place come first; the line ephor prints carries
/// the problem after them.
#[test]
fn a_refused_lay_names_the_runners_first_problem() {
    let world = refusing(REPORT);
    let line = refused_line(&world);
    assert!(
        line.contains("has invalid state"),
        "the refusal ephor prints must carry the runner's first problem:\n{line}"
    );
}

/// Two warnings ahead of the report do not take the refusal's place on the
/// line.
#[test]
fn warnings_ahead_of_a_refused_lay_do_not_hide_its_cause() {
    let world = refusing(&format!("{WARNINGS}{REPORT}"));
    let line = refused_line(&world);
    assert!(
        line.contains("has invalid state"),
        "the refusal ephor prints must carry the runner's first problem past its warnings:\n{line}"
    );
}

/// A warning the runner wrapped onto an indented line does not lead the
/// refusal it was printed ahead of: the line ephor prints opens with the cause,
/// and the warning's continuation — about another plan — is not on it.
#[test]
#[ignore = "red until #284: a wrapped warning's indented continuation leads the refused lay's cause; implement removes this"]
fn a_wrapped_warning_ahead_of_a_refused_lay_does_not_lead_its_cause() {
    let world = refusing(WRAPPED_WARNING_AHEAD_OF_A_REFUSAL);
    let line = refused_line(&world);
    assert!(
        line.contains("refused: transition limit reached for Task plan.3: 12 of 12 edges spent"),
        "the refusal ephor prints must open with the runner's cause:\n{line}"
    );
    assert!(
        !line.contains("counted against 'plan.1'"),
        "nothing of the warning's continuation is read as the refusal:\n{line}"
    );
}
