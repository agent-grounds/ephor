//! The timing reading and the move that sets a deadline, held to
//! §FS-022-deadlines.6 and §FS-022-deadlines.7 on a session built by hand:
//! one project's feed, the reader's deadlines in a store of the test's own.

use std::collections::BTreeMap;
use std::path::PathBuf;

use chrono::{DateTime, TimeDelta, Utc};
use serde_json::{json, Value};

use super::*;
use crate::deadline::Own;
use crate::feed::cache::{ProjectFeed, ProviderSlot};
use crate::feed::deadline_store::{use_test_store, TestStore};
use crate::feed::model::ItemKind;
use crate::replies::storage::{use_test_directory, TestDirectory};

const NOW: &str = "2026-12-04T10:00:00Z";

fn at(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

fn now() -> DateTime<Utc> {
    at(NOW)
}

/// `days` from now, as a source writes it.
fn stated(days: i64) -> Value {
    json!((now() + TimeDelta::days(days)).to_rfc3339())
}

fn issue(number: u32, title: &str, raw: Value) -> Item {
    Item {
        id: key(number),
        project: "widget".to_string(),
        source: "github-issues".to_string(),
        kind: ItemKind::Issue,
        role: None,
        title: title.to_string(),
        url: Some(format!("https://forge.example/acme/widget/issues/{number}")),
        state: Some("open".to_string()),
        needs_response: false,
        updated_at: at("2026-12-01T00:00:00Z"),
        raw,
    }
}

fn key(number: u32) -> String {
    format!("github-issues:acme/widget#{number}")
}

fn entry(number: u32, title: &str, soft: Option<Word>, hard: Option<Word>) -> Entry {
    Entry {
        project: "widget".to_string(),
        subject: format!("Issue\u{0}acme/widget#{number}"),
        kind: Some("issue".to_string()),
        title: title.to_string(),
        url: None,
        soft,
        hard,
        set_at: at("2026-11-30T09:00:00Z"),
    }
}

fn word(days: i64) -> Option<Word> {
    Some(Word::At(now() + TimeDelta::days(days)))
}

/// A session over one project, `widget`, whose feed holds `items`, with the
/// reader's deadlines `own` kept in the test's own store.
struct World {
    session: Session,
    store: PathBuf,
    _replies: TestDirectory,
    _store: TestStore,
    _tmp: tempfile::TempDir,
}

fn world(items: &[Item], own: Own) -> World {
    let tmp = tempfile::tempdir().unwrap();
    let store = tmp.path().join("data").join("deadlines.json");
    let _store = use_test_store(store.clone());
    let _replies = use_test_directory(tmp.path().join("replies"));
    if !own.is_empty() {
        Store::site()
            .change(|kept| {
                for (key, entry) in own {
                    kept.entry(entry.project.clone())
                        .or_default()
                        .insert(key, entry);
                }
            })
            .unwrap();
    }
    let mut session = Session {
        near: TimeDelta::days(3),
        recent_days: 7,
        projects: vec!["widget".to_string()],
        ..Session::default()
    };
    session.feeds.push(ProjectFeed {
        project: "widget".to_string(),
        providers: BTreeMap::from([(
            "github-issues".to_string(),
            ProviderSlot {
                ok: true,
                matters: items.iter().map(Matter::of_item).collect(),
                ..Default::default()
            },
        )]),
        ..ProjectFeed::default()
    });
    session.reload_deadlines().unwrap();
    World {
        session,
        store,
        _replies,
        _store,
        _tmp: tmp,
    }
}

impl World {
    fn set(&mut self, id: &str, line: &str) -> Result<views::Outcome> {
        let change = Change::read(line, now(), &Utc).unwrap();
        self.session.set_deadline_in(None, id, change, now(), &Utc)
    }

    fn says(&mut self, id: &str, line: &str) -> String {
        let outcome = self.set(id, line).unwrap();
        assert!(outcome.ok, "{line}: {}", outcome.says);
        outcome.says
    }

    /// Every entry kept, whichever project it is kept under.
    fn kept(&self) -> Own {
        Store::at(self.store.clone())
            .read()
            .unwrap()
            .into_values()
            .flatten()
            .collect()
    }
}

/// §FS-022-deadlines.6.1, §FS-022-deadlines.2.1: a row says why the source
/// states a deadline of the source's that is in force; once the reader's
/// word replaces that deadline its reason goes with it, even where another
/// of the source's deadlines still stands.
#[test]
fn a_rows_reason_is_that_of_a_source_deadline_in_force() {
    let raw = json!({
        "soft_deadline": stated(1),
        "hard_deadline": stated(2),
        "hard_deadline_reason": "milestone v0.9",
    });
    let mut world = world(&[issue(1, "Ship the notes", raw)], Own::new());
    let row = |world: &World| world.session.timing(&Ask::default(), now()).unwrap().rows[0].clone();
    assert_eq!(row(&world).reason.as_deref(), Some("milestone v0.9"));
    world.says(&key(1), "hard 4d");
    let replaced = row(&world);
    assert_eq!(replaced.hard.map(|hard| hard.by), Some(By::Reader));
    assert_eq!(replaced.soft.map(|soft| soft.by), Some(By::Source));
    assert_eq!(
        replaced.reason, None,
        "the soft deadline in force is not the milestone's"
    );
}

/// [`world`], with a second project, `gadget`, whose feed reports `items`
/// too: one id, a matter in each.
fn two_projects(items: &[Item]) -> World {
    let mut world = world(items, Own::new());
    world.session.projects.push("gadget".to_string());
    world.session.feeds.push(ProjectFeed {
        project: "gadget".to_string(),
        providers: BTreeMap::from([(
            "github-issues".to_string(),
            ProviderSlot {
                ok: true,
                matters: items.iter().map(Matter::of_item).collect(),
                ..Default::default()
            },
        )]),
        ..ProjectFeed::default()
    });
    world.session.reload_deadlines().unwrap();
    world
}

/// §FS-022-deadlines.7, §FS-022-deadlines.7.2: an id two projects report is
/// refused, naming both and how to choose, and nothing is written;
/// `--project` chooses, each project keeps its own word, and a project that
/// reports no such matter is refused by name.
#[test]
fn an_id_two_projects_report_is_refused_until_one_is_named() {
    let mut world = two_projects(&[issue(1, "Ship the notes", json!({}))]);
    let hard = |days: &str| Change::read(&format!("hard {days}"), now(), &Utc).unwrap();
    let refused = world
        .session
        .set_deadline_in(None, &key(1), hard("5d"), now(), &Utc)
        .unwrap_err()
        .to_string();
    assert_eq!(
        refused,
        format!(
            "'{}' names a matter in widget and in gadget; \
             say which with --project widget or --project gadget",
            key(1)
        )
    );
    assert_eq!(world.kept(), Own::new(), "nothing is written");

    let outcome = world
        .session
        .set_deadline_in(Some("gadget"), &key(1), hard("5d"), now(), &Utc)
        .unwrap();
    assert!(outcome.ok, "{}", outcome.says);
    let outcome = world
        .session
        .set_deadline_in(Some("widget"), &key(1), hard("2d"), now(), &Utc)
        .unwrap();
    assert!(outcome.ok, "{}", outcome.says);
    let kept = Store::at(world.store.clone()).read().unwrap();
    assert_eq!(
        kept["gadget"][&key(1)].hard,
        Some(Word::At(now() + TimeDelta::days(5)))
    );
    assert_eq!(
        kept["widget"][&key(1)].hard,
        Some(Word::At(now() + TimeDelta::days(2))),
        "one project's word leaves the other's alone"
    );
    let timing = world.session.timing(&Ask::default(), now()).unwrap();
    let by: Vec<(&str, DateTime<Utc>)> = timing
        .rows
        .iter()
        .map(|row| (row.project.as_str(), row.at))
        .collect();
    assert_eq!(
        by,
        [
            ("widget", now() + TimeDelta::days(2)),
            ("gadget", now() + TimeDelta::days(5)),
        ]
    );

    let refused = world
        .session
        .set_deadline_in(Some("nonesuch"), &key(1), hard("5d"), now(), &Utc)
        .unwrap_err()
        .to_string();
    assert_eq!(
        refused,
        format!(
            "no matter '{}' in the feed of nonesuch, and no deadline kept for it",
            key(1)
        )
    );
}

/// §FS-022-deadlines.5.3, §FS-022-deadlines.7.2: where two projects keep an
/// entry under one id whose matter left both feeds, `clear` without a
/// project is refused as the move is, and with one clears that project's.
#[test]
fn clearing_an_entry_two_projects_keep_names_one() {
    let mut theirs = entry(1, "Gone", None, word(4));
    theirs.project = "gadget".to_string();
    let mut world = world(
        &[issue(2, "Here", json!({}))],
        Own::from([(key(1), entry(1, "Gone", None, word(3)))]),
    );
    Store::site()
        .change(|kept| {
            kept.entry("gadget".to_string())
                .or_default()
                .insert(key(1), theirs);
        })
        .unwrap();
    world.session.reload_deadlines().unwrap();
    let clear = Change::read("hard clear", now(), &Utc).unwrap();
    let refused = world
        .session
        .set_deadline_in(None, &key(1), clear, now(), &Utc)
        .unwrap_err()
        .to_string();
    assert!(
        refused.contains("names a matter in gadget and in widget"),
        "{refused}"
    );
    let outcome = world
        .session
        .set_deadline_in(Some("gadget"), &key(1), clear, now(), &Utc)
        .unwrap();
    assert!(outcome.ok, "{}", outcome.says);
    let kept = Store::at(world.store.clone()).read().unwrap();
    assert!(!kept.contains_key("gadget"), "{kept:?}");
    assert_eq!(kept["widget"][&key(1)].hard, word(3));
}

/// Every group, in order, and in time order inside one
/// (§FS-022-deadlines.6.1).
#[test]
fn rows_come_in_groups_and_in_time_order() {
    let items = [
        issue(1, "Ahead, later", json!({ "soft_deadline": stated(5) })),
        issue(2, "Hard passed", json!({ "hard_deadline": stated(-1) })),
        issue(3, "Ahead, sooner", json!({ "hard_deadline": stated(4) })),
        issue(
            4,
            "Soft passed",
            json!({ "soft_deadline": stated(-9), "hard_deadline": stated(20) }),
        ),
        issue(5, "Hard near", json!({ "hard_deadline": stated(1) })),
        issue(6, "No deadline", json!({})),
        issue(7, "Unreadable", json!({ "hard_deadline": "next tuesday" })),
    ];
    let world = world(&items, Own::new());
    let timing = world.session.timing(&Ask::default(), now()).unwrap();
    let order: Vec<(&str, Group)> = timing
        .rows
        .iter()
        .map(|row| (row.title.as_str(), row.group))
        .collect();
    assert_eq!(
        order,
        [
            ("Hard passed", Group::HardPassed),
            ("Hard near", Group::HardNear),
            ("Soft passed", Group::SoftPassed),
            ("Ahead, sooner", Group::Ahead),
            ("Ahead, later", Group::Ahead),
        ]
    );
    assert_eq!(
        timing.counts,
        Counts {
            hard_passed: 1,
            hard_near: 1,
            soft_passed: 1,
            ahead: 2
        }
    );
    assert_eq!(
        timing.header(),
        "ephor — timing   3 due · 5 with a deadline · near is 3d"
    );
    assert!(timing.pressing());
    assert_eq!(
        timing
            .groups()
            .iter()
            .map(|(group, rows)| (group.heading(), rows.len()))
            .collect::<Vec<_>>(),
        [
            ("hard deadline passed", 1),
            ("hard deadline near", 1),
            ("soft deadline passed", 1),
            ("ahead", 2),
        ]
    );
    assert_eq!(
        timing.unreadable,
        [Unreadable {
            id: key(7),
            project: "widget".to_string(),
            which: Which::Hard,
            said: "next tuesday".to_string(),
        }],
        "what a source said that does not read is said, and lists no row"
    );
    let soft = &timing.rows[2];
    assert_eq!(soft.deciding, Which::Soft);
    assert_eq!(soft.left, "9d ago");
    assert_eq!(soft.left_seconds, -9 * 24 * 3600);
    assert!(soft.in_feed);
    assert_eq!(
        soft.cells(now(), &Utc),
        Cells {
            left: "9d ago".to_string(),
            which: "soft".to_string(),
            when: "Nov 25 10:00".to_string(),
            project: "widget".to_string(),
            kind: "issue".to_string(),
            title: "Soft passed".to_string(),
            other: Some("hard in 20d".to_string()),
            by: None,
            reason: None,
        }
    );
    let json = serde_json::to_value(&timing).unwrap();
    assert_eq!(json["near"], "3d");
    assert_eq!(json["rows"][0]["group"], "hard-passed");
    assert_eq!(json["rows"][0]["hard"]["by"], "source");
    assert_eq!(json["unreadable"][0]["which"], "hard");
}

/// Two rows at one deciding time are ordered by the matter's id
/// (§FS-022-deadlines.6.1), and the reading's `now` is to the second whatever
/// the clock it was taken at.
#[test]
fn a_tie_is_broken_by_the_id_and_now_is_to_the_second() {
    let items = [
        issue(12, "Twelfth", json!({ "hard_deadline": stated(5) })),
        issue(11, "Eleventh", json!({ "hard_deadline": stated(5) })),
        issue(10, "Tenth", json!({ "soft_deadline": stated(5) })),
    ];
    let world = world(&items, Own::new());
    let taken = now() + TimeDelta::nanoseconds(598_956_161);
    let timing = world.session.timing(&Ask::default(), taken).unwrap();
    let ids: Vec<&str> = timing.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, [key(10), key(11), key(12)]);
    assert_eq!(timing.now, now());
    assert_eq!(serde_json::to_value(&timing).unwrap()["now"], NOW);
}

