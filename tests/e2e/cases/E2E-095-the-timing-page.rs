//! E2E-095-the-timing-page: `ephor tui` on a real 80 by 24 terminal. `T`
//! opens the Timing page from Waiting and from the overview, under the header
//! `ephor timing` prints and with its rows under their groups, and `T` or
//! `esc` closes it back to where it opened (§FS-022-deadlines.8,
//! §FS-022-deadlines.8.1). `D` asks for the deadline of the row's matter,
//! opened holding what is in force; a line that does not read is kept and
//! said, a time sets the reader's word and `clear` takes it back, each
//! answered on the status line, and the line sent as it opened changes
//! nothing (§FS-022-deadlines.8.2). Python's pty and pyte
//! are the test-only scaffold; the ephor binary is the real path under test.

#[path = "../support.rs"]
mod support;

use chrono::{TimeDelta, Utc};
use serde_json::json;

use support::*;

const REPORTER: &str = r#"#!/usr/bin/env bash
set -euo pipefail
cp "$HOME/status-answer.json" "$EPHOR_ANSWER"
"#;

/// One project whose source states two deadlines: a hard one that passed two
/// and a half days ago, and a soft one five and a half days ahead, over which
/// the reader set one five days ahead on a matter whose title is longer than
/// an 80-column row has room for. The instants are written as now ± (N units
/// + half a unit), so the row's rounding is the same whenever the case runs.
fn world() -> World {
    let world = World::new();
    world.stub("status-reporter", REPORTER);
    world.configure(json!({ "projects": { PROJECT: { "providers": [{
        "provider": "custom-status", "command": "status-reporter", "format": "answer"
    }] } } }));
    let now = Utc::now();
    let matter = |key: &str, title: &str, data: serde_json::Value| {
        json!({ "key": key, "kind": "status", "title": title, "state": "waiting",
                "terminal": false, "time": (now - TimeDelta::days(4)).to_rfc3339(),
                "data": data })
    };
    let answer = json!({ "v": 1, "matters": [
        matter("notes:1", "Ship the notes",
               json!({ "hard_deadline": (now - TimeDelta::hours(60)).to_rfc3339() })),
        matter("front:2", "Read front matter as a declaration in every reader",
               json!({ "soft_deadline": (now + TimeDelta::hours(132)).to_rfc3339() })),
    ] });
    std::fs::write(
        world.path().join("status-answer.json"),
        serde_json::to_string(&answer).expect("the answer serializes"),
    )
    .expect("write the answer");
    world.ephor().args(["refresh", PROJECT]).assert().success();
    world
        .ephor()
        .args(["deadline", "front:2", "--soft", "5d"])
        .assert()
        .success();
    world
}

/// Drive `ephor tui` through `steps` on an 80 by 24 terminal and return each
/// step's screen by name, with the driver's exit status.
#[cfg(unix)]
fn drive(world: &World, steps: serde_json::Value) -> (Vec<(String, String)>, Option<i32>) {
    let ephor = world.ephor_raw();
    let mut driver = std::process::Command::new("python3");
    // The removals too, so the `ephor` the driver starts inherits no `GIT_*`
    // (§REQ-003-test-isolation.3.3).
    for (key, value) in ephor.get_envs() {
        match value {
            Some(value) => driver.env(key, value),
            None => driver.env_remove(key),
        };
    }
    let output = driver
        .args(["-u", "-c", include_str!("../monitors_screen.py")])
        .arg(ephor.get_program())
        .args(["80", "24"])
        .arg(steps.to_string())
        .output()
        .expect("Python 3 runs the terminal scenario");
    let printed = String::from_utf8_lossy(&output.stdout);
    let screens = printed
        .split("=== ")
        .filter(|part| !part.is_empty())
        .map(|part| {
            let (name, screen) = part.split_once('\n').unwrap_or((part, ""));
            (name.to_string(), screen.to_string())
        })
        .collect();
    assert!(
        output.status.code() == Some(0),
        "the terminal scenario ended with {:?}:\n{printed}\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    (screens, output.status.code())
}

fn screen<'a>(screens: &'a [(String, String)], name: &str) -> &'a str {
    &screens
        .iter()
        .find(|(each, _)| each == name)
        .unwrap_or_else(|| panic!("no screen {name}: {screens:?}"))
        .1
}

