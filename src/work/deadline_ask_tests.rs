//! The selector's `deadline` field (§FS-005-dispatch.31.3), asked at a fixed
//! moment so every boundary is exact.

use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use serde_json::{json, Value};

use super::*;
use crate::feed::model::{ItemKind, ItemRole};
use crate::work::recipe::{Facts, Selector};

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 4, 12, 0, 0).unwrap()
}

/// An open issue carrying `deadline` as the reading writes it: what is in
/// force, and whose word it is.
fn due(in_force: Value) -> Item {
    Item {
        id: "github-issues:acme/widget#7".to_string(),
        project: "widget".to_string(),
        source: "github-issues".to_string(),
        kind: ItemKind::Issue,
        role: Some(ItemRole::Author),
        title: "acme/widget#7 Ship the release notes".to_string(),
        url: None,
        state: Some("open".to_string()),
        needs_response: false,
        updated_at: now() - TimeDelta::days(1),
        raw: if in_force.is_null() {
            json!({})
        } else {
            json!({ "deadline": in_force })
        },
    }
}

fn at(offset: TimeDelta) -> String {
    (now() + offset).to_rfc3339()
}

fn stated(which: &str, offset: TimeDelta, by: &str) -> Value {
    json!({ which: { "at": at(offset), "by": by } })
}

fn asks(deadline: Value) -> Selector {
    serde_json::from_value(json!({ "deadline": deadline })).expect("the selector reads")
}

/// The reasons a selector gave, at the fixed moment.
fn refused(selector: &Selector, item: &Item) -> Vec<(&'static str, String)> {
    selector
        .explain_at(item, &Facts::default(), now())
        .into_iter()
        .map(|refusal| (refusal.field, refusal.reason))
        .collect()
}

/// A hard deadline at most that far ahead holds, passed included; one further
/// off is refused with how far it is (§FS-005-dispatch.31.3). The reader's
/// deadline is asked about exactly as the source's is.
#[test]
fn a_hard_deadline_holds_within_its_length_and_is_refused_beyond_it() {
    let selector = asks(json!({ "hard": "3d" }));
    for (offset, by) in [
        (TimeDelta::days(2), "source"),
        (TimeDelta::days(3), "reader"),
        (TimeDelta::zero(), "source"),
        (-TimeDelta::days(2), "reader"),
    ] {
        let item = due(stated("hard", offset, by));
        assert!(
            refused(&selector, &item).is_empty(),
            "{offset} by the {by}: {:?}",
            refused(&selector, &item)
        );
    }
    let far = due(stated(
        "hard",
        TimeDelta::days(8) + TimeDelta::hours(12),
        "source",
    ));
    assert_eq!(
        refused(&selector, &far),
        [(
            "deadline",
            "the hard deadline is 9d ahead; the selector asks for one within 3d".to_string()
        )]
    );
    // A minute past the length is past it.
    let just = due(stated(
        "hard",
        TimeDelta::days(3) + TimeDelta::minutes(1),
        "reader",
    ));
    assert_eq!(refused(&selector, &just).len(), 1);
}

/// The soft deadline is asked the same way, and it is a question of its own:
/// a matter with only a hard deadline has no soft one to answer it.
#[test]
fn a_soft_deadline_is_its_own_question() {
    let selector = asks(json!({ "soft": "12h" }));
    assert!(refused(
        &selector,
        &due(stated("soft", TimeDelta::hours(11), "source"))
    )
    .is_empty());
    assert_eq!(
        refused(
            &selector,
            &due(stated("soft", TimeDelta::hours(30), "source"))
        ),
        [(
            "deadline",
            "the soft deadline is 30h ahead; the selector asks for one within 12h".to_string()
        )]
    );
    assert_eq!(
        refused(
            &selector,
            &due(stated("hard", TimeDelta::hours(1), "source"))
        ),
        [(
            "deadline",
            "the matter has no soft deadline; the selector asks for one within 12h".to_string()
        )]
    );
}

/// Where both are written both must hold, and a refusal names every one that
/// did not.
#[test]
fn both_written_must_both_hold() {
    let selector = asks(json!({ "soft": "0h", "hard": "1w" }));
    let both = |soft: TimeDelta, hard: TimeDelta| {
        let mut in_force = stated("soft", soft, "source");
        in_force["hard"] = stated("hard", hard, "source")["hard"].clone();
        due(in_force)
    };
    assert!(refused(&selector, &both(-TimeDelta::hours(3), TimeDelta::days(6))).is_empty());
    assert_eq!(
        refused(&selector, &both(TimeDelta::hours(3), TimeDelta::days(6))),
        [(
            "deadline",
            "the soft deadline is 3h ahead; the selector asks for one that has passed".to_string()
        )]
    );
    assert_eq!(
        refused(&selector, &both(TimeDelta::hours(3), TimeDelta::days(20))),
        [(
            "deadline",
            "the soft deadline is 3h ahead; the selector asks for one that has passed, \
             the hard deadline is 20d ahead; the selector asks for one within 1w"
                .to_string()
        )]
    );
}