/// A reading of only what is ahead presses nothing, and one with no deadline
/// at all says so (§FS-022-deadlines.6).
#[test]
fn a_reading_with_nothing_due_says_so() {
    let ahead = world(
        &[issue(1, "Later", json!({ "hard_deadline": stated(10) }))],
        Own::new(),
    );
    let timing = ahead.session.timing(&Ask::default(), now()).unwrap();
    assert!(!timing.pressing());
    assert_eq!(
        timing.header(),
        "ephor — timing   0 due · 1 with a deadline · near is 3d"
    );
    assert_eq!(ahead.session.due(now()), None, "nothing is due");
    drop(ahead);
    let quiet = world(&[issue(1, "Quiet", json!({}))], Own::new());
    let timing = quiet.session.timing(&Ask::default(), now()).unwrap();
    assert_eq!(timing.header(), "ephor — timing   no matter has a deadline");
    assert!(serde_json::to_value(&timing)
        .unwrap()
        .get("unreadable")
        .is_none());
}

/// The reader's word stands, says `yours`, and carries what the source said
/// beside it (§FS-022-deadlines.2.3, §FS-022-deadlines.6.1).
#[test]
fn the_readers_word_is_marked_and_the_source_is_kept_beside_it() {
    let items = [issue(
        1,
        "Ship the notes",
        json!({ "hard_deadline": "2026-12-20" }),
    )];
    let own = Own::from([(key(1), entry(1, "Ship the notes", None, word(1)))]);
    let world = world(&items, own);
    let timing = world.session.timing(&Ask::default(), now()).unwrap();
    let row = &timing.rows[0];
    assert_eq!(row.group, Group::HardNear);
    assert_eq!(
        row.hard,
        Some(Stated {
            at: now() + TimeDelta::days(1),
            by: By::Reader
        })
    );
    assert_eq!(
        row.source,
        Some(SourceSays {
            soft: None,
            hard: Some(at("2026-12-20T23:59:59Z"))
        })
    );
    assert_eq!(row.cells(now(), &Utc).by.as_deref(), Some("yours"));
}