#[cfg(unix)]
#[test]
fn t_opens_the_timing_page_and_d_sets_and_clears_on_an_80_by_24_terminal() {
    let world = world();
    let (screens, status) = drive(
        &world,
        json!([
            ["waiting", "", "T timing"],
            ["timing", "T", "hard deadline passed"],
            ["closed", "T", "ephor — waiting"],
            ["overview", "O", "ephor stream"],
            ["over-overview", "T", "hard deadline passed"],
            ["prompt", "D", "deadline of Ship the notes"],
            [
                "refused",
                "\u{15}hard someday\r",
                "is not a time ephor reads"
            ],
            ["set", "\u{15}hard 5d\r", "set to"],
            ["cleared", "D\u{15}hard clear\r", "cleared;"],
            ["unchanged", "D\r", "nothing changed"],
            ["back", "\u{1b}", "ephor stream"],
            ["quit", "q", null]
        ]),
    );
    assert_eq!(status, Some(0));

    // §FS-022-deadlines.8: Waiting's footer names the key.
    assert!(screen(&screens, "waiting").contains("T timing"));

    // The header the command prints, the groups in order, one row per matter
    // with how long, which, the project, the kind and the title; no id line.
    let timing = screen(&screens, "timing");
    assert!(
        timing.starts_with(" ephor — timing   1 due · 2 with a deadline · near is 3d"),
        "{timing}"
    );
    let at = |needle: &str| {
        timing
            .find(needle)
            .unwrap_or_else(|| panic!("{needle:?} is on the page:\n{timing}"))
    };
    assert!(
        at("hard deadline passed") < at("Ship the notes"),
        "{timing}"
    );
    assert!(at("Ship the notes") < at("ahead"), "{timing}");
    assert!(at("ahead") < at("Read front matter"), "{timing}");
    let row = |title: &str| {
        timing
            .lines()
            .find(|line| line.contains(title))
            .unwrap_or_else(|| panic!("{title}:\n{timing}"))
            .to_string()
    };
    assert!(
        row("Ship the notes").starts_with(" ▸ 2d ago    hard  "),
        "{timing}"
    );
    assert!(
        row("Ship the notes").contains(&format!("{PROJECT}     status  ")),
        "{timing}"
    );
    assert!(
        row("Read front matter").starts_with("   in 5d     soft  "),
        "{timing}"
    );
    // §FS-022-deadlines.6.1: the long title gives way, so whose word it is
    // stays on an 80-column screen.
    assert!(
        row("Read front matter").contains('…')
            && row("Read front matter").trim_end().ends_with("(yours)"),
        "{timing}"
    );
    assert!(
        !timing.contains("notes:1"),
        "the id line is left out:\n{timing}"
    );
    assert!(
        timing.contains("j/k move  enter open  D deadline  r refresh  esc back"),
        "{timing}"
    );
    assert!(
        timing.lines().all(|line| line.chars().count() <= 80),
        "nothing is drawn past the terminal's edge:\n{timing}"
    );

    let closed = screen(&screens, "closed");
    assert!(
        !closed.contains("ephor — timing"),
        "T closes the page:\n{closed}"
    );
    assert!(
        screen(&screens, "over-overview").starts_with(" ephor — timing"),
        "{}",
        screen(&screens, "over-overview")
    );

    // §FS-022-deadlines.8.2: the prompt is titled with the matter, says how a
    // time is written, and opens holding what is in force.
    let prompt = screen(&screens, "prompt");
    assert!(
        prompt.contains("soft|hard <when>   2026-12-10 · 2026-12-10T17:00 · 3d · none · clear"),
        "the whole hint is in the box:\n{prompt}"
    );
    assert!(prompt.contains("hard 20"), "what is in force:\n{prompt}");

    let refused = screen(&screens, "refused");
    assert!(
        refused.contains("'someday' is not a time ephor reads"),
        "{refused}"
    );
    assert!(
        refused.contains("deadline of Ship the notes") && refused.contains("hard someday"),
        "the prompt is open again with the line kept:\n{refused}"
    );

    let set = screen(&screens, "set");
    assert!(
        set.contains("hard deadline of 'Ship the notes' set to "),
        "{set}"
    );
    assert!(
        set.contains(" ephor — timing   0 due · 2 with a deadline"),
        "{set}"
    );
    assert!(!set.contains("hard deadline passed"), "{set}");
    assert!(row_of(set, "Ship the notes").ends_with("(yours)"), "{set}");

    let cleared = screen(&screens, "cleared");
    assert!(
        cleared.contains("your hard deadline of 'Ship the notes' cleared; the source's stands"),
        "{cleared}"
    );
    assert!(cleared.contains("hard deadline passed"), "{cleared}");
    assert!(
        !row_of(cleared, "Ship the notes").ends_with("(yours)"),
        "{cleared}"
    );

    // `D` sent as it opened, holding the source's deadline, changes nothing
    // and makes it no word of the reader's.
    let unchanged = screen(&screens, "unchanged");
    assert!(
        !row_of(unchanged, "Ship the notes").ends_with("(yours)"),
        "{unchanged}"
    );

    let back = screen(&screens, "back");
    assert!(
        !back.contains("ephor — timing"),
        "esc closes the page:\n{back}"
    );
    assert_eq!(screen(&screens, "restored").trim(), "yes");
}

fn row_of(screen: &str, title: &str) -> String {
    screen
        .lines()
        .find(|line| line.contains(title) && !line.contains('\''))
        .unwrap_or_else(|| panic!("{title}:\n{screen}"))
        .trim_end()
        .to_string()
}
