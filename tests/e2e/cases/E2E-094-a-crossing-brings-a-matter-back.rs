//! E2E-094-a-crossing-brings-a-matter-back: what a crossing does. A matter
//! the reader has read comes back unread when one of its deadlines passes,
//! and says why; marking it read puts that crossing away until the next one; a
//! hard deadline that passed reads as waiting; and none of it is movement, so
//! no work reopens and the feed keeps its order (§FS-022-deadlines.4).
//!
//! A case has no clock of its own, so a crossing is made by setting a time
//! that has already passed, half a unit off the boundary a row rounds to.

#[path = "../support.rs"]
mod support;

use std::fs;

use chrono::{SecondsFormat, TimeDelta, Utc};
use predicates::prelude::*;
use serde_json::{json, Value};

use support::*;

/// A project's own status command, answering with what `answer.json` in the
/// world's home holds (§FS-006-project-interface.4).
const REPORTER: &str = r#"#!/usr/bin/env bash
set -euo pipefail
cp "$HOME/answer.json" "$EPHOR_ANSWER"
"#;

/// A runtime that starts a run and leaves it running, so the work a recipe
/// lays stays open for `work sync` to judge.
const POLLING_RUNTIME: &str = r#"#!/usr/bin/env bash
set -euo pipefail
case "$*" in
  *--help*) printf '%s\n' 'Usage: rhei run [--headless]' ;;
  *--headless*) printf '%s\n' '{"id":"polling-run","pid":1,"status":"running","exit_code":null}' ;;
  *) printf 'unexpected polling runtime arguments: %s\n' "$*" >&2; exit 2 ;;
esac
"#;

const HOUR: i64 = 60;
const PIN: &str = "poll:pin";
const COUNT: &str = "poll:count";
/// When the source last saw each matter move, the same on every answer: what
/// moved, if anything, is then only ever what a deadline did.
const ACTIVITY: &str = "2026-09-01T00:00:00Z";