/// An entry whose matter left the feed is listed from the reader's word alone
/// for `recent_days` after its latest time, then only by `--all`; finished
/// matters with a deadline are `ended` under `--all` (§FS-022-deadlines.5.3,
/// §FS-022-deadlines.6.2).
#[test]
fn an_entry_whose_matter_left_is_listed_for_its_window() {
    let mut finished = issue(3, "Finished", json!({ "hard_deadline": stated(-1) }));
    finished.state = Some("closed".to_string());
    let items = [
        issue(1, "Still here", json!({})),
        finished,
        issue(
            4,
            "Answers by subject",
            json!({ "hard_deadline": stated(30) }),
        ),
    ];
    let own = Own::from([
        (key(1), entry(1, "Still here", None, word(2))),
        (key(8), entry(8, "Gone lately", None, word(-2))),
        (key(9), entry(9, "Gone long ago", word(-20), word(-10))),
        // Filed under a key no row has, for a subject a row still answers to.
        (
            "github-notifications:acme/widget#4".to_string(),
            entry(4, "Answers by subject", None, word(5)),
        ),
    ]);
    let world = world(&items, own);
    let titles = |timing: &Timing| -> Vec<(String, Group, bool)> {
        timing
            .rows
            .iter()
            .map(|row| (row.title.clone(), row.group, row.in_feed))
            .collect()
    };
    let timing = world.session.timing(&Ask::default(), now()).unwrap();
    assert_eq!(
        titles(&timing),
        [
            ("Still here".to_string(), Group::HardNear, true),
            ("Answers by subject".to_string(), Group::Ahead, true),
            ("Gone lately".to_string(), Group::NotInFeed, false),
        ]
    );
    let gone = timing.rows.last().unwrap();
    assert_eq!(gone.id, key(8));
    assert_eq!(gone.kind.as_deref(), Some("issue"));
    assert_eq!(gone.source, None);
    assert_eq!(
        timing.header(),
        "ephor — timing   1 due · 3 with a deadline · near is 3d",
        "what is not in the feed is listed and not counted as due"
    );
    let all = world
        .session
        .timing(
            &Ask {
                all: true,
                ..Ask::default()
            },
            now(),
        )
        .unwrap();
    assert_eq!(
        titles(&all)[3..],
        [
            ("Gone long ago".to_string(), Group::Ended, false),
            ("Finished".to_string(), Group::Ended, true),
        ]
    );
    let other = world
        .session
        .timing(
            &Ask {
                projects: Some(BTreeSet::from(["other".to_string()])),
                all: true,
            },
            now(),
        )
        .unwrap();
    assert!(other.rows.is_empty(), "only the asked projects are read");
}

