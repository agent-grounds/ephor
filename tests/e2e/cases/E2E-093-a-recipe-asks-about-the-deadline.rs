//! E2E-093-a-recipe-asks-about-the-deadline: a recipe asks how close a matter's
//! deadline is, and nothing else lays work because a deadline came
//! (§FS-022-deadlines.4.5).
//!
//! The scenario is a person who wants work started on a release three days
//! before it is due, and not before. They write it into a recipe's selector as
//! `"deadline": {"hard": "3d"}` (§FS-005-dispatch.31.3): a matter whose hard
//! deadline in force is at most three days ahead is offered the recipe, one
//! that has passed included, and one further off or with none is refused with
//! the sentence that says why. The work it lays is told the deadlines in force
//! by name, in the brief and in the environment of anything summoned about the
//! matter (§FS-005-dispatch.8.2).
//!
//! The other half is what does not happen. A deadline passing is not movement
//! (§FS-022-deadlines.4.4): work already laid is not reopened and a recipe
//! that never asked about a deadline lays nothing because one passed. The only
//! way a deadline starts work is a selector that names it.
//!
//! A case has no clock seam, so every instant is written as now plus a whole
//! number of units and half a unit more, and no boundary is anywhere near.

#[path = "../support.rs"]
mod support;

use std::collections::BTreeSet;
use std::fs;

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde_json::{json, Value};

use support::*;

/// A status script that answers whatever `status-answer.json` in the world's
/// home holds, so a case can move a source's word between refreshes.
const STATUS_REPORTER: &str = r#"#!/usr/bin/env bash
set -euo pipefail
cp "$HOME/status-answer.json" "$EPHOR_ANSWER"
"#;

/// When every matter last moved, as its source says. Fixed, so a refresh that
/// only moves a deadline moves nothing else.
const ACTIVITY: &str = "2026-09-01T00:00:00Z";

/// An instant `offset` from now, to the second.
fn from_now(offset: Duration) -> DateTime<Utc> {
    let at = Utc::now() + offset;
    DateTime::from_timestamp(at.timestamp(), 0).expect("an instant")
}

fn utc(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn days_and_a_half(days: i64) -> Duration {
    Duration::days(days) + Duration::hours(12)
}

/// One status matter, with whatever deadlines `data` states.
fn matter(key: &str, title: &str, data: Value) -> Value {
    json!({
        "key": key, "kind": "status", "title": title, "state": "waiting",
        "terminal": false, "time": ACTIVITY, "data": data
    })
}

fn answer(world: &World, matters: Vec<Value>) {
    write_json(
        &world.path().join("status-answer.json"),
        &json!({ "v": 1, "matters": matters }),
    );
}

/// A world whose status script reports `matters`, with `recipes` and one menu
/// entry that writes the two deadline names a summoned command is told.
fn world(recipes: Value, matters: Vec<Value>) -> World {
    let world = World::new();
    world.stub("status-reporter", STATUS_REPORTER);
    world.configure(json!({
        "actions": [{
            "id": "due", "icon": "⏰", "description": "say when it is due",
            "command": "printf '%s|%s\\n' \"$EPHOR_SOFT_DEADLINE\" \"$EPHOR_HARD_DEADLINE\" > due.txt",
            "when": { "kinds": ["status"] }
        }],
        "projects": { PROJECT: { "providers": [{
            "provider": "custom-status", "command": "status-reporter", "format": "answer"
        }] } },
        "work": { "recipes": recipes }
    }));
    answer(&world, matters);
    refresh(&world);
    world
}

fn refresh(world: &World) {
    world.ephor().args(["refresh", PROJECT]).assert().success();
}

fn recipe(id: &str, when: Value, brief: &str) -> Value {
    json!({
        "id": id, "icon": "⏰", "description": id, "state": "fix",
        "needs_checkout": false, "when": when, "brief": brief
    })
}

/// `ephor work offers --item <id> --json`: what is offered, and why each
/// recipe that is not was refused.
fn offers(world: &World, item: &str) -> Value {
    shaped(
        "work",
        &world
            .ephor()
            .args(["work", "offers", "--item", item, "--json"])
            .output()
            .expect("the work reading"),
    )
}

fn excluded<'a>(view: &'a Value, recipe: &str) -> Option<&'a str> {
    view["excluded"]
        .as_array()?
        .iter()
        .find(|exclusion| exclusion["recipe"] == recipe)
        .and_then(|exclusion| exclusion["reason"].as_str())
}

