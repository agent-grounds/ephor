//! E2E-090-what-is-due-in-time-order: what is due, in time order. `ephor
//! timing` lists every matter with a deadline in force, from what its source
//! states and what the reader set over the same feed, grouped by where it
//! stands and the earliest first (§FS-022-deadlines.6).
//!
//! A case has no clock of its own, so every instant is written from the moment
//! the case starts and half a unit off the boundary a row rounds to: a hard
//! deadline two and a half days gone says `2d ago`, and one two and a half
//! days ahead `in 3d`, since what is left is rounded up
//! (§FS-022-deadlines.6.1), whether the case takes a second or a minute to get
//! there.

#[path = "../support.rs"]
mod support;

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use predicates::prelude::*;
use serde_json::{json, Value};

use support::*;

/// A project's own status command, answering with what `answer.json` in the
/// world's home holds (§FS-006-project-interface.4).
const REPORTER: &str = r#"#!/usr/bin/env bash
set -euo pipefail
cp "$HOME/answer.json" "$EPHOR_ANSWER"
"#;

const HOUR: i64 = 60;
const DAY: i64 = 24 * HOUR;

/// `minutes` from `now`, as an instant a source or a reader writes.
fn at(now: DateTime<Utc>, minutes: i64) -> String {
    (now + TimeDelta::minutes(minutes)).to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// The time a row says, on the clock of a reader in UTC.
fn on_clock(instant: &str) -> String {
    instant
        .parse::<DateTime<Utc>>()
        .unwrap()
        .format("%b %-d %H:%M")
        .to_string()
}

/// One matter of the project's answer; `data` is where a source states its
/// deadlines, under the two reserved keys (§FS-022-deadlines.2.1).
fn matter(key: &str, title: &str, data: Value) -> Value {
    json!({ "key": key, "kind": "status", "title": title, "state": "open", "data": data })
}

fn answer(world: &World, matters: &[Value]) {
    write_json(
        &world.path().join("answer.json"),
        &json!({ "v": 1, "matters": matters }),
    );
}

fn refresh(world: &World) {
    world.ephor().args(["refresh", PROJECT]).assert().success();
}

/// A project that answers with `matters`, refreshed once.
fn site(matters: &[Value]) -> World {
    let world = World::new();
    world.stub("deadline-reporter", REPORTER);
    world.configure(json!({
        "projects": { PROJECT: { "providers": [{
            "provider": "custom-status",
            "command": "deadline-reporter",
            "format": "answer"
        }] } }
    }));
    answer(&world, matters);
    refresh(&world);
    world
}

/// `ephor` on a reader's clock in UTC, so a time said is the time written.
fn ephor(world: &World) -> assert_cmd::Command {
    let mut command = world.ephor();
    command.env("TZ", "UTC");
    command
}

fn set(world: &World, id: &str, which: &str, when: &str) {
    ephor(world)
        .args(["deadline", id, which, when])
        .assert()
        .success();
}

fn timing(world: &World, args: &[&str]) -> std::process::Output {
    ephor(world)
        .arg("timing")
        .args(args)
        .output()
        .expect("`ephor timing` runs")
}

fn text(output: &std::process::Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone()).expect("utf-8")
}

/// The headings and the ids under them, in the order printed: what the order
/// of a reading is, without its columns.
fn order(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| {
            let heading = !line.is_empty()
                && !line.starts_with(' ')
                && !line.starts_with("ephor — timing")
                && !line.starts_with("note:");
            heading || line.starts_with("            ")
        })
        .map(|line| line.trim().to_string())
        .collect()
}

/// The row line above `id`'s.
fn row<'a>(text: &'a str, id: &str) -> &'a str {
    let lines: Vec<&str> = text.lines().collect();
    let below = lines
        .iter()
        .position(|line| line.trim() == id && line.starts_with("            "))
        .unwrap_or_else(|| panic!("no row for {id}:\n{text}"));
    lines[below - 1]
}