/// What is due, and when the next crossing comes (§FS-019-waiting.3,
/// §FS-022-deadlines.4).
#[test]
fn what_is_due_is_counted_and_the_next_crossing_known() {
    let items = [
        issue(1, "Hard passed", json!({ "hard_deadline": stated(-1) })),
        issue(2, "Soft passed", json!({ "soft_deadline": stated(-1) })),
        issue(3, "Ahead", json!({ "hard_deadline": stated(5) })),
    ];
    let world = world(&items, Own::new());
    let due = world.session.due(now()).unwrap();
    assert_eq!((due.hard_passed, due.hard_near, due.soft_passed), (1, 0, 1));
    assert_eq!(
        world.session.next_crossing(now()),
        Some(now() + TimeDelta::days(2)),
        "the ahead hard deadline comes near in two days"
    );
}

/// An id that names nothing is an error; a matter that is not in the feed
/// takes only `clear`; a finished matter has no deadline
/// (§FS-022-deadlines.7.2).
#[test]
fn what_is_refused_is_said() {
    let mut finished = issue(3, "Done already", json!({}));
    finished.state = Some("closed".to_string());
    let own = Own::from([(key(8), entry(8, "Gone", None, word(2)))]);
    let mut world = world(&[issue(1, "Here", json!({})), finished], own);
    assert_eq!(
        world
            .set("rhei:nothing.1", "hard 3d")
            .unwrap_err()
            .to_string(),
        "no matter 'rhei:nothing.1' in the feed, and no deadline kept for it"
    );
    let refused = world.set(&key(8), "hard 3d").unwrap();
    assert!(!refused.ok);
    assert_eq!(
        refused.says,
        "'Gone' is not in the feed; its deadline can only be cleared"
    );
    let refused = world.set(&key(3), "soft 3d").unwrap();
    assert!(!refused.ok);
    assert_eq!(
        refused.says,
        "'Done already' is finished, and a finished matter has no deadline"
    );
    assert_eq!(
        world.says(&key(8), "hard clear"),
        "your hard deadline of 'Gone' cleared; it has none now"
    );
    assert_eq!(world.kept(), Own::new(), "the entry left with nothing");
    assert!(
        world.set(&key(8), "hard clear").is_err(),
        "nothing is kept for it any more"
    );
}