fn offered(view: &Value, recipe: &str) -> bool {
    view["offers"].as_array().is_some_and(|offers| {
        offers
            .iter()
            .any(|offer| offer.to_string().contains(recipe))
    })
}

fn dispatch(world: &World, args: &[&str]) -> Value {
    let mut all = vec!["work", "dispatch", "--project", PROJECT, "--json"];
    all.extend_from_slice(args);
    let out = world.ephor().args(&all).output().expect("dispatch runs");
    assert!(
        out.status.success(),
        "dispatch {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    json_of(&out)
}

fn items(dispatched: &Value) -> BTreeSet<String> {
    dispatched["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|row| row["item"].as_str().expect("an item").to_string())
        .collect()
}

fn sync(world: &World, dry_run: bool) -> Value {
    let mut args = vec!["work", "sync", "--project", PROJECT, "--json"];
    if dry_run {
        args.push("--dry-run");
    }
    let out = world.ephor().args(&args).output().expect("sync runs");
    assert!(
        out.status.success(),
        "work sync failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    json_of(&out)
}

/// Every plan under the work root, by its text.
fn plans(world: &World) -> Vec<String> {
    let Ok(entries) = fs::read_dir(world.forest().join("panta")) else {
        return Vec::new();
    };
    let mut plans: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.to_string_lossy().ends_with(".rhei.md"))
        .map(|path| fs::read_to_string(path).expect("a plan"))
        .collect();
    plans.sort();
    plans
}

/// A hard deadline at most three days ahead, passed included, holds a
/// `"hard": "3d"` selector; one further off, and a matter with none, are
/// refused with the sentence that says how far it is or that there is none.
/// `"0h"` asks for one that has passed. A dry dispatch promises exactly the
/// matters the selector holds for, and writes nothing (§FS-005-dispatch.31.3).
#[test]
fn a_selector_holds_for_a_deadline_near_enough_and_says_why_not_for_the_rest() {
    let world = world(
        json!([
            recipe(
                "due-soon",
                json!({ "kinds": ["status"], "deadline": { "hard": "3d" } }),
                "Ship {title}."
            ),
            recipe(
                "overdue",
                json!({ "kinds": ["status"], "deadline": { "soft": "0h" } }),
                "Chase {title}."
            ),
        ]),
        vec![
            matter(
                "release:soon",
                "Release notes",
                json!({ "hard_deadline": utc(from_now(days_and_a_half(1))) }),
            ),
            matter(
                "release:passed",
                "Changelog",
                json!({
                    "hard_deadline": utc(from_now(-days_and_a_half(1))),
                    "soft_deadline": utc(from_now(-days_and_a_half(3)))
                }),
            ),
            matter(
                "release:far",
                "Toolchain pin",
                // Eight and a half days ahead is said `9d`: what is left is
                // rounded up (§FS-022-deadlines.6.1).
                json!({ "hard_deadline": utc(from_now(days_and_a_half(8))) }),
            ),
            matter("release:none", "Docs sweep", json!({})),
        ],
    );

    for held in ["release:soon", "release:passed"] {
        let view = offers(&world, held);
        assert!(offered(&view, "due-soon"), "{held}: {view:#}");
    }
    let far = offers(&world, "release:far");
    assert!(!offered(&far, "due-soon"), "{far:#}");
    let why = excluded(&far, "due-soon").unwrap_or_else(|| panic!("{far:#}"));
    assert!(
        why.contains("the hard deadline is 9d ahead; the selector asks for one within 3d"),
        "{why}"
    );
    let none = offers(&world, "release:none");
    let why = excluded(&none, "due-soon").unwrap_or_else(|| panic!("{none:#}"));
    assert!(
        why.contains("the matter has no hard deadline; the selector asks for one within 3d"),
        "{why}"
    );
    let soon = offers(&world, "release:soon");
    let why = excluded(&soon, "overdue").unwrap_or_else(|| panic!("{soon:#}"));
    assert!(
        why.contains("the matter has no soft deadline; the selector asks for one that has passed"),
        "{why}"
    );

    let promised = dispatch(&world, &["--recipe", "due-soon", "--dry-run"]);
    assert_eq!(
        items(&promised),
        BTreeSet::from(["release:passed".to_string(), "release:soon".to_string()]),
        "{promised:#}"
    );
    let promised = dispatch(&world, &["--recipe", "overdue", "--dry-run"]);
    assert_eq!(
        items(&promised),
        BTreeSet::from(["release:passed".to_string()]),
        "{promised:#}"
    );
    assert!(plans(&world).is_empty(), "a dry run writes nothing");
}

/// The work a deadline asked for is told the deadlines in force: a brief names
/// them as `{soft_deadline}` and `{hard_deadline}`, a summoned command reads
/// `EPHOR_SOFT_DEADLINE` and `EPHOR_HARD_DEADLINE`, each the instant in UTC
/// and empty where none is in force. A path may not name them
/// (§FS-005-dispatch.8.2, §FS-006-project-interface.3).
#[test]
fn the_work_is_told_the_deadlines_in_force_by_name() {
    let hard = from_now(days_and_a_half(2));
    let soft = from_now(-Duration::hours(6) - Duration::minutes(30));
    let world = world(
        json!([recipe(
            "due-soon",
            json!({ "kinds": ["status"], "deadline": { "hard": "3d" } }),
            "Ship {title} by {hard_deadline}; it was hoped for by {soft_deadline}."
        )]),
        vec![
            matter(
                "release:soon",
                "Release notes",
                json!({
                    "hard_deadline": hard.with_timezone(
                        &chrono::FixedOffset::east_opt(9 * 3600).unwrap()
                    ).to_rfc3339(),
                    "soft_deadline": utc(soft)
                }),
            ),
            matter("release:none", "Docs sweep", json!({})),
        ],
    );

    let laid = dispatch(&world, &["--item", "release:soon", "--recipe", "due-soon"]);
    assert_eq!(items(&laid).len(), 1, "{laid:#}");
    let plans = plans(&world);
    assert_eq!(plans.len(), 1);
    assert!(
        plans[0].contains(&format!(
            "Ship Release notes by {}; it was hoped for by {}.",
            utc(hard),
            utc(soft)
        )),
        "{}",
        plans[0]
    );

    for (item, said) in [
        ("release:soon", format!("{}|{}", utc(soft), utc(hard))),
        ("release:none", "|".to_string()),
    ] {
        world
            .ephor()
            .args(["actions", "run", "due", "--item", item])
            .assert()
            .success();
        assert_eq!(
            world.read(&format!("{PROJECT}/due.txt")).trim(),
            said,
            "{item}"
        );
    }

    // A work root naming a deadline is refused where the configuration is
    // read, before any dispatch, and nothing is written.
    let mut config = read_json(&world.config_path());
    config["work"]["recipes"][0]["root"] = json!("{root}/due-{hard_deadline}");
    write_json(&world.config_path(), &config);
    let out = world
        .ephor()
        .args([
            "work",
            "dispatch",
            "--item",
            "release:soon",
            "--recipe",
            "due-soon",
            "--again",
        ])
        .output()
        .expect("dispatch runs");
    let said =
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout);
    assert!(!out.status.success(), "{said}");
    assert!(said.contains("has a recipe that is refused"), "{said}");
    assert!(said.contains("{hard_deadline}"), "{said}");
    assert!(
        fs::read_dir(world.forest())
            .unwrap()
            .filter_map(Result::ok)
            .all(|entry| !entry.file_name().to_string_lossy().starts_with("due-")),
        "no directory is named after a deadline"
    );
}

/// A recipe that never asked about a deadline lays nothing because one passed:
/// the work it laid is not reopened, and a dispatch finds nothing new
/// (§FS-022-deadlines.4.4, §FS-022-deadlines.4.5).
#[test]
fn a_deadline_passing_lays_nothing_a_recipe_did_not_ask_for() {
    let ahead = utc(from_now(days_and_a_half(2)));
    let world = world(
        json!([recipe(
            "follow",
            json!({ "kinds": ["status"] }),
            "Follow {title}."
        )]),
        vec![matter(
            "release:notes",
            "Release notes",
            json!({ "hard_deadline": ahead }),
        )],
    );
    let laid = dispatch(&world, &["--item", "release:notes", "--recipe", "follow"]);
    assert_eq!(items(&laid).len(), 1, "{laid:#}");
    let before = plans(&world);

    // The deadline passes. Nothing else about the matter moves.
    answer(
        &world,
        vec![matter(
            "release:notes",
            "Release notes",
            json!({ "hard_deadline": utc(from_now(-days_and_a_half(1))) }),
        )],
    );
    refresh(&world);
    assert_eq!(world.matter("release:notes")["updated_at"], ACTIVITY);

    for dry_run in [true, false] {
        let synced = sync(&world, dry_run);
        assert_eq!(synced["reopened"], 0, "{synced:#}");
    }
    let again = dispatch(&world, &["--recipe", "follow", "--dry-run"]);
    assert!(items(&again).is_empty(), "{again:#}");
    assert_eq!(plans(&world), before, "the laid work is as it was");
}