/// `0h` asks for a deadline that has passed: now or earlier holds, anything
/// still ahead does not (§FS-005-dispatch.31.3).
#[test]
fn zero_asks_for_one_that_has_passed() {
    let selector = asks(json!({ "hard": "0h" }));
    assert!(refused(&selector, &due(stated("hard", TimeDelta::zero(), "source"))).is_empty());
    assert!(refused(
        &selector,
        &due(stated("hard", -TimeDelta::days(4), "source"))
    )
    .is_empty());
    assert_eq!(
        refused(
            &selector,
            &due(stated("hard", TimeDelta::seconds(30), "source"))
        ),
        [(
            "deadline",
            "the hard deadline is 1m ahead; the selector asks for one that has passed".to_string()
        )]
    );
}

/// Silence refuses, by §FS-005-dispatch.31's own rule: a matter with nothing
/// in force has not been said to be far from a deadline. A finished matter
/// has none (§FS-022-deadlines.1), whatever it once carried.
#[test]
fn silence_and_a_finished_matter_are_refused() {
    let selector = asks(json!({ "hard": "3d" }));
    assert_eq!(
        refused(&selector, &due(Value::Null)),
        [(
            "deadline",
            "the matter has no hard deadline; the selector asks for one within 3d".to_string()
        )]
    );
    let mut closed = due(stated("hard", -TimeDelta::days(1), "source"));
    closed.state = Some("closed".to_string());
    assert_eq!(
        refused(&selector, &closed),
        [(
            "deadline",
            "the matter is finished, and a finished matter has no deadline".to_string()
        )]
    );
    // A selector that does not ask about a deadline asks nothing of it.
    assert!(Selector::default()
        .explain_at(&due(Value::Null), &Facts::default(), now())
        .is_empty());
}

/// A selector that asks for nothing, a length that does not read and a key
/// that is not a deadline are refused where the recipe is read
/// (§FS-005-dispatch.31.3).
#[test]
fn an_empty_ask_and_an_unread_length_are_refused_where_the_recipe_is_read() {
    let refusal = |deadline: Value| {
        serde_json::from_value::<Selector>(json!({ "deadline": deadline }))
            .expect_err("refused at load")
            .to_string()
    };
    let empty = refusal(json!({}));
    assert!(
        empty.contains("a deadline selector names soft, hard or both"),
        "{empty}"
    );
    for (deadline, said) in [
        (json!({ "hard": "3 days" }), "deadline.hard '3 days'"),
        (json!({ "soft": "-1d" }), "deadline.soft '-1d'"),
        (json!({ "hard": "2y" }), "deadline.hard '2y'"),
        (
            json!({ "soft": "3d", "hard": "soon" }),
            "deadline.hard 'soon'",
        ),
    ] {
        let refused = refusal(deadline);
        assert!(
            refused.contains(said) && refused.contains("is not a length ephor reads"),
            "{refused}"
        );
    }
    assert!(refusal(json!({ "firm": "3d" })).contains("firm"));
    assert!(refusal(json!("3d")).contains("expected"));
}

/// A recipe read and written back keeps the spelling it was written in.
#[test]
fn a_deadline_ask_serializes_as_it_was_written() {
    let selector = asks(json!({ "hard": "3d", "soft": "0h" }));
    assert_eq!(
        serde_json::to_value(&selector).unwrap(),
        json!({ "deadline": { "soft": "0h", "hard": "3d" } })
    );
    assert_eq!(
        serde_json::to_value(asks(json!({ "hard": "2w" }))).unwrap(),
        json!({ "deadline": { "hard": "2w" } })
    );
}

/// `explain_at` decides nothing `matches_at` did not: empty exactly where the
/// selector holds, at the same moment, and the clockless forms are the same
/// question asked now.
#[test]
fn explain_at_and_matches_at_give_one_answer() {
    let selectors = [
        asks(json!({ "hard": "3d" })),
        asks(json!({ "soft": "0h" })),
        asks(json!({ "soft": "1d", "hard": "1w" })),
        Selector::default(),
    ];
    let items = [
        due(Value::Null),
        due(stated("hard", TimeDelta::days(2), "reader")),
        due(stated("hard", TimeDelta::days(9), "source")),
        due(stated("soft", -TimeDelta::hours(2), "source")),
    ];
    for selector in &selectors {
        for item in &items {
            assert_eq!(
                selector.matches_at(item, &Facts::default(), now()),
                selector
                    .explain_at(item, &Facts::default(), now())
                    .is_empty(),
                "{selector:?} on {}",
                item.raw
            );
        }
    }
    // A deadline two days off holds a three-day ask now as it did at the
    // fixed moment, because the clockless forms ask at the present.
    let soon = Item {
        raw: json!({ "deadline": { "hard": {
            "at": (Utc::now() + TimeDelta::days(2)).to_rfc3339(), "by": "source"
        } } }),
        ..due(Value::Null)
    };
    assert!(selectors[0].matches(&soon, &Facts::default()));
    assert!(selectors[0].explain(&soon, &Facts::default()).is_empty());
}