/// The sentences of a time set (§FS-022-deadlines.7.2), and the reading after
/// it (§FS-022-deadlines.8).
#[test]
fn a_time_set_is_said_and_read_back() {
    let items = [issue(
        1,
        "Ship the notes",
        json!({ "soft_deadline": "2026-12-20", "hard_deadline": "2026-12-10" }),
    )];
    let mut world = world(&items, Own::new());
    assert_eq!(
        world.says(&key(1), "soft 2026-12-08T23:59"),
        "soft deadline of 'Ship the notes' set to Dec 8 23:59 (in 5d); the source says Dec 20 23:59"
    );
    let item = world.session.item(&key(1)).unwrap();
    assert_eq!(
        item.deadlines().soft,
        Some(Stated {
            at: at("2026-12-08T23:59:00Z"),
            by: By::Reader
        }),
        "the session reads the new deadline at once"
    );
    assert_eq!(
        world.says(&key(1), "soft 2026-12-12"),
        "soft deadline of 'Ship the notes' set to Dec 12 23:59 (in 9d); the source says Dec 20 23:59; the soft deadline is after the hard one"
    );
    assert_eq!(
        world.says(&key(1), "hard 2026-12-10 soft 2026-12-20"),
        "soft deadline of 'Ship the notes' set to Dec 20 23:59 (in 17d); hard deadline of 'Ship the notes' set to Dec 10 23:59 (in 7d); the soft deadline is after the hard one",
        "both are said, soft first, and a time the source also states says nothing more"
    );
    let kept = &world.kept()[&key(1)];
    assert_eq!(kept.project, "widget");
    assert_eq!(kept.subject, "Issue\u{0}acme/widget#1");
    assert_eq!(kept.title, "Ship the notes");
    assert_eq!(kept.set_at, now());
    // The time it was set is to the second, whatever the clock said.
    let change = Change::read("soft 2026-12-09", now(), &Utc).unwrap();
    let later = now() + TimeDelta::seconds(5) + TimeDelta::nanoseconds(598_956_161);
    world
        .session
        .set_deadline_in(None, &key(1), change, later, &Utc)
        .unwrap();
    assert_eq!(world.kept()[&key(1)].set_at, now() + TimeDelta::seconds(5));
}