/// The site every case of this file reads: a matter in each standing, the
/// reader's word over the source's on two of them, one entry whose matter
/// left the feed, a finished matter, one with no deadline at all and one whose
/// source wrote something that is not a time.
struct Reading {
    world: World,
    release_hard: String,
    release_source_hard: String,
    release_soft: String,
    older_hard: String,
}

fn reading() -> Reading {
    let now = Utc::now();
    let release_soft = at(now, -(9 * DAY + 12 * HOUR));
    let release_source_hard = at(now, 20 * DAY + 12 * HOUR);
    let release_hard = at(now, -(2 * DAY + 12 * HOUR));
    let older_hard = at(now, -(4 * DAY + 12 * HOUR));
    let mut matters = vec![
        matter(
            "poll:older",
            "Answer the old review",
            json!({ "hard_deadline": older_hard }),
        ),
        matter(
            "poll:release",
            "Ship the release notes",
            json!({ "soft_deadline": release_soft, "hard_deadline": release_source_hard }),
        ),
        matter(
            "poll:front",
            "Read front matter",
            json!({ "hard_deadline": at(now, 2 * DAY + 12 * HOUR) }),
        ),
        matter(
            "poll:pin",
            "Move the pin",
            json!({
                "soft_deadline": at(now, -(3 * HOUR + 30)),
                "hard_deadline": at(now, 12 * DAY + 12 * HOUR)
            }),
        ),
        matter("poll:count", "Count generated files apart", json!({})),
        matter("poll:quiet", "Nothing is due on this", json!({})),
        matter(
            "poll:vague",
            "A date nobody wrote down",
            json!({ "hard_deadline": "next tuesday" }),
        ),
    ];
    let mut shipped = matter(
        "poll:shipped",
        "Shipped already",
        json!({ "hard_deadline": at(now, -(14 * DAY + 12 * HOUR)) }),
    );
    shipped["terminal"] = json!(true);
    matters.push(shipped);
    let retire = matter("poll:retire", "Retire the old reader", json!({}));

    let mut everything = matters.clone();
    everything.push(retire);
    let world = site(&everything);
    // The reader's word: over the source's hard deadline on one matter, a
    // soft deadline on a matter whose source states none, and a hard deadline
    // on one that is about to leave the feed (§FS-022-deadlines.2.2).
    set(&world, "poll:release", "--hard", &release_hard);
    set(
        &world,
        "poll:count",
        "--soft",
        &at(now, 5 * DAY + 12 * HOUR),
    );
    set(
        &world,
        "poll:retire",
        "--hard",
        &at(now, 9 * DAY + 12 * HOUR),
    );
    answer(&world, &matters);
    refresh(&world);
    Reading {
        world,
        release_hard,
        release_source_hard,
        release_soft,
        older_hard,
    }
}

