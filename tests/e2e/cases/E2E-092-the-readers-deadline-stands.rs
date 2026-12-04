//! E2E-092-the-readers-deadline-stands: the reader's deadline stands over the
//! source's, deadline by deadline. `ephor deadline` sets one, sets the
//! source's aside until it says another time, and takes the reader's word
//! back; it reads every way of writing a time, refuses what it cannot do in
//! one sentence, and keeps what it was told where deleting the state directory
//! cannot reach it (§FS-022-deadlines.2).
//!
//! A case has no clock of its own, so every instant is written from the moment
//! the case starts and half a unit off the boundary a sentence rounds to: up
//! while it is ahead, down once it passed (§FS-022-deadlines.6.1).

#[path = "../support.rs"]
mod support;

use chrono::{DateTime, SecondsFormat, TimeDelta, Timelike, Utc};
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

/// What `ephor deadline` refuses a time it cannot read with
/// (§FS-022-deadlines.7.1).
const NOT_A_TIME: &str = "'next tuesday' is not a time ephor reads: write a date (2026-12-10), \
     a date and time (2026-12-10T17:00), an instant with its offset, a length from now (3d, \
     12h, 2w), none or clear";

fn at(now: DateTime<Utc>, minutes: i64) -> String {
    (now + TimeDelta::minutes(minutes)).to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// The time a sentence says, on the clock of a reader in UTC.
fn on_clock(instant: &str) -> String {
    instant
        .parse::<DateTime<Utc>>()
        .unwrap()
        .format("%b %-d %H:%M")
        .to_string()
}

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

/// What `ephor deadline <id> <flags>` answers, and that it answered.
fn says(world: &World, id: &str, flags: &[&str]) -> String {
    let output = ephor(world)
        .args(["deadline", id])
        .args(flags)
        .output()
        .expect("`ephor deadline` runs");
    assert!(
        output.status.success(),
        "`ephor deadline {id} {}` was refused: {}",
        flags.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("utf-8")
        .trim_end()
        .to_string()
}

/// One row of the timing reading, or None where the matter is not listed.
fn listed(world: &World, id: &str) -> Option<Value> {
    let output = ephor(world)
        .args(["timing", "--json"])
        .output()
        .expect("`ephor timing` runs");
    shaped("timing", &output)["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .find(|row| row["id"] == id)
        .cloned()
}

const RELEASE: &str = "poll:release";
const PIN: &str = "poll:pin";
const SHIPPED: &str = "poll:shipped";

/// A matter whose source states a hard deadline, one whose source states
/// none, and a finished one.
fn three(now: DateTime<Utc>, release_hard: &str) -> Vec<Value> {
    let mut shipped = matter(
        SHIPPED,
        "Shipped already",
        json!({ "hard_deadline": at(now, -(3 * DAY + 12 * HOUR)) }),
    );
    shipped["terminal"] = json!(true);
    vec![
        matter(
            RELEASE,
            "Ship the release notes",
            json!({ "hard_deadline": release_hard }),
        ),
        matter(PIN, "Move the pin", json!({})),
        shipped,
    ]
}

/// §FS-022-deadlines.2.3, §FS-022-deadlines.2.4, §FS-022-deadlines.7.2: a
/// time the reader sets stands over the source's and the answer says what the
/// source says; `none` sets the source's aside until it states another time;
/// `clear` takes the reader's word back and the source's stands again.
#[test]
fn the_readers_word_stands_is_set_aside_and_is_taken_back() {
    let now = Utc::now();
    let stated = at(now, 16 * DAY + 12 * HOUR);
    let world = site(&three(now, &stated));
    let source = listed(&world, RELEASE).expect("the source's deadline is listed");
    assert_eq!(source["hard"], json!({ "at": stated, "by": "source" }));

    let mine = at(now, 6 * DAY + 12 * HOUR);
    assert_eq!(
        says(&world, RELEASE, &["--hard", &mine]),
        format!(
            "hard deadline of 'Ship the release notes' set to {} (in 7d); the source says {}",
            on_clock(&mine),
            on_clock(&stated)
        )
    );
    let row = listed(&world, RELEASE).expect("listed");
    assert_eq!(row["hard"], json!({ "at": mine, "by": "reader" }));
    assert_eq!(row["source"], json!({ "hard": stated }));

    // `none`: the source's time is set aside, and nothing is in force.
    assert_eq!(
        says(&world, RELEASE, &["--hard", "none"]),
        format!(
            "hard deadline of 'Ship the release notes' set aside; the source says {}, and will \
             be heard again if it says another time",
            on_clock(&stated)
        )
    );
    assert_eq!(listed(&world, RELEASE), None);
    // …and it is listed after the rows as set aside, by the source's time, so
    // it can be found and taken back (§FS-022-deadlines.6.5).
    let output = ephor(&world)
        .args(["timing", "--json"])
        .output()
        .expect("`ephor timing` runs");
    let aside = shaped("timing", &output)["set_aside"][0].clone();
    assert_eq!(
        (
            aside["id"].as_str(),
            aside["which"].as_str(),
            aside["at"].as_str()
        ),
        (Some(RELEASE), Some("hard"), Some(stated.as_str()))
    );
    // Saying the same time again changes nothing…
    refresh(&world);
    assert_eq!(listed(&world, RELEASE), None);
    // …and saying another is heard.
    let moved = at(now, 18 * DAY + 12 * HOUR);
    answer(&world, &three(now, &moved));
    refresh(&world);
    let row = listed(&world, RELEASE).expect("the source's new time is heard");
    assert_eq!(row["hard"], json!({ "at": moved, "by": "source" }));

    // The machine form is an outcome.
    let output = ephor(&world)
        .args(["deadline", RELEASE, "--hard", "3d", "--json"])
        .output()
        .expect("runs");
    let outcome = shaped("outcome", &output);
    assert_eq!(outcome["ok"], true);
    let said = outcome["says"].as_str().unwrap();
    assert!(
        said.starts_with("hard deadline of 'Ship the release notes' set to ")
            && said.ends_with(&format!("(in 3d); the source says {}", on_clock(&moved))),
        "{said}"
    );

    assert_eq!(
        says(&world, RELEASE, &["--hard", "clear"]),
        format!(
            "your hard deadline of 'Ship the release notes' cleared; the source's stands: {}",
            on_clock(&moved)
        )
    );
    assert_eq!(
        listed(&world, RELEASE).expect("listed")["hard"],
        json!({ "at": moved, "by": "source" })
    );

    // Both at once, soft first; and a soft deadline after the hard one is
    // taken and said.
    let both = says(&world, RELEASE, &["--soft", "30d", "--hard", "clear"]);
    assert!(
        both.starts_with("soft deadline of 'Ship the release notes' set to ")
            && both.contains("(in 30d); your hard deadline of 'Ship the release notes' cleared")
            && both.ends_with("; the soft deadline is after the hard one"),
        "{both}"
    );

    // Where the source states nothing, `none` clears the reader's own word,
    // and `clear` says there is none left.
    assert_eq!(
        says(&world, PIN, &["--soft", "none"]),
        "the source states no soft deadline for 'Move the pin'; there was nothing to clear"
    );
    says(&world, PIN, &["--soft", "1d"]);
    assert_eq!(
        says(&world, PIN, &["--soft", "none"]),
        "the source states no soft deadline for 'Move the pin'; yours was cleared"
    );
    says(&world, PIN, &["--hard", "1d"]);
    assert_eq!(
        says(&world, PIN, &["--hard", "clear"]),
        "your hard deadline of 'Move the pin' cleared; it has none now"
    );
    assert_eq!(listed(&world, PIN), None);
}

/// §FS-022-deadlines.7.1: a date, a date and time on the reader's clock, an
/// instant with its offset and a length from now are all read; a time already
/// past is taken and said as past; anything else is refused in one sentence.
#[test]
fn every_way_of_writing_a_time_is_read() {
    let now = Utc::now();
    let world = site(&three(now, &at(now, 16 * DAY + 12 * HOUR)));
    let soft = |when: &str| says(&world, PIN, &["--soft", when]);
    let set_to = |when: String, left: &str| {
        format!("soft deadline of 'Move the pin' set to {when} ({left})")
    };

    // A date is the end of that day on the reader's clock.
    let day = (now + TimeDelta::days(10)).date_naive();
    assert_eq!(
        soft(&day.format("%Y-%m-%d").to_string()),
        set_to(format!("{} 23:59", day.format("%b %-d")), "in 11d")
    );
    assert_eq!(
        listed(&world, PIN).expect("listed")["soft"]["at"],
        format!("{}T23:59:59Z", day.format("%Y-%m-%d"))
    );

    // A date and a time, with or without seconds.
    let then = (now + TimeDelta::minutes(4 * DAY + 12 * HOUR))
        .with_second(0)
        .unwrap()
        .with_nanosecond(0)
        .unwrap();
    let said = set_to(then.format("%b %-d %H:%M").to_string(), "in 5d");
    assert_eq!(soft(&then.format("%Y-%m-%dT%H:%M").to_string()), said);
    assert_eq!(soft(&then.format("%Y-%m-%dT%H:%M:%S").to_string()), said);

    // An instant, with its offset.
    let instant = now + TimeDelta::minutes(2 * DAY + 12 * HOUR);
    let east = instant
        .with_timezone(&chrono::FixedOffset::east_opt(3600).unwrap())
        .to_rfc3339_opts(SecondsFormat::Secs, false);
    assert!(east.ends_with("+01:00"), "{east}");
    let said = set_to(instant.format("%b %-d %H:%M").to_string(), "in 3d");
    assert_eq!(soft(&east), said);
    assert_eq!(
        soft(&instant.to_rfc3339_opts(SecondsFormat::Secs, true)),
        said
    );

    // A length from now.
    for (length, left) in [
        ("3d", "in 3d"),
        ("+3d", "in 3d"),
        ("12h", "in 12h"),
        ("2w", "in 14d"),
        ("90m", "in 2h"),
    ] {
        let said = soft(length);
        assert!(
            said.starts_with("soft deadline of 'Move the pin' set to ")
                && said.ends_with(&format!("({left})")),
            "{length}: {said}"
        );
    }

    // A time already past is taken, and said as past.
    let past = at(now, -(2 * DAY + 12 * HOUR));
    assert_eq!(soft(&past), set_to(on_clock(&past), "2d ago"));

    // Anything else is refused, and nothing is written.
    let kept = world.read("data/ephor/deadlines.json");
    ephor(&world)
        .args(["deadline", PIN, "--soft", "next tuesday"])
        .assert()
        .failure()
        .stderr(predicate::str::contains(NOT_A_TIME));
    assert_eq!(world.read("data/ephor/deadlines.json"), kept);
    // And one of the two is always given.
    ephor(&world)
        .args(["deadline", PIN])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("--soft"));
}

/// §FS-022-deadlines.7.1: on a clock that changes its offset, a time is read
/// as the clock shows it at the very edge of the change: the hour after the
/// repeated one is not read an hour early, the first minute the clock skips
/// is refused as the rest of the gap is, and the repeated hour takes the
/// earlier. A text chrono alone would read, but that is not written as a time,
/// is refused, and a length with a sign more than one `+` too.
#[test]
fn a_time_is_read_as_the_clock_shows_it_and_only_as_a_time_is_written() {
    let now = Utc::now();
    let world = site(&three(now, &at(now, 16 * DAY + 12 * HOUR)));
    let berlin = |when: &str| {
        world
            .ephor()
            .env("TZ", "Europe/Berlin")
            .args(["deadline", PIN, "--soft", when])
            .output()
            .expect("`ephor deadline` runs")
    };
    for (typed, instant) in [
        ("2027-10-31T03:00", "2027-10-31T02:00:00Z"),
        ("2027-10-31T02:30", "2027-10-31T00:30:00Z"),
        ("2027-03-28T03:00", "2027-03-28T01:00:00Z"),
    ] {
        let output = berlin(typed);
        assert!(
            output.status.success(),
            "{typed}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            listed(&world, PIN).expect("listed")["soft"]["at"],
            instant,
            "{typed}"
        );
    }
    let skipped = berlin("2027-03-28T02:00");
    assert!(
        String::from_utf8_lossy(&skipped.stderr).contains(
            "'2027-03-28T02:00' is not a time ephor reads: the clock here skips 02:00 on 2027-03-28"
        ),
        "{}",
        String::from_utf8_lossy(&skipped.stderr)
    );

    let kept = world.read("data/ephor/deadlines.json");
    for typed in [
        "26-12-10",
        "2026-1-5",
        "2026-12-10T7:5",
        "2026-12-10T23:59:60",
        "+10000-01-01",
        "3000000d",
        "++3d",
        "-3d",
    ] {
        ephor(&world)
            .args(["deadline", PIN, "--hard", typed])
            .assert()
            .failure()
            .stderr(predicate::str::contains(format!(
                "'{typed}' is not a time ephor reads: write a date (2026-12-10)"
            )));
    }
    assert_eq!(world.read("data/ephor/deadlines.json"), kept);
}

/// §FS-022-deadlines.7.2: an id that names nothing is an error; a finished
/// matter and one no longer in the feed refuse everything but `clear`, as an
/// answer that did not succeed.
#[test]
fn what_cannot_be_done_is_refused_in_one_sentence() {
    let now = Utc::now();
    let release = at(now, 16 * DAY + 12 * HOUR);
    let world = site(&three(now, &release));

    ephor(&world)
        .args(["deadline", "poll:nothing", "--hard", "3d"])
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "no matter 'poll:nothing' in the feed, and no deadline kept for it",
        ));

    ephor(&world)
        .args(["deadline", SHIPPED, "--hard", "3d"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "'Shipped already' is finished, and a finished matter has no deadline",
        ));
    let output = ephor(&world)
        .args(["deadline", SHIPPED, "--hard", "3d", "--json"])
        .output()
        .expect("runs");
    assert_eq!(output.status.code(), Some(1));
    let outcome = shaped("outcome", &output);
    assert_eq!(outcome["ok"], false);

    // A matter that left the feed keeps its entry, which only `clear` changes
    // (§FS-022-deadlines.5.3).
    says(&world, PIN, &["--hard", "5d"]);
    let mut gone = three(now, &release);
    gone.retain(|matter| matter["key"] != PIN);
    answer(&world, &gone);
    refresh(&world);
    assert_eq!(listed(&world, PIN).expect("listed")["group"], "not-in-feed");
    ephor(&world)
        .args(["deadline", PIN, "--hard", "3d"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "'Move the pin' is not in the feed; its deadline can only be cleared",
        ));
    assert_eq!(
        says(&world, PIN, &["--hard", "clear"]),
        "your hard deadline of 'Move the pin' cleared; it has none now"
    );
    assert_eq!(listed(&world, PIN), None);
}