/// `none` and `clear`, with a source that states a time and one that does not
/// (§FS-022-deadlines.2.4, §FS-022-deadlines.7.2).
#[test]
fn none_and_clear_are_said_by_what_the_source_states() {
    let items = [
        issue(1, "Stated", json!({ "hard_deadline": "2026-12-20" })),
        issue(2, "Silent", json!({})),
    ];
    let own = Own::from([(key(2), entry(2, "Silent", None, word(5)))]);
    let mut world = world(&items, own);
    assert_eq!(
        world.says(&key(1), "hard none"),
        "hard deadline of 'Stated' set aside; the source says Dec 20 23:59, and will be heard again if it says another time"
    );
    assert_eq!(
        world.session.item(&key(1)).unwrap().deadlines().hard,
        None,
        "set aside, nothing is in force"
    );
    assert_eq!(
        world.says(&key(1), "hard clear"),
        "your hard deadline of 'Stated' cleared; the source's stands: Dec 20 23:59"
    );
    assert_eq!(
        world
            .session
            .item(&key(1))
            .unwrap()
            .deadlines()
            .hard
            .map(|stated| stated.by),
        Some(By::Source)
    );
    assert_eq!(
        world.says(&key(2), "hard none"),
        "the source states no hard deadline for 'Silent'; yours was cleared"
    );
    assert_eq!(
        world.says(&key(2), "hard none"),
        "the source states no hard deadline for 'Silent'; there was nothing to clear"
    );
    assert_eq!(
        world.says(&key(2), "soft 3d"),
        "soft deadline of 'Silent' set to Dec 7 10:00 (in 3d)"
    );
    assert_eq!(
        world.says(&key(2), "soft clear"),
        "your soft deadline of 'Silent' cleared; it has none now"
    );
    assert_eq!(world.kept(), Own::new());
}

/// `none` over a value the source states that does not read says so rather
/// than that the source states none, and takes back the reader's own word as
/// `none` always does (§FS-022-deadlines.7.2).
#[test]
fn none_over_a_value_that_does_not_read_says_what_the_source_wrote() {
    let items = [issue(
        3,
        "Unread",
        json!({ "hard_deadline": "next tuesday" }),
    )];
    let mut world = world(&items, Own::new());
    assert_eq!(
        world.says(&key(3), "hard none"),
        "the source states a hard deadline ephor cannot read ('next tuesday') for 'Unread'; \
         there is nothing to set aside"
    );
    world.says(&key(3), "hard 3d");
    assert_eq!(
        world.says(&key(3), "hard none"),
        "the source states a hard deadline ephor cannot read ('next tuesday') for 'Unread'; \
         there is nothing to set aside, and yours was cleared"
    );
    assert_eq!(world.kept(), Own::new());
}

/// A set aside holds only while the source states the time it was set
/// against, and the next write drops one the source moved past
/// (§FS-022-deadlines.2.4).
#[test]
fn a_set_aside_the_source_moved_past_is_heard_again() {
    let items = [issue(1, "Moved", json!({ "hard_deadline": "2026-12-22" }))];
    let own = Own::from([(
        key(1),
        entry(
            1,
            "Moved",
            None,
            Some(Word::Aside(at("2026-12-20T23:59:59Z"))),
        ),
    )]);
    let mut world = world(&items, own);
    assert_eq!(
        world
            .session
            .item(&key(1))
            .unwrap()
            .deadlines()
            .hard
            .map(|stated| stated.at),
        Some(at("2026-12-22T23:59:59Z")),
        "the source said another time, and is heard"
    );
    world.says(&key(1), "soft 2d");
    assert_eq!(world.kept()[&key(1)].hard, None);
}

