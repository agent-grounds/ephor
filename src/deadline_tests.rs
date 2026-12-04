//! A matter's deadlines, judged with a clock in hand (§FS-022-deadlines).

use super::*;
use chrono::{FixedOffset, NaiveDate, NaiveDateTime};
use serde_json::json;

fn at(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

const NOW: &str = "2026-12-04T10:00:00Z";

fn clock(near_days: i64) -> Clock {
    Clock {
        now: at(NOW),
        near: TimeDelta::days(near_days),
    }
}

fn source(at: DateTime<Utc>) -> Option<Stated> {
    Some(Stated { at, by: By::Source })
}

fn deadlines(soft: Option<&str>, hard: Option<&str>) -> Deadlines {
    Deadlines {
        soft: soft.and_then(|text| source(at(text))),
        hard: hard.and_then(|text| source(at(text))),
    }
}

/// The table of §FS-022-deadlines.3, at each of its edges.
#[test]
fn each_standing_holds_from_its_own_edge() {
    let near = clock(3);
    let standing = |soft, hard| deadlines(soft, hard).standing(near);
    assert_eq!(
        standing(None, None),
        None,
        "nothing in force has no standing"
    );
    assert_eq!(
        standing(None, Some(NOW)),
        Some(Standing::HardPassed),
        "a hard deadline at this very moment has passed"
    );
    assert_eq!(
        standing(None, Some("2026-12-07T10:00:00Z")),
        Some(Standing::HardNear),
        "exactly near away is near"
    );
    assert_eq!(
        standing(None, Some("2026-12-07T10:00:01Z")),
        Some(Standing::Ahead),
        "a second further is ahead"
    );
    assert_eq!(standing(Some(NOW), None), Some(Standing::SoftPassed));
    assert_eq!(
        standing(Some("2026-12-04T10:00:01Z"), None),
        Some(Standing::Ahead)
    );
    assert_eq!(
        standing(Some("2026-12-01T10:00:00Z"), Some("2026-12-05T10:00:00Z")),
        Some(Standing::HardNear),
        "a hard deadline near outranks a soft one passed"
    );
    assert_eq!(
        standing(Some("2026-12-01T10:00:00Z"), Some("2026-12-20T10:00:00Z")),
        Some(Standing::SoftPassed)
    );
    assert!(Standing::HardPassed.pressing() && Standing::HardNear.pressing());
    assert!(!Standing::SoftPassed.pressing() && Standing::SoftPassed.due());
    assert!(!Standing::Ahead.due());
    assert_eq!(
        [
            Standing::HardPassed,
            Standing::HardNear,
            Standing::SoftPassed,
            Standing::Ahead
        ]
        .map(Standing::rank),
        [0, 1, 2, 3]
    );
    assert_eq!(Standing::HardNear.heading(), "hard deadline near");
}

/// `0h` means a hard deadline is never near, only passed
/// (§FS-022-deadlines.3.1).
#[test]
fn near_zero_is_never_near() {
    let never = clock(0);
    let hard = deadlines(None, Some("2026-12-04T10:00:01Z"));
    assert_eq!(hard.standing(never), Some(Standing::Ahead));
    assert_eq!(hard.fired(never), Vec::new());
    assert_eq!(
        hard.next_crossing(never),
        Some(at("2026-12-04T10:00:01Z")),
        "the only crossing left is the hard deadline itself"
    );
    let passed = deadlines(None, Some(NOW));
    assert_eq!(
        passed.fired(never),
        vec![(Crossing::Hard, at(NOW))],
        "no near crossing fires where near is zero"
    );
}

/// The deciding deadline: the hard one where it presses, the soft one where it
/// passed, the earliest still ahead otherwise (§FS-022-deadlines.3).
#[test]
fn the_deciding_deadline_is_the_one_the_standing_is_about() {
    let near = clock(3);
    let both = deadlines(Some("2026-12-09T23:59:59Z"), Some("2026-12-20T23:59:59Z"));
    assert_eq!(
        both.deciding(near),
        Some((Which::Soft, at("2026-12-09T23:59:59Z")))
    );
    let inverted = deadlines(Some("2026-12-25T00:00:00Z"), Some("2026-12-20T23:59:59Z"));
    assert_eq!(
        inverted.deciding(near),
        Some((Which::Hard, at("2026-12-20T23:59:59Z"))),
        "a pair whose soft deadline falls after the hard is read as stated"
    );
    let pressing = deadlines(Some("2026-12-01T00:00:00Z"), Some("2026-12-05T00:00:00Z"));
    assert_eq!(
        pressing.deciding(near),
        Some((Which::Hard, at("2026-12-05T00:00:00Z")))
    );
}

/// Each crossing is told apart by the time of the deadline it belongs to
/// (§FS-022-deadlines.4).
#[test]
fn crossings_fire_in_turn_and_the_next_is_known() {
    let near = clock(3);
    let both = deadlines(Some("2026-12-03T00:00:00Z"), Some("2026-12-06T00:00:00Z"));
    assert_eq!(
        both.fired(near),
        vec![
            (Crossing::Soft, at("2026-12-03T00:00:00Z")),
            (Crossing::Near, at("2026-12-06T00:00:00Z")),
        ]
    );
    assert_eq!(both.next_crossing(near), Some(at("2026-12-06T00:00:00Z")));
    let passed = deadlines(None, Some("2026-12-01T00:00:00Z"));
    assert_eq!(
        passed.fired(near),
        vec![(Crossing::Hard, at("2026-12-01T00:00:00Z"))],
        "once the hard deadline passed, its coming near is over"
    );
    assert_eq!(
        passed.fired(clock(0)),
        passed.fired(near),
        "so a longer near brings nothing put away back (§FS-022-deadlines.4.3)"
    );
    assert_eq!(passed.next_crossing(near), None, "nothing is left to cross");
    let ahead = deadlines(Some("2026-12-08T00:00:00Z"), Some("2026-12-20T00:00:00Z"));
    assert_eq!(ahead.fired(near), Vec::new());
    assert_eq!(
        ahead.next_crossing(near),
        Some(at("2026-12-08T00:00:00Z")),
        "the soft deadline passes before the hard one comes near"
    );
    let later = deadlines(Some("2026-12-30T00:00:00Z"), Some("2026-12-20T00:00:00Z"));
    assert_eq!(
        later.next_crossing(near),
        Some(at("2026-12-17T00:00:00Z")),
        "the hard deadline comes near first"
    );
    assert_eq!(Crossing::Hard.reason(), "the hard deadline passed");
    assert_eq!(Crossing::Near.reason(), "the hard deadline is near");
    assert_eq!(Crossing::Soft.reason(), "the soft deadline passed");
}

/// The reader's word over the source's, deadline by deadline, in all six
/// combinations (§FS-022-deadlines.2.3, §FS-022-deadlines.2.4).
#[test]
fn what_is_in_force_is_the_readers_word_over_the_sources() {
    let said = at("2026-12-20T23:59:59Z");
    let typed = at("2026-12-10T22:59:59Z");
    let reader = Some(Stated {
        at: typed,
        by: By::Reader,
    });
    assert_eq!(in_force(None, None), None, "silence everywhere");
    assert_eq!(in_force(Some(said), None), source(said), "the source alone");
    assert_eq!(
        in_force(None, Some(Word::At(typed))),
        reader,
        "the reader alone"
    );
    assert_eq!(
        in_force(Some(said), Some(Word::At(typed))),
        reader,
        "the reader's time stands over the source's"
    );
    assert_eq!(
        in_force(Some(said), Some(Word::Aside(said))),
        None,
        "set aside while the source keeps saying it"
    );
    assert_eq!(
        in_force(Some(typed), Some(Word::Aside(said))),
        source(typed),
        "a source that states another time is heard again"
    );
    assert_eq!(
        in_force(None, Some(Word::Aside(said))),
        None,
        "nothing to set aside, and nothing in force"
    );
}

fn entry(subject: &str, hard: Option<Word>) -> Entry {
    Entry {
        project: "widget".into(),
        subject: subject.into(),
        hard,
        set_at: at(NOW),
        ..Entry::default()
    }
}

/// An entry follows its matter when the row's key changes
/// (§FS-022-deadlines.5.2): by key first, then by subject, but never by the
/// subject of an entry that is still some row's own.
#[test]
fn an_entry_is_found_by_key_and_else_by_subject() {
    let word = Some(Word::At(at("2026-12-10T00:00:00Z")));
    let own = Own::from([
        (
            "github-prs:acme/widget#42".to_string(),
            entry("Pr\0acme/widget#42", word),
        ),
        ("rhei:plan.3".to_string(), entry("key\0rhei:plan.3", word)),
    ]);
    let keys = BTreeSet::from(["github-notifications:acme/widget#42", "rhei:plan.3"]);
    assert!(entry_for(&own, "rhei:plan.3", "key\0rhei:plan.3", &keys).is_some());
    assert_eq!(
        entry_for(
            &own,
            "github-notifications:acme/widget#42",
            "Pr\0acme/widget#42",
            &keys
        )
        .map(|entry| entry.subject.as_str()),
        Some("Pr\0acme/widget#42"),
        "the row's key moved to the other report, and the entry follows"
    );
    let taken = BTreeSet::from([
        "github-prs:acme/widget#42",
        "github-notifications:acme/widget#42",
    ]);
    assert!(
        entry_for(
            &own,
            "github-notifications:acme/widget#42",
            "Pr\0acme/widget#42",
            &taken
        )
        .is_none(),
        "an entry still filed under a row's own key is that row's"
    );
}

fn matter(key: &str, raw: Value) -> Matter {
    let mut matter = Matter::of_item(&crate::feed::model::Item {
        id: key.to_string(),
        project: "widget".to_string(),
        source: "rhei".to_string(),
        kind: crate::feed::model::ItemKind::Task,
        role: None,
        title: "Move the pin".to_string(),
        url: None,
        state: Some("open".to_string()),
        needs_response: false,
        updated_at: at("2026-12-01T00:00:00Z"),
        raw: Value::Null,
    });
    matter.raw = raw;
    matter
}

/// The reading writes what is in force under `deadline`, the reader's word
/// over the source's, and a report's own `deadline` is not read
/// (§FS-022-deadlines.2.1, §FS-022-deadlines.9).
#[test]
fn annotating_strips_a_reports_own_deadline_and_writes_what_is_in_force() {
    let mut matters = vec![
        matter(
            "rhei:plan.1",
            json!({ SOFT: "2026-12-08", "deadline": { "hard": { "at": "2026-12-05T00:00:00Z", "by": "reader" } } }),
        ),
        matter("rhei:plan.2", json!({ "deadline": "next week" })),
        matter("rhei:plan.3", Value::Null),
        matter("rhei:plan.4", json!({ HARD: "2026-12-20T23:59:59Z" })),
    ];
    let own = Own::from([
        (
            "rhei:plan.3".to_string(),
            entry(
                "key\0rhei:plan.3",
                Some(Word::At(at("2026-12-10T22:59:59Z"))),
            ),
        ),
        (
            "rhei:plan.4".to_string(),
            entry(
                "key\0rhei:plan.4",
                Some(Word::Aside(at("2026-12-20T23:59:59Z"))),
            ),
        ),
    ]);
    annotate(&mut matters, &own);
    assert_eq!(
        matters[0].raw[IN_FORCE],
        json!({ "soft": { "at": "2026-12-08T23:59:59Z", "by": "source" } }),
        "the report's own `deadline` said nothing that counts"
    );
    assert_eq!(matters[1].raw.get(IN_FORCE), None);
    assert_eq!(
        matters[2].raw,
        json!({ "deadline": { "hard": { "at": "2026-12-10T22:59:59Z", "by": "reader" } } })
    );
    assert_eq!(
        matters[3].raw.get(IN_FORCE),
        None,
        "set aside, so nothing is in force"
    );
    assert_eq!(
        matters[2].deadlines().hard.map(|stated| stated.by),
        Some(By::Reader)
    );
}

/// What the reader set aside is what the source states while nothing of its
/// kind is in force: a `none` against that very time, and nothing where the
/// source states another (§FS-022-deadlines.2.4, §FS-022-deadlines.6.5).
#[test]
fn what_is_set_aside_is_what_the_source_states_and_nothing_is_in_force() {
    let mut matters = vec![
        matter("rhei:plan.1", json!({ HARD: "2026-12-20T23:59:59Z" })),
        matter(
            "rhei:plan.2",
            json!({ SOFT: "2026-12-08", HARD: "2026-12-21T00:00:00Z" }),
        ),
        matter("rhei:plan.3", json!({ HARD: "2026-12-20T23:59:59Z" })),
    ];
    let aside = |subject: &str| entry(subject, Some(Word::Aside(at("2026-12-20T23:59:59Z"))));
    let own = Own::from([
        ("rhei:plan.1".to_string(), aside("key\0rhei:plan.1")),
        ("rhei:plan.2".to_string(), aside("key\0rhei:plan.2")),
    ]);
    annotate(&mut matters, &own);
    assert_eq!(
        set_aside(&matters[0].raw),
        vec![(Which::Hard, at("2026-12-20T23:59:59Z"))]
    );
    assert_eq!(
        set_aside(&matters[1].raw),
        Vec::new(),
        "the source says another time, which is heard"
    );
    assert_eq!(set_aside(&matters[2].raw), Vec::new(), "nothing kept");
}

/// What a source states under the two names (§FS-022-deadlines.2.1).
#[test]
fn a_source_time_is_an_instant_or_the_end_of_a_utc_day() {
    assert_eq!(
        read_source("2026-12-10T17:00:00+01:00"),
        Some(at("2026-12-10T16:00:00Z"))
    );
    assert_eq!(read_source("2026-12-10"), Some(at("2026-12-10T23:59:59Z")));
    assert_eq!(
        read_source(" 2026-12-10 "),
        Some(at("2026-12-10T23:59:59Z"))
    );
    assert_eq!(
        read_source("2026-12-10T17:00"),
        None,
        "a source has no zone"
    );
    assert_eq!(read_source("next tuesday"), None);
    let said = said(&json!({ SOFT: "next tuesday", HARD: 12, "deadline": "x" }));
    assert_eq!(said.soft, None);
    assert_eq!(said.hard, None);
    assert_eq!(
        said.unreadable,
        vec![
            (Which::Soft, "next tuesday".to_string()),
            (Which::Hard, "12".to_string())
        ]
    );
    assert_eq!(
        super::said(&json!({ SOFT: null })),
        Said::default(),
        "null is silence"
    );
}

/// Texts chrono would read and no RFC 3339 reader writes: a two-digit year,
/// an unpadded field, a 60th second, a year past four digits. Neither the
/// reader's nor a source's time takes them (§FS-022-deadlines.2.1,
/// §FS-022-deadlines.7.1).
const NOT_WRITTEN_AS_A_TIME: [&str; 9] = [
    "26-12-10",
    "2026-1-5",
    "2026-12-10T7:5",
    "2026-12-10T07:5",
    "2026-12-10T23:59:60",
    "2026-12-10T17:00:60Z",
    "2026-12-31T23:59:60Z",
    "+10000-01-01",
    "10000-01-01T00:00:00Z",
];

#[test]
fn a_time_not_written_as_one_is_refused_by_both_readers() {
    let now = at(NOW);
    for text in NOT_WRITTEN_AS_A_TIME {
        assert_eq!(read_source(text), None, "a source's {text}");
        assert_eq!(
            When::read(text, now, &Utc),
            Err(format!("'{text}' is not a time ephor reads: {FORMS}")),
            "the reader's {text}"
        );
    }
    assert_eq!(
        read_source("0000-06-01"),
        None,
        "nor the year before the first"
    );
    let said = said(&json!({ SOFT: "26-12-24" }));
    assert_eq!(said.soft, None);
    assert_eq!(said.unreadable, vec![(Which::Soft, "26-12-24".to_string())]);
    assert_eq!(
        read_source("2026-12-10t17:00:00z"),
        Some(at("2026-12-10T17:00:00Z")),
        "RFC 3339 is written in either case"
    );
    assert_eq!(
        read_source("2026-12-10T17:00:00.250+01:00"),
        Some(at("2026-12-10T16:00:00Z")),
        "to the second"
    );
    assert_eq!(
        When::read("2026-12-10T17:00:00.750Z", now, &Utc),
        Ok(When::At(at("2026-12-10T17:00:00Z")))
    );
}

/// A length lands on the whole second, so the line `D` opens holding reads
/// back as the same instant (§FS-022-deadlines.8.2); one beyond the year 9999
/// is refused, and so is a second sign (§FS-022-deadlines.7.1).
#[test]
fn a_length_lands_on_a_whole_second_within_four_digit_years() {
    let now = at(NOW) + TimeDelta::nanoseconds(598_956_161);
    assert_eq!(
        When::read("3d", now, &Utc),
        Ok(When::At(at("2026-12-07T10:00:00Z")))
    );
    for text in ["3000000d", "++3d", "+-3d", "-3d"] {
        assert_eq!(
            When::read(text, now, &Utc),
            Err(format!("'{text}' is not a time ephor reads: {FORMS}")),
            "{text}"
        );
    }
}

/// How long, at the grain of a row's age: rounded up while the time is
/// ahead, so it is never said shorter than it is, and down once it passed
/// (§FS-022-deadlines.6.1).
#[test]
fn time_left_is_said_at_the_grain_of_a_rows_age() {
    let now = at(NOW);
    assert_eq!(left(now, at("2026-12-06T10:00:00Z")), "in 2d");
    assert_eq!(left(now, at("2026-12-07T09:00:00Z")), "in 3d", "2d 23h");
    assert_eq!(left(now, at("2026-12-05T21:20:00Z")), "in 36h", "35h 20m");
    assert_eq!(left(now, at("2026-12-06T09:30:00Z")), "in 2d", "47h 30m");
    assert_eq!(left(now, at("2026-12-04T13:30:00Z")), "in 4h");
    assert_eq!(left(now, at("2026-12-04T10:59:30Z")), "in 1h", "59m 30s");
    assert_eq!(left(now, at("2026-12-04T10:00:30Z")), "in 1m");
    let a_breath = now + TimeDelta::nanoseconds(1);
    assert_eq!(left(now, a_breath), "in 1m");
    assert_eq!(
        left(now, at("2026-12-01T11:00:00Z")),
        "2d ago",
        "2d 23h ago"
    );
    assert_eq!(left(now, at("2026-12-04T09:15:00Z")), "45m ago");
    assert_eq!(left(now, at("2026-12-04T09:59:30Z")), "now");
    assert_eq!(left(now, now), "now");
}

/// The one phrase a row carries (§FS-022-deadlines.9).
#[test]
fn a_row_says_one_phrase_for_where_its_deadline_stands() {
    let near = clock(3);
    let phrase_of = |soft, hard| phrase(&deadlines(soft, hard), near).map(|(_, said)| said);
    assert_eq!(
        phrase_of(None, Some("2026-12-02T10:00:00Z")).as_deref(),
        Some("hard deadline passed 2d ago")
    );
    assert_eq!(
        phrase_of(None, Some("2026-12-06T10:00:00Z")).as_deref(),
        Some("hard deadline in 2d")
    );
    assert_eq!(
        phrase_of(Some("2026-12-04T07:00:00Z"), Some("2026-12-20T00:00:00Z")).as_deref(),
        Some("soft deadline passed 3h ago")
    );
    assert_eq!(
        phrase_of(Some("2026-12-09T10:00:00Z"), None).as_deref(),
        Some("soft deadline in 5d")
    );
    assert_eq!(phrase_of(None, None), None);
}

/// A clock that moves from +01:00 to +02:00 at 01:00 UTC on 2026-03-29 and
/// back at 01:00 UTC on 2026-10-25, as central Europe's does.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Summer;

impl Summer {
    fn offset(utc: &NaiveDateTime) -> FixedOffset {
        let summer = at("2026-03-29T01:00:00Z").naive_utc() <= *utc
            && *utc < at("2026-10-25T01:00:00Z").naive_utc();
        FixedOffset::east_opt(if summer { 7200 } else { 3600 }).unwrap()
    }
}

impl TimeZone for Summer {
    type Offset = FixedOffset;

    fn from_offset(_: &FixedOffset) -> Summer {
        Summer
    }

    fn offset_from_local_date(&self, local: &NaiveDate) -> LocalResult<FixedOffset> {
        self.offset_from_local_datetime(&local.and_hms_opt(0, 0, 0).unwrap())
    }

    fn offset_from_local_datetime(&self, local: &NaiveDateTime) -> LocalResult<FixedOffset> {
        let fits = |seconds: i32| {
            let offset = FixedOffset::east_opt(seconds).unwrap();
            let utc = *local - TimeDelta::seconds(i64::from(seconds));
            (Summer::offset(&utc) == offset).then_some(offset)
        };
        match (fits(7200), fits(3600)) {
            (Some(summer), Some(winter)) => LocalResult::Ambiguous(summer, winter),
            (Some(one), None) | (None, Some(one)) => LocalResult::Single(one),
            (None, None) => LocalResult::None,
        }
    }

    fn offset_from_utc_date(&self, utc: &NaiveDate) -> FixedOffset {
        Summer::offset(&utc.and_hms_opt(0, 0, 0).unwrap())
    }

    fn offset_from_utc_datetime(&self, utc: &NaiveDateTime) -> FixedOffset {
        Summer::offset(utc)
    }
}

/// Every row of the table of §FS-022-deadlines.7.1.
#[test]
fn every_written_form_of_a_time_reads() {
    let now = at(NOW);
    let read = |text: &str| When::read(text, now, &Summer);
    assert_eq!(
        read("2026-12-10"),
        Ok(When::At(at("2026-12-10T22:59:59Z"))),
        "a date is 23:59:59 that day on the reader's clock"
    );
    assert_eq!(
        read("2026-12-10T17:00"),
        Ok(When::At(at("2026-12-10T16:00:00Z")))
    );
    assert_eq!(
        read("2026-12-10T17:00:00"),
        Ok(When::At(at("2026-12-10T16:00:00Z")))
    );
    assert_eq!(
        read("2026-12-10T17:00:00Z"),
        Ok(When::At(at("2026-12-10T17:00:00Z")))
    );
    assert_eq!(
        read("2026-12-10T17:00:00+03:00"),
        Ok(When::At(at("2026-12-10T14:00:00Z")))
    );
    assert_eq!(read("3d"), Ok(When::At(at("2026-12-07T10:00:00Z"))));
    assert_eq!(read("+3d"), Ok(When::At(at("2026-12-07T10:00:00Z"))));
    assert_eq!(read("12h"), Ok(When::At(at("2026-12-04T22:00:00Z"))));
    assert_eq!(read("2w"), Ok(When::At(at("2026-12-18T10:00:00Z"))));
    assert_eq!(read("90m"), Ok(When::At(at("2026-12-04T11:30:00Z"))));
    assert_eq!(read("none"), Ok(When::Aside));
    assert_eq!(read("clear"), Ok(When::Clear));
    assert_eq!(
        read("2026-12-01"),
        Ok(When::At(at("2026-12-01T22:59:59Z"))),
        "a time already past is taken"
    );
    assert_eq!(
        read("next tuesday"),
        Err("'next tuesday' is not a time ephor reads: write a date (2026-12-10), a date and time (2026-12-10T17:00), an instant with its offset, a length from now (3d, 12h, 2w), none or clear".to_string())
    );
    assert!(read("-3d").is_err());
    assert!(read("2026-13-40").is_err());
}

/// A time the clock skips is refused naming the gap, and one it passes twice
/// takes the earlier (§FS-022-deadlines.7.1).
#[test]
fn a_time_the_clock_skips_is_refused_and_one_it_repeats_takes_the_earlier() {
    let now = at(NOW);
    let skipped = When::read("2026-03-29T02:30", now, &Summer).unwrap_err();
    assert!(
        skipped.starts_with("'2026-03-29T02:30' is not a time ephor reads: the clock here skips 02:30 on 2026-03-29"),
        "{skipped}"
    );
    assert!(skipped.ends_with("none or clear"), "{skipped}");
    assert_eq!(
        When::read("2026-10-25T02:30", now, &Summer),
        Ok(When::At(at("2026-10-25T00:30:00Z")))
    );
}

/// [`Summer`] as the system's own zone reads it at the very edge of each
/// change: the boundary instant is offered under the offset on both sides of
/// it, so 03:00 on the autumn day is offered as 01:00 UTC, which the clock
/// shows as 02:00, and 02:00 on the spring day, which the clock skips, as
/// 01:00 UTC, which it shows as 03:00.
#[derive(Debug, Clone, Copy)]
struct Edge;

impl TimeZone for Edge {
    type Offset = FixedOffset;

    fn from_offset(_: &FixedOffset) -> Edge {
        Edge
    }

    fn offset_from_local_date(&self, local: &NaiveDate) -> LocalResult<FixedOffset> {
        self.offset_from_local_datetime(&local.and_hms_opt(0, 0, 0).unwrap())
    }

    fn offset_from_local_datetime(&self, local: &NaiveDateTime) -> LocalResult<FixedOffset> {
        let (spring, autumn) = (
            at("2026-03-29T01:00:00Z").naive_utc(),
            at("2026-10-25T01:00:00Z").naive_utc(),
        );
        let fits = |seconds: i32| {
            let utc = *local - TimeDelta::seconds(i64::from(seconds));
            let summer = spring <= utc && utc <= autumn;
            let winter = utc <= spring || autumn <= utc;
            (if seconds == 7200 { summer } else { winter })
                .then(|| FixedOffset::east_opt(seconds).unwrap())
        };
        match (fits(7200), fits(3600)) {
            (Some(summer), Some(winter)) => LocalResult::Ambiguous(summer, winter),
            (Some(one), None) | (None, Some(one)) => LocalResult::Single(one),
            (None, None) => LocalResult::None,
        }
    }

    fn offset_from_utc_date(&self, utc: &NaiveDate) -> FixedOffset {
        Summer::offset(&utc.and_hms_opt(0, 0, 0).unwrap())
    }

    fn offset_from_utc_datetime(&self, utc: &NaiveDateTime) -> FixedOffset {
        Summer::offset(utc)
    }
}

/// At the very edge of a change of offset, only an instant the clock shows
/// as the time typed is that time: the hour after the repeated one is not
/// read an hour early, and the first minute the clock skips is refused as
/// the rest of the gap is (§FS-022-deadlines.7.1).
#[test]
fn at_the_edge_of_a_change_only_the_time_the_clock_shows_is_taken() {
    let now = at(NOW);
    assert_eq!(
        When::read("2026-10-25T03:00", now, &Edge),
        Ok(When::At(at("2026-10-25T02:00:00Z")))
    );
    assert_eq!(
        When::read("2026-10-25T02:00", now, &Edge),
        Ok(When::At(at("2026-10-25T00:00:00Z"))),
        "the repeated hour takes the earlier"
    );
    let skipped = When::read("2026-03-29T02:00", now, &Edge).unwrap_err();
    assert!(
        skipped.starts_with("'2026-03-29T02:00' is not a time ephor reads: the clock here skips 02:00 on 2026-03-29"),
        "{skipped}"
    );
    assert_eq!(
        When::read("2026-03-29T03:00", now, &Edge),
        Ok(When::At(at("2026-03-29T01:00:00Z")))
    );
}

/// `D`'s line: one or two pairs, in either order (§FS-022-deadlines.8.2).
#[test]
fn the_prompts_line_reads_one_or_two_pairs() {
    let now = at(NOW);
    let read = |line: &str| Change::read(line, now, &Utc);
    assert_eq!(
        read("hard 2026-12-10T23:59"),
        Ok(Change {
            soft: None,
            hard: Some(When::At(at("2026-12-10T23:59:00Z")))
        })
    );
    assert_eq!(
        read("  hard clear   soft 3d "),
        Ok(Change {
            soft: Some(When::At(at("2026-12-07T10:00:00Z"))),
            hard: Some(When::Clear)
        })
    );
    let refused = "'soft' is not a deadline ephor reads: write soft <when>, hard <when> or both";
    assert_eq!(read("soft"), Err(refused.to_string()));
    assert!(read("").is_err());
    assert!(read("soft 3d soft 4d").is_err(), "one deadline said twice");
    assert!(read("later 3d").is_err());
    assert!(read("soft 3d hard 4d soft 5d").is_err());
    assert_eq!(
        read("soft tomorrow"),
        Err(When::read("tomorrow", now, &Utc).unwrap_err()),
        "a time that does not read says so in its own words"
    );
}

#[test]
fn what_is_due_counts_by_standing() {
    let mut due = Due::default();
    for standing in [
        Standing::HardPassed,
        Standing::SoftPassed,
        Standing::SoftPassed,
        Standing::Ahead,
    ] {
        due.count(standing);
    }
    assert_eq!(due.total(), 3);
    assert_eq!(due.say(), "deadlines: 3 due");
    assert_eq!(
        serde_json::to_value(due).unwrap(),
        json!({ "hard_passed": 1, "hard_near": 0, "soft_passed": 2 })
    );
    assert_eq!(near_default(), TimeDelta::days(3));
}

/// The reader's word as the store keeps it (§FS-022-deadlines.5).
#[test]
fn the_readers_word_is_kept_as_at_or_none() {
    assert_eq!(
        serde_json::to_value(Word::At(at("2026-12-10T22:59:59Z"))).unwrap(),
        json!({ "at": "2026-12-10T22:59:59Z" })
    );
    assert_eq!(
        serde_json::from_value::<Word>(json!({ "none": "2026-12-08T23:59:59Z" })).unwrap(),
        Word::Aside(at("2026-12-08T23:59:59Z"))
    );
}