/// §FS-022-deadlines.7, §FS-022-deadlines.7.2: where two projects report a
/// matter under one id, `ephor deadline` refuses it, naming both and how to
/// choose, and writes nothing; `--project` chooses, and sets that project's
/// deadline alone; a project that reports no such matter is refused by name.
#[test]
fn an_id_two_projects_report_is_refused_until_project_names_one() {
    let now = Utc::now();
    let release = at(now, 16 * DAY + 12 * HOUR);
    let world = World::new();
    world.stub("deadline-reporter", REPORTER);
    let mut registry = world.registry_doc();
    let mut other = registry["projects"][0].clone();
    other["id"] = json!("other");
    other["display_name"] = json!("Other");
    registry["projects"].as_array_mut().unwrap().push(other);
    write_json(&world.registry_path(), &registry);
    let reporter = json!({
        "provider": "custom-status",
        "command": "deadline-reporter",
        "format": "answer"
    });
    world.configure(json!({
        "projects": {
            PROJECT: { "providers": [reporter.clone()] },
            "other": { "providers": [reporter] }
        }
    }));
    answer(&world, &three(now, &release));
    world.ephor().args(["refresh"]).assert().success();

    ephor(&world)
        .args(["deadline", RELEASE, "--hard", "3d"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(format!(
            "'{RELEASE}' names a matter in {PROJECT} and in other; \
             say which with --project {PROJECT} or --project other"
        )));
    assert!(
        !world.path().join("data/ephor/deadlines.json").exists(),
        "nothing is written"
    );

    let said = says(&world, RELEASE, &["--project", "other", "--hard", "3d"]);
    assert!(
        said.starts_with("hard deadline of 'Ship the release notes' set to "),
        "{said}"
    );
    let output = ephor(&world)
        .args(["timing", "--json"])
        .output()
        .expect("`ephor timing` runs");
    let rows: Vec<Value> = shaped("timing", &output)["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .filter(|row| row["id"] == RELEASE)
        .cloned()
        .collect();
    let by: Vec<(&str, &str)> = rows
        .iter()
        .map(|row| {
            (
                row["project"].as_str().unwrap(),
                row["hard"]["by"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(by, [("other", "reader"), (PROJECT, "source")], "{rows:#?}");

    ephor(&world)
        .args(["deadline", RELEASE, "--project", "nonesuch", "--hard", "3d"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(format!(
            "no matter '{RELEASE}' in the feed of nonesuch, and no deadline kept for it"
        )));
}

/// §FS-022-deadlines.5.1: the reader's deadlines are kept in the data
/// directory, so deleting the state directory, which is promised safe, loses
/// none of them.
#[test]
fn the_readers_deadline_outlives_the_state_directory() {
    let now = Utc::now();
    let world = site(&three(now, &at(now, 16 * DAY + 12 * HOUR)));
    let mine = at(now, 4 * DAY + 12 * HOUR);
    says(&world, PIN, &["--soft", &mine]);

    std::fs::remove_dir_all(world.path().join("state")).expect("delete the state directory");
    refresh(&world);
    let row = listed(&world, PIN).expect("the reader's deadline is still listed");
    assert_eq!(row["soft"], json!({ "at": mine, "by": "reader" }));
    assert_eq!(row["in_feed"], true);
}

/// §FS-022-deadlines.5.4: a store that does not read, or that a newer ephor
/// wrote, stops every reading with one sentence naming the file, and is never
/// rewritten; a refresh does not read it and goes on, and neither does the
/// lookup of a gate, which needs no deadline.
#[test]
fn a_store_that_does_not_read_stops_a_reading_and_not_a_refresh() {
    let now = Utc::now();
    let world = site(&three(now, &at(now, 16 * DAY + 12 * HOUR)));
    let store = world.path().join("data/ephor/deadlines.json");
    std::fs::create_dir_all(store.parent().unwrap()).unwrap();

    for (written, why) in [
        ("{ not json", None),
        (
            r#"{"version": 99, "matters": {}}"#,
            Some("it says version 99, and this ephor reads version 1"),
        ),
    ] {
        std::fs::write(&store, written).unwrap();
        let refused = format!("Cannot read the deadlines kept at {}: ", store.display());
        for reading in [
            vec!["timing"],
            vec!["feed"],
            vec!["status", "--cached"],
            vec!["deadline", PIN, "--soft", "3d"],
        ] {
            let output = ephor(&world).args(&reading).output().expect("runs");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(
                !output.status.success()
                    && stderr.contains(&refused)
                    && stderr.contains("Nothing was changed; repair or move the file.")
                    && why.is_none_or(|why| stderr.contains(why)),
                "`ephor {}` read past a store that does not read:\n{stderr}",
                reading.join(" ")
            );
        }
        // A gate is asked about without the reader's deadlines, so the
        // matter is still found and answered about.
        for asking in ["failures", "restart"] {
            let output = ephor(&world)
                .args([asking, "--item", RELEASE])
                .output()
                .expect("runs");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(
                stderr
                    .contains("'poll:release' does not name a repository and a number or a branch"),
                "`ephor {asking} --item` did not find the matter:\n{stderr}"
            );
        }
        refresh(&world);
        assert_eq!(std::fs::read_to_string(&store).unwrap(), written);
    }
}