/// The entry follows its matter to the row's current key on the next write
/// (§FS-022-deadlines.5.2).
#[test]
fn a_write_files_the_entry_under_the_rows_current_key() {
    let items = [issue(4, "Rekeyed", json!({}))];
    let old = "github-notifications:acme/widget#4".to_string();
    let own = Own::from([(old.clone(), entry(4, "Rekeyed", None, word(5)))]);
    let mut world = world(&items, own);
    assert_eq!(
        world
            .session
            .item(&key(4))
            .unwrap()
            .deadlines()
            .hard
            .map(|stated| stated.by),
        Some(By::Reader),
        "found by subject"
    );
    world.says(&key(4), "soft 1d");
    let kept = world.kept();
    assert_eq!(kept.keys().collect::<Vec<_>>(), [&key(4)]);
    assert_eq!(kept[&key(4)].hard, word(5), "the hard deadline came along");
    assert_eq!(kept[&key(4)].soft, word(1));
}

/// What the reader set aside is listed after the rows, by the time the source
/// states, neither counted nor due: a matter in the feed while its source
/// keeps that time, a finished one only with `--all`, and an entry whose
/// matter left by the time it was set against, for its window
/// (§FS-022-deadlines.6.5).
#[test]
fn what_the_reader_set_aside_is_listed_after_the_rows() {
    let mut finished = issue(3, "Finished", json!({ "hard_deadline": stated(4) }));
    finished.state = Some("closed".to_string());
    let items = [
        issue(
            1,
            "Only the source speaks",
            json!({ "hard_deadline": stated(10) }),
        ),
        issue(
            2,
            "Soft stands",
            json!({ "soft_deadline": stated(2), "hard_deadline": stated(6) }),
        ),
        finished,
    ];
    let aside = |days: i64| Some(Word::Aside(now() + TimeDelta::days(days)));
    let own = Own::from([
        (key(1), entry(1, "Only the source speaks", None, aside(10))),
        (key(2), entry(2, "Soft stands", None, aside(6))),
        (key(3), entry(3, "Finished", None, aside(4))),
        (key(8), entry(8, "Gone lately", None, aside(-2))),
        (key(9), entry(9, "Gone long ago", None, aside(-20))),
    ]);
    let aside_world = world(&items, own);
    let timing = aside_world.session.timing(&Ask::default(), now()).unwrap();
    let listed = |timing: &Timing| -> Vec<(String, Which, i64, bool)> {
        timing
            .set_aside
            .iter()
            .map(|aside| {
                (
                    aside.title.clone(),
                    aside.which,
                    aside.left_seconds / 86_400,
                    aside.in_feed,
                )
            })
            .collect()
    };
    assert_eq!(
        listed(&timing),
        [
            ("Gone lately".to_string(), Which::Hard, -2, false),
            ("Soft stands".to_string(), Which::Hard, 6, true),
            ("Only the source speaks".to_string(), Which::Hard, 10, true),
        ]
    );
    assert_eq!(
        timing
            .rows
            .iter()
            .map(|row| row.title.as_str())
            .collect::<Vec<_>>(),
        ["Soft stands"],
        "what is set aside has no row of its own"
    );
    assert_eq!(
        timing.header(),
        "ephor — timing   0 due · 1 with a deadline · near is 3d",
        "what is set aside is not counted"
    );
    assert!(!timing.pressing());
    let first = &timing.set_aside[2];
    assert_eq!(first.id, key(1));
    assert_eq!(first.kind.as_deref(), Some("issue"));
    assert_eq!(first.left, "in 10d");
    let json = serde_json::to_value(&timing).unwrap();
    assert_eq!(json["set_aside"][2]["which"], "hard");
    assert_eq!(json["set_aside"][2]["in_feed"], true);
    assert_eq!(
        crate::api::schema::holds("timing", &json),
        Vec::<String>::new(),
        "the published shape describes it"
    );
    let all = aside_world
        .session
        .timing(
            &Ask {
                all: true,
                ..Ask::default()
            },
            now(),
        )
        .unwrap();
    assert_eq!(
        listed(&all),
        [
            ("Gone long ago".to_string(), Which::Hard, -20, false),
            ("Gone lately".to_string(), Which::Hard, -2, false),
            ("Finished".to_string(), Which::Hard, 4, true),
            ("Soft stands".to_string(), Which::Hard, 6, true),
            ("Only the source speaks".to_string(), Which::Hard, 10, true),
        ],
        "with --all, a finished matter and an entry past its window too"
    );
    drop(aside_world);
    let quiet = world(&[issue(1, "Quiet", json!({}))], Own::new());
    assert!(
        serde_json::to_value(quiet.session.timing(&Ask::default(), now()).unwrap())
            .unwrap()
            .get("set_aside")
            .is_none()
    );
}