/// §FS-022-deadlines.6, §FS-022-deadlines.6.1, §FS-022-deadlines.6.4: the
/// header counts what is due and what has a deadline; each group comes under
/// its heading in order, the earliest deciding time first; a row says how
/// long, which deadline, when on the reader's clock, the project, the kind and
/// the title, the other deadline and `(yours)` where the reader's word
/// decides; the id is below it; and what a source wrote that is not a time is
/// noted after the table, on standard output.
#[test]
fn what_is_due_is_grouped_by_where_it_stands_and_in_time_order() {
    let reading = reading();
    let world = &reading.world;
    let said = text(&timing(world, &[]));

    assert_eq!(
        said.lines().next(),
        Some("ephor — timing   4 due · 6 with a deadline · near is 3d"),
        "{said}"
    );
    assert_eq!(
        order(&said),
        [
            "hard deadline passed",
            "poll:older",
            "poll:release",
            "hard deadline near",
            "poll:front",
            "soft deadline passed",
            "poll:pin",
            "ahead",
            "poll:count",
            "not in the feed",
            "poll:retire",
        ],
        "{said}"
    );

    let release = row(&said, "poll:release");
    assert!(
        release.starts_with(&format!(
            "  2d ago    hard  {}",
            on_clock(&reading.release_hard)
        )),
        "{release:?}"
    );
    assert!(
        release.ends_with(&format!(
            "{PROJECT}          status  Ship the release notes  · soft passed 9d ago  (yours)"
        )),
        "{release:?}"
    );
    let older = row(&said, "poll:older");
    assert!(
        older.starts_with(&format!(
            "  4d ago    hard  {}",
            on_clock(&reading.older_hard)
        )),
        "{older:?}"
    );
    assert!(older.ends_with("Answer the old review"), "{older:?}");
    assert!(
        row(&said, "poll:front").starts_with("  in 3d     hard  "),
        "{said}"
    );
    let pin = row(&said, "poll:pin");
    assert!(pin.starts_with("  3h ago    soft  "), "{pin:?}");
    assert!(pin.ends_with("Move the pin  · hard in 13d"), "{pin:?}");
    let count = row(&said, "poll:count");
    assert!(count.starts_with("  in 6d     soft  "), "{count:?}");
    assert!(
        count.ends_with("Count generated files apart  (yours)"),
        "{count:?}"
    );
    let retire = row(&said, "poll:retire");
    assert!(retire.starts_with("  in 10d    hard  "), "{retire:?}");
    assert!(
        retire.ends_with("Retire the old reader  (yours)"),
        "{retire:?}"
    );

    // Neither a finished matter nor one with no deadline is listed, and a
    // value that is not a time is a note rather than a row.
    for absent in ["poll:shipped", "poll:quiet", "Nothing is due on this"] {
        assert!(!said.contains(absent), "{absent} is listed:\n{said}");
    }
    assert!(
        said.ends_with(
            "\nnote: poll:vague states a hard deadline ephor cannot read: 'next tuesday'\n"
        ),
        "{said}"
    );
}

/// §FS-022-deadlines.6, §FS-011-command-line.7: `--json` is the same reading,
/// in the published `timing` shape, and carries what the source says beside
/// the reader's word that stands over it (§FS-022-deadlines.6.1).
#[test]
fn the_machine_form_is_the_same_reading_in_its_published_shape() {
    let reading = reading();
    let world = &reading.world;
    let printed = shaped("timing", &timing(world, &["--json"]));

    assert_eq!(
        printed["counts"],
        json!({ "hard_passed": 2, "hard_near": 1, "soft_passed": 1, "ahead": 1 })
    );
    assert_eq!(printed["near"], "3d");
    let rows = printed["rows"].as_array().expect("rows");
    let ids: Vec<&str> = rows.iter().map(|row| row["id"].as_str().unwrap()).collect();
    assert_eq!(
        ids,
        [
            "poll:older",
            "poll:release",
            "poll:front",
            "poll:pin",
            "poll:count",
            "poll:retire"
        ]
    );
    let release = &rows[1];
    assert_eq!(release["group"], "hard-passed");
    assert_eq!(release["deciding"], "hard");
    assert_eq!(release["at"], json!(reading.release_hard));
    assert_eq!(
        release["hard"],
        json!({ "at": reading.release_hard, "by": "reader" })
    );
    assert_eq!(
        release["soft"],
        json!({ "at": reading.release_soft, "by": "source" })
    );
    assert_eq!(
        release["source"],
        json!({ "hard": reading.release_source_hard })
    );
    assert_eq!(release["left"], "2d ago");
    assert!(release["left_seconds"].as_i64().unwrap() < -2 * 86_400);
    assert_eq!(release["in_feed"], true);
    assert_eq!(release["project"], PROJECT);
    assert_eq!(release["kind"], "status");
    assert_eq!(rows[5]["group"], "not-in-feed");
    assert_eq!(rows[5]["in_feed"], false);
    assert_eq!(rows[5]["title"], "Retire the old reader");
    assert_eq!(
        printed["unreadable"],
        json!([{ "id": "poll:vague", "project": PROJECT, "which": "hard", "said": "next tuesday" }])
    );
}

