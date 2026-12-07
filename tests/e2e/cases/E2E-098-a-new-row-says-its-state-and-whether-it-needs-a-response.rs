//! E2E-098-a-new-row-says-its-state-and-whether-it-needs-a-response: two
//! matters of one source read apart on the Waiting screen without opening
//! either (§FS-019-waiting.1.2).
//!
//! One custom-status source reports two hand-offs, each with its state, and
//! an envelope that says one of them needs a response. `ephor feed` already
//! tells them apart; a New row must too. `ephor waiting` prints each row's
//! state after its title, in brackets, and the feed's own `← needs response`
//! mark on the one that needs a response. The mark moves nothing: the row
//! stays in New, in its newest-first place, and nothing is on the reader.
//! `ephor waiting --json` carries `state` and `needs_response` on each `new`
//! row, and the published `waiting_new` shape declares both, `needs_response`
//! as a field every row has (§FS-019-waiting.6).

#[path = "../support.rs"]
mod support;

use serde_json::{json, Value};

use support::*;

/// The matter that needs a response: the envelope's flag lands on it.
const TO_ME: &str = "handoff:i:n1/t1";
/// The matter the reader sent, which waits on nobody here.
const SENT: &str = "handoff:i:n2/t1";

/// A runtime that is bound and lists nothing, so the reading has no refusal.
const RUNTIME: &str = r#"#!/usr/bin/env bash
set -euo pipefail
case "${1:-}" in
  list) printf '[]' ;;
  *) exit 0 ;;
esac
"#;

/// A project watched through one custom-status source answering the two
/// hand-offs, the one sent an hour after the one to the reader, then refreshed.
fn world() -> World {
    let world = World::new();
    world.stub(
        "offers",
        &answering(
            json!({
                "v": 1,
                "needs_response": true,
                "matters": [
                    { "key": TO_ME, "kind": "status", "title": "offer to me",
                      "state": "offer", "url": "https://example.invalid/issues/1",
                      "time": "2026-12-07T10:00:00Z" },
                    { "key": SENT, "kind": "status", "title": "offer I sent",
                      "state": "sent", "time": "2026-12-07T11:00:00Z" }
                ]
            }),
            0,
        ),
    );
    settle(&world.stub("acme-runtime", RUNTIME));
    world.configure(json!({
        "projects": { PROJECT: { "providers": [
            { "provider": "custom-status", "command": "offers", "format": "answer" }
        ] } },
        "work": { "runner": "acme-runtime" }
    }));
    world.ephor().args(["refresh", PROJECT]).assert().success();
    world
}

fn ok(world: &World, args: &[&str]) -> std::process::Output {
    let out = world.ephor().args(args).output().expect("ephor runs");
    assert!(
        out.status.success(),
        "ephor {args:?}: {:?}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

fn row<'a>(rows: &'a Value, id: &str) -> &'a Value {
    rows.as_array()
        .expect("the new rows")
        .iter()
        .find(|row| row["id"] == id)
        .unwrap_or_else(|| panic!("no new row {id} in {rows:#}"))
}

/// The fixture is what the issue reports: the feed already has both facts on
/// both items, so what follows is about the Waiting screen alone.
#[test]
fn the_feed_has_both_facts_the_new_rows_are_built_from() {
    let world = world();
    let to_me = world.matter(TO_ME);
    assert_eq!(to_me["state"], "offer", "{to_me:#}");
    assert_eq!(to_me["needs_response"], true, "{to_me:#}");
    let sent = world.matter(SENT);
    assert_eq!(sent["state"], "sent", "{sent:#}");
    assert_ne!(sent["needs_response"], true, "{sent:#}");
}

/// Each `new` row of `ephor waiting --json` carries the matter's `state` and
/// its `needs_response`, `false` where it needs none; the row that needs a
/// response stays in New, second, as its age puts it, and nothing is on the
/// reader (§FS-019-waiting.6, §FS-019-waiting.1.2).
#[test]
#[ignore = "red until #297: a new row of `waiting --json` carries neither `state` nor `needs_response`; implement removes this"]
fn each_new_row_carries_its_state_and_whether_it_needs_a_response() {
    let world = world();
    let waiting = shaped("waiting", &ok(&world, &["waiting", "--json"]));
    let new = &waiting["new"];
    let ids: Vec<&str> = new
        .as_array()
        .expect("the new rows")
        .iter()
        .map(|row| row["id"].as_str().expect("an id"))
        .collect();
    assert_eq!(
        ids,
        vec![SENT, TO_ME],
        "newest first, the mark moves nothing"
    );
    assert!(
        waiting["on_you"].as_array().expect("on_you").is_empty(),
        "a needs-response matter is not on the reader: {waiting:#}"
    );

    let to_me = row(new, TO_ME);
    assert_eq!(to_me["state"], "offer", "{to_me:#}");
    assert_eq!(to_me["needs_response"], true, "{to_me:#}");
    let sent = row(new, SENT);
    assert_eq!(sent["state"], "sent", "{sent:#}");
    assert_eq!(sent["needs_response"], false, "{sent:#}");
}

/// `ephor waiting` prints the state after the title as `ephor feed` does, and
/// the feed's own mark on the row that needs a response, and only there
/// (§FS-019-waiting.1.2).
#[test]
#[ignore = "red until #297: an `ephor waiting` new row prints neither `[state]` nor `← needs response`; implement removes this"]
fn waiting_prints_the_state_and_the_mark_after_the_title() {
    let world = world();
    let text = String::from_utf8(ok(&world, &["waiting"]).stdout).expect("utf-8");
    let new = text
        .split("New (2)")
        .nth(1)
        .unwrap_or_else(|| panic!("no New section of two in:\n{text}"));
    let line = |title: &str| {
        new.lines()
            .find(|line| line.contains(&format!("demo · {title}")))
            .unwrap_or_else(|| panic!("no new row for {title:?} in:\n{text}"))
            .to_string()
    };
    let sent = line("offer I sent");
    assert!(sent.contains("demo · offer I sent  [sent]"), "{sent}");
    assert!(!sent.contains("needs response"), "{sent}");
    let to_me = line("offer to me");
    assert!(
        to_me.contains("demo · offer to me  [offer]  ← needs response"),
        "{to_me}"
    );
    let sent_at = new.find("offer I sent").expect("sent");
    let to_me_at = new.find("offer to me").expect("to me");
    assert!(sent_at < to_me_at, "newest first:\n{text}");
}

/// The published `waiting_new` shape declares both fields: `needs_response`
/// as one every row has, `state` as one a row has where the source reports it
/// (§FS-019-waiting.6).
#[test]
#[ignore = "red until #297: `waiting_new` in `ephor schema views` declares neither `state` nor `needs_response`; implement removes this"]
fn the_published_shape_declares_both() {
    let world = world();
    let views = json_of(&ok(&world, &["schema", "views"]));
    let new = &views["$defs"]["waiting_new"];
    assert_eq!(new["properties"]["state"]["type"], "string", "{new:#}");
    assert_eq!(
        new["properties"]["needs_response"]["type"], "boolean",
        "{new:#}"
    );
    let required: Vec<&str> = new["required"]
        .as_array()
        .expect("required")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(required.contains(&"needs_response"), "{new:#}");
    assert!(!required.contains(&"state"), "{new:#}");
}