/// An entry kept for a project the site does not watch is listed by the
/// reading over every watched project, as not in the feed and with its
/// project named, and by no reading narrowed to projects; nothing prunes it
/// (§FS-022-deadlines.5.3).
#[test]
fn an_entry_of_a_project_no_longer_watched_is_listed_by_the_whole_reading() {
    let mut beta = entry(5, "Beta only", None, word(2));
    beta.project = "beta".to_string();
    let mut aside = entry(
        6,
        "Beta aside",
        None,
        Some(Word::Aside(now() + TimeDelta::days(3))),
    );
    aside.project = "beta".to_string();
    let own = Own::from([
        ("rhei:beta.5".to_string(), beta),
        ("rhei:beta.6".to_string(), aside),
    ]);
    let mut world = world(&[issue(1, "Here", json!({}))], own);
    let timing = world.session.timing(&Ask::default(), now()).unwrap();
    let row = timing
        .rows
        .iter()
        .find(|row| row.id == "rhei:beta.5")
        .unwrap_or_else(|| panic!("{timing:#?}"));
    assert_eq!((row.group, row.in_feed), (Group::NotInFeed, false));
    assert_eq!(row.project, "beta");
    assert_eq!(timing.set_aside[0].id, "rhei:beta.6");
    assert_eq!(timing.set_aside[0].project, "beta");
    let narrowed = world
        .session
        .timing(
            &Ask {
                projects: Some(BTreeSet::from(["widget".to_string()])),
                all: true,
            },
            now(),
        )
        .unwrap();
    assert!(
        narrowed.rows.is_empty() && narrowed.set_aside.is_empty(),
        "a reading narrowed to projects lists theirs alone: {narrowed:#?}"
    );
    world.session.narrowed = true;
    world.session.reload_deadlines().unwrap();
    let scoped = world.session.timing(&Ask::default(), now()).unwrap();
    assert!(
        scoped.rows.is_empty() && scoped.set_aside.is_empty(),
        "nor does a session a scope selector narrowed: {scoped:#?}"
    );
    assert_eq!(
        world.session.kept("beta", "rhei:beta.5"),
        None,
        "a narrowed session holds no entry of a project outside it"
    );
    world.session.narrowed = false;
    world.session.reload_deadlines().unwrap();
    assert_eq!(
        world
            .session
            .kept("beta", "rhei:beta.5")
            .map(|kept| kept.title.as_str()),
        Some("Beta only")
    );
    assert_eq!(world.kept().len(), 2, "nothing is pruned");
}

/// `clear` on a finished matter says that it has no deadline, rather than
/// that its source's stands (§FS-022-deadlines.1, §FS-022-deadlines.7.2).
#[test]
fn clear_on_a_finished_matter_says_it_has_none() {
    let mut finished = issue(
        3,
        "A finished thing",
        json!({ "hard_deadline": stated(-2) }),
    );
    finished.state = Some("closed".to_string());
    let mut world = world(&[finished], Own::new());
    assert_eq!(
        world.says(&key(3), "hard clear soft clear"),
        "your soft deadline of 'A finished thing' cleared; 'A finished thing' is finished, and a \
         finished matter has no deadline; your hard deadline of 'A finished thing' cleared; \
         'A finished thing' is finished, and a finished matter has no deadline"
    );
}

#[test]
fn a_length_is_written_as_the_configuration_writes_it() {
    assert_eq!(length(TimeDelta::days(3)), "3d");
    assert_eq!(length(TimeDelta::days(14)), "2w");
    assert_eq!(length(TimeDelta::hours(12)), "12h");
    assert_eq!(length(TimeDelta::minutes(90)), "90m");
    assert_eq!(length(TimeDelta::zero()), "0h");
}