/// §FS-022-deadlines.6.3: `--check` exits `4` where a hard deadline is near
/// or passed, whether or not the reader put the crossing away
/// (§FS-022-deadlines.4.3), and `0` where nothing is; it prints the reading
/// all the same.
#[test]
fn check_answers_four_while_a_hard_deadline_presses() {
    let reading = reading();
    let world = &reading.world;
    let checked = timing(world, &["--check"]);
    assert_eq!(checked.status.code(), Some(4));
    assert!(String::from_utf8_lossy(&checked.stdout).contains("hard deadline passed"));
    assert_eq!(timing(world, &["--check", "--json"]).status.code(), Some(4));

    ephor(world).args(["mark-read", "--all"]).assert().success();
    assert_eq!(timing(world, &["--check"]).status.code(), Some(4));

    // A soft deadline passed and one ahead are due, not pressing.
    let now = Utc::now();
    let calm = site(&[
        matter(
            "poll:pin",
            "Move the pin",
            json!({ "soft_deadline": at(now, -(3 * HOUR + 30)) }),
        ),
        matter(
            "poll:count",
            "Count generated files apart",
            json!({ "hard_deadline": at(now, 5 * DAY + 12 * HOUR) }),
        ),
    ]);
    let checked = timing(&calm, &["--check"]);
    assert_eq!(checked.status.code(), Some(0));
    assert!(text(&checked).starts_with("ephor — timing   1 due · 2 with a deadline · near is 3d\n"));

    // And where nothing has a deadline, one sentence, and nothing presses.
    let quiet = site(&[matter("poll:quiet", "Nothing is due on this", json!({}))]);
    let checked = timing(&quiet, &["--check"]);
    assert_eq!(checked.status.code(), Some(0));
    assert_eq!(
        text(&checked),
        "ephor — timing   no matter has a deadline\n"
    );
}

/// §FS-022-deadlines.6.2: `--all` adds what has ended, a finished matter that
/// carries a deadline, and changes nothing else.
#[test]
fn all_adds_what_has_ended_and_nothing_else() {
    let reading = reading();
    let world = &reading.world;
    let without = text(&timing(world, &[]));
    let with = text(&timing(world, &["--all"]));

    assert_eq!(without.lines().next(), with.lines().next());
    let mut expected = order(&without);
    expected.extend(["ended".to_string(), "poll:shipped".to_string()]);
    assert_eq!(order(&with), expected, "{with}");
    let shipped = row(&with, "poll:shipped");
    assert!(shipped.starts_with("  14d ago   hard  "), "{shipped:?}");
    assert!(shipped.ends_with("Shipped already"), "{shipped:?}");

    let printed = shaped("timing", &timing(world, &["--all", "--json"]));
    let last = printed["rows"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(last["id"], "poll:shipped");
    assert_eq!(last["group"], "ended");
    assert_eq!(
        printed["counts"],
        json!({ "hard_passed": 2, "hard_near": 1, "soft_passed": 1, "ahead": 1 })
    );
}

/// §FS-022-deadlines.6, §FS-011-command-line.14: a reading of the cache and
/// the reader's deadlines writes neither, honours the project it is given and
/// refuses one nobody watches.
#[test]
fn a_reading_writes_nothing_and_honours_its_scope() {
    let reading = reading();
    let world = &reading.world;
    let feed = world.read(&format!("state/ephor/feed/{PROJECT}.json"));
    let kept = world.read("data/ephor/deadlines.json");

    let everywhere = text(&timing(world, &[]));
    assert_eq!(text(&timing(world, &[PROJECT])), everywhere);
    assert_eq!(
        world.read(&format!("state/ephor/feed/{PROJECT}.json")),
        feed
    );
    assert_eq!(world.read("data/ephor/deadlines.json"), kept);

    ephor(world)
        .args(["timing", "nonesuch"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("nonesuch"));
}