fn at(minutes: i64) -> String {
    (Utc::now() + TimeDelta::minutes(minutes)).to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn matter(key: &str, title: &str) -> Value {
    json!({
        "key": key, "kind": "status", "title": title, "state": "open",
        "terminal": false, "time": ACTIVITY, "data": {}
    })
}

/// Two matters with no deadline, read, and a recipe's work laid about them
/// before anything crosses.
fn site() -> World {
    let world = World::new();
    world.stub("deadline-reporter", REPORTER);
    world.stub("rhei", POLLING_RUNTIME);
    world.configure(json!({
        "projects": { PROJECT: { "providers": [{
            "provider": "custom-status",
            "command": "deadline-reporter",
            "format": "answer"
        }] } },
        "work": {
            "runner": "rhei",
            "recipes": [{
                "id": "poll-status",
                "icon": "poll",
                "description": "poll the status",
                "state": "fix",
                "needs_checkout": false,
                "autorun": true,
                "when": { "kinds": ["status"], "sources": ["custom-status"] },
                "brief": "Poll {title}."
            }]
        }
    }));
    write_json(
        &world.path().join("answer.json"),
        &json!({ "v": 1, "matters": [matter(PIN, "Move the pin"), matter(COUNT, "Count generated files apart")] }),
    );
    world.ephor().args(["refresh", PROJECT]).assert().success();
    world
        .ephor()
        .args(["work", "dispatch", "--project", PROJECT])
        .assert()
        .success();
    world
        .ephor()
        .args(["mark-read", "--all"])
        .assert()
        .success();
    world
}

fn set(world: &World, id: &str, which: &str, when: &str) {
    world
        .ephor()
        .args(["deadline", id, which, when])
        .assert()
        .success();
}

/// What `ephor feed --unread` lists.
fn unread(world: &World) -> String {
    let output = world
        .ephor()
        .args(["feed", "--unread"])
        .output()
        .expect("`ephor feed` runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("utf-8")
}

/// Why the overview would say `id` is back, read through the library from
/// what the commands left on disk: the cache, the reader's deadlines and what
/// the reader has read (§FS-007-matters.5).
fn back(world: &World, id: &str) -> Option<String> {
    let mut feed: ephor::feed::cache::ProjectFeed =
        serde_json::from_value(world.feed()).expect("the cache reads");
    feed.own =
        ephor::feed::deadline_store::Store::at(world.path().join("data/ephor/deadlines.json"))
            .for_project(PROJECT)
            .expect("the reader's deadlines read");
    let seen: ephor::feed::cache::Seen =
        serde_json::from_str(&world.read("state/ephor/seen.json")).expect("seen.json reads");
    let matter = feed
        .matters()
        .into_iter()
        .find(|matter| matter.key.as_str() == id)
        .unwrap_or_else(|| panic!("no matter {id}"));
    let clock = ephor::deadline::Clock {
        now: Utc::now(),
        near: ephor::deadline::near_default(),
    };
    ephor::feed::cache::back(&seen, &matter, clock)
}

fn check(world: &World) -> Option<i32> {
    world
        .ephor()
        .args(["status", PROJECT, "--cached", "--check"])
        .output()
        .expect("`ephor status` runs")
        .status
        .code()
}

/// The feed's ids and activity times, in the order `ephor feed --json` lists
/// them.
fn order(world: &World) -> Vec<(Value, Value)> {
    let output = world
        .ephor()
        .args(["feed", "--json"])
        .output()
        .expect("`ephor feed` runs");
    json_of(&output)
        .as_array()
        .expect("the feed is a list")
        .iter()
        .map(|item| (item["id"].clone(), item["updated_at"].clone()))
        .collect()
}

/// §FS-022-deadlines.4.1, §FS-022-deadlines.4.3: a read matter whose soft
/// deadline passes is unread again and says why; marking it read puts the
/// crossing away; a deadline moved to another time crosses again.
#[test]
fn a_passed_deadline_brings_a_read_matter_back_until_it_is_put_away() {
    let world = site();
    assert!(unread(&world).contains("No feed items"));
    assert_eq!(back(&world, PIN), None);

    set(&world, PIN, "--soft", &at(-(3 * HOUR + 30)));
    let listed = unread(&world);
    assert!(
        listed.contains("Move the pin  soft deadline passed 3h ago") && listed.contains("  * "),
        "{listed}"
    );
    assert!(!listed.contains("Count generated files apart"), "{listed}");
    assert_eq!(
        back(&world, PIN).as_deref(),
        Some("⟳ the soft deadline passed")
    );

    world
        .ephor()
        .args(["mark-read", "--id", PIN])
        .assert()
        .success();
    assert!(unread(&world).contains("No feed items"));
    assert_eq!(back(&world, PIN), None);

    // Another time is another crossing.
    set(&world, PIN, "--soft", &at(-(HOUR + 30)));
    assert!(unread(&world).contains("Move the pin  soft deadline passed 1h ago"));
    assert_eq!(
        back(&world, PIN).as_deref(),
        Some("⟳ the soft deadline passed")
    );
}

/// §FS-022-deadlines.4.2, §FS-022-deadlines.4.3: a hard deadline that passed
/// reads as waiting — the row says it needs a response and `status --check`
/// exits `4` while it is unread — without becoming a matter that needs a
/// response; put away, `status --check` is `0` again while `timing --check`
/// still answers `4`.
#[test]
fn a_pressing_matter_reads_as_waiting_until_it_is_read() {
    let world = site();
    assert_eq!(check(&world), Some(0));

    // A soft deadline passing is a change, not a wait.
    set(&world, PIN, "--soft", &at(-(3 * HOUR + 30)));
    assert_eq!(check(&world), Some(0));

    set(&world, COUNT, "--hard", &at(-(HOUR + 30)));
    let listed = unread(&world);
    assert!(
        listed.contains("Count generated files apart  hard deadline passed 1h ago")
            && listed.contains("← needs response"),
        "{listed}"
    );
    assert_eq!(
        back(&world, COUNT).as_deref(),
        Some("⟳ the hard deadline passed")
    );
    assert_eq!(check(&world), Some(4));
    assert_eq!(world.matter(COUNT)["needs_response"], false);

    world
        .ephor()
        .args(["mark-read", "--all"])
        .assert()
        .success();
    assert_eq!(check(&world), Some(0));
    world
        .ephor()
        .args(["timing", "--check"])
        .assert()
        .code(4)
        .stdout(predicate::str::contains("Count generated files apart"));
}

/// §FS-019-waiting.3, §FS-022-deadlines.4.3: the Waiting line says how many
/// matters are due, after its first sentence, whether or not the reader put
/// the crossings away, and says nothing of deadlines where none is due.
#[test]
fn the_waiting_line_counts_what_is_due() {
    let world = site();
    let line = |world: &World| {
        let output = world
            .ephor()
            .arg("waiting")
            .output()
            .expect("`ephor waiting` runs");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout)
            .expect("utf-8")
            .lines()
            .find(|line| line.starts_with("overview: "))
            .expect("an overview line")
            .to_string()
    };
    assert!(!line(&world).contains("deadlines"), "{}", line(&world));

    set(&world, PIN, "--soft", &at(-(3 * HOUR + 30)));
    set(&world, COUNT, "--hard", &at(-(HOUR + 30)));
    world
        .ephor()
        .args(["mark-read", "--all"])
        .assert()
        .success();
    assert_eq!(
        line(&world),
        "overview: 2 matters · 0 changed since you looked   deadlines: 2 due"
    );

    let output = world
        .ephor()
        .args(["waiting", "--json"])
        .output()
        .expect("`ephor waiting --json` runs");
    let waiting = shaped("waiting", &output);
    assert_eq!(
        waiting["overview"]["deadlines"],
        json!({ "hard_passed": 1, "hard_near": 0, "soft_passed": 1 })
    );
}

/// §FS-022-deadlines.4.4, §FS-022-deadlines.4.5: a crossing is not movement.
/// The matter's activity time and the feed's order are what they were, and
/// `work sync` reopens nothing and lays nothing about it.
#[test]
fn a_crossing_is_not_movement() {
    let world = site();
    let laid = plans(&world);
    assert!(!laid.is_empty(), "the dispatch laid no plan");
    let before = order(&world);

    set(&world, PIN, "--soft", &at(-(3 * HOUR + 30)));
    set(&world, PIN, "--hard", &at(-(HOUR + 30)));
    world.ephor().args(["refresh", PROJECT]).assert().success();

    assert_eq!(order(&world), before);
    assert_eq!(world.matter(PIN)["updated_at"], ACTIVITY);
    for dry_run in [true, false] {
        let mut args = vec!["work", "sync", "--project", PROJECT, "--json"];
        if dry_run {
            args.push("--dry-run");
        }
        let output = world
            .ephor()
            .args(&args)
            .output()
            .expect("`work sync` runs");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let synced = json_of(&output);
        assert_eq!(synced["reopened"], 0, "{synced:#}");
    }
    assert_eq!(plans(&world), laid);
}

/// Every plan the work root holds, and what it says.
fn plans(world: &World) -> Vec<(std::path::PathBuf, String)> {
    let mut plans: Vec<_> = fs::read_dir(world.forest().join("panta"))
        .expect("the dispatch laid its plans")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.to_string_lossy().ends_with(".rhei.md"))
        .map(|path| {
            let text = fs::read_to_string(&path).expect("the plan");
            (path, text)
        })
        .collect();
    plans.sort();
    plans
}
