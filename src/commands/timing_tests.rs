//! The timing reading as the command lays it out (§FS-022-deadlines.6): its
//! header, a heading per group, each row's columns and the id below it, the
//! sentence where nothing has a deadline, and the notes after the table.

use chrono::TimeDelta;

use super::*;
use crate::api::timing::{Counts, Group, Row, SetAside, Unreadable};
use crate::deadline::{By, Stated, Which};

fn now() -> DateTime<Utc> {
    "2026-12-04T10:00:00Z".parse().unwrap()
}

fn at(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

fn stated(text: &str, by: By) -> Option<Stated> {
    Some(Stated { at: at(text), by })
}

/// A row as the reading builds it, deciding on `which` at its time.
fn row(
    id: &str,
    (project, kind, title): (&str, &str, &str),
    group: Group,
    which: Which,
    soft: Option<Stated>,
    hard: Option<Stated>,
) -> Row {
    let at = match which {
        Which::Soft => soft,
        Which::Hard => hard,
    }
    .expect("the deciding deadline stands")
    .at;
    Row {
        id: id.to_string(),
        project: project.to_string(),
        kind: Some(kind.to_string()),
        title: title.to_string(),
        url: None,
        group,
        deciding: which,
        at,
        left_seconds: (at - now()).num_seconds(),
        left: crate::deadline::left(now(), at),
        soft,
        hard,
        source: None,
        reason: None,
        in_feed: !matches!(group, Group::NotInFeed),
    }
}

/// One row in every group, the reader's word on some and the source's on the
/// others, and one value a source stated that does not read.
fn reading() -> Timing {
    Timing {
        now: now(),
        near: "3d".to_string(),
        counts: Counts {
            hard_passed: 1,
            hard_near: 1,
            soft_passed: 1,
            ahead: 1,
        },
        rows: vec![
            row(
                "github-issues:acme/widget#412",
                ("widget", "issue", "Ship the release notes"),
                Group::HardPassed,
                Which::Hard,
                stated("2026-11-25T23:59:59Z", By::Source),
                stated("2026-12-02T08:00:00Z", By::Reader),
            ),
            Row {
                reason: Some("milestone v0.9".to_string()),
                ..row(
                    "github-prs:acme/gadget#46",
                    ("gadget", "pr", "Read front matter"),
                    Group::HardNear,
                    Which::Hard,
                    None,
                    stated("2026-12-06T12:00:00Z", By::Source),
                )
            },
            row(
                "rhei:pins.3",
                ("rhei", "task", "Move the pin"),
                Group::SoftPassed,
                Which::Soft,
                stated("2026-12-04T07:00:00Z", By::Source),
                stated("2026-12-16T10:00:00Z", By::Source),
            ),
            row(
                "github-issues:acme/widget#88",
                ("widget", "issue", "Count generated files apart"),
                Group::Ahead,
                Which::Soft,
                stated("2026-12-09T12:00:00Z", By::Reader),
                None,
            ),
            row(
                "github-issues:acme/widget#377",
                ("widget", "issue", "Retire the old reader"),
                Group::NotInFeed,
                Which::Hard,
                None,
                stated("2026-12-13T23:59:00Z", By::Reader),
            ),
            row(
                "github-issues:acme/widget#5",
                ("widget", "issue", "Shipped already"),
                Group::Ended,
                Which::Hard,
                None,
                stated("2026-11-20T10:00:00Z", By::Source),
            ),
        ],
        unreadable: vec![Unreadable {
            id: "rhei:pins.7".to_string(),
            project: "rhei".to_string(),
            which: Which::Hard,
            said: "next tuesday".to_string(),
        }],
        set_aside: vec![SetAside {
            id: "github-issues:acme/widget#90".to_string(),
            project: "widget".to_string(),
            kind: Some("issue".to_string()),
            title: "Only the source speaks".to_string(),
            url: None,
            which: Which::Hard,
            at: at("2026-12-14T15:19:00Z"),
            left_seconds: (at("2026-12-14T15:19:00Z") - now()).num_seconds(),
            left: "in 11d".to_string(),
            in_feed: true,
        }],
    }
}

/// §FS-022-deadlines.6, §FS-022-deadlines.6.1: the header counts what is
/// listed; each group is headed and in order; a row says how long is left,
/// which deadline, its time on the reader's clock, the project, the kind and
/// the title, then the other deadline, `(yours)` where the deciding one is
/// the reader's word, and why the source states its date where it says; the
/// id is on the line below; what the reader set aside
/// follows the rows, laid out as they are (§FS-022-deadlines.6.5); and the
/// notes come after the table (§FS-022-deadlines.6.4).
#[test]
fn every_group_is_headed_and_its_rows_laid_out_in_columns() {
    let lines = lines(&reading(), now(), &Utc, &Style::colored(false));
    let expected = [
        "ephor — timing   3 due · 5 with a deadline · near is 3d",
        "",
        "hard deadline passed",
        "  2d ago    hard  Dec 2 08:00   widget        issue   Ship the release notes  · soft passed 8d ago  (yours)",
        "            github-issues:acme/widget#412",
        "hard deadline near",
        "  in 3d     hard  Dec 6 12:00   gadget        pr      Read front matter  · milestone v0.9",
        "            github-prs:acme/gadget#46",
        "soft deadline passed",
        "  3h ago    soft  Dec 4 07:00   rhei          task    Move the pin  · hard in 12d",
        "            rhei:pins.3",
        "ahead",
        "  in 6d     soft  Dec 9 12:00   widget        issue   Count generated files apart  (yours)",
        "            github-issues:acme/widget#88",
        "not in the feed",
        "  in 10d    hard  Dec 13 23:59  widget        issue   Retire the old reader  (yours)",
        "            github-issues:acme/widget#377",
        "ended",
        "  14d ago   hard  Nov 20 10:00  widget        issue   Shipped already",
        "            github-issues:acme/widget#5",
        "set aside",
        "  in 11d    hard  Dec 14 15:19  widget        issue   Only the source speaks",
        "            github-issues:acme/widget#90",
        "",
        "note: rhei:pins.7 states a hard deadline ephor cannot read: 'next tuesday'",
    ];
    assert_eq!(lines, expected, "{lines:#?}");
}

/// §FS-022-deadlines.6.1: the time is said on the reader's clock, not in UTC.
#[test]
fn a_time_is_said_on_the_readers_clock() {
    let east = chrono::FixedOffset::east_opt(2 * 3600).unwrap();
    let lines = lines(&reading(), now(), &east, &Style::colored(false));
    assert!(
        lines
            .iter()
            .any(|line| line.contains("  Dec 2 10:00   widget")),
        "{lines:#?}"
    );
}

/// §FS-022-deadlines.6: where nothing has a deadline the reading is one
/// sentence, and a value that does not read is still noted after it
/// (§FS-022-deadlines.6.4), and what the reader set aside still listed
/// (§FS-022-deadlines.6.5).
#[test]
fn nothing_with_a_deadline_is_one_sentence() {
    let mut empty = reading();
    empty.rows.clear();
    empty.counts = Counts::default();
    empty.unreadable.clear();
    empty.set_aside.clear();
    assert_eq!(
        lines(&empty, now(), &Utc, &Style::colored(false)),
        ["ephor — timing   no matter has a deadline"]
    );
    empty.unreadable = reading().unreadable;
    assert_eq!(
        lines(&empty, now(), &Utc, &Style::colored(false)),
        [
            "ephor — timing   no matter has a deadline",
            "",
            "note: rhei:pins.7 states a hard deadline ephor cannot read: 'next tuesday'",
        ]
    );
    empty.unreadable.clear();
    empty.set_aside = reading().set_aside;
    assert_eq!(
        lines(&empty, now(), &Utc, &Style::colored(false)),
        [
            "ephor — timing   no matter has a deadline",
            "",
            "set aside",
            "  in 11d    hard  Dec 14 15:19  widget        issue   Only the source speaks",
            "            github-issues:acme/widget#90",
        ]
    );
}

/// §FS-022-deadlines.6.1: a terminal shows the id dim, and only the id: the
/// row is the same text either way.
#[test]
fn the_id_is_dim_where_colour_is_wanted() {
    let plain = lines(&reading(), now(), &Utc, &Style::colored(false));
    let colored = lines(&reading(), now(), &Utc, &Style::colored(true));
    assert_eq!(
        colored[4],
        format!(
            "{}\x1b[2mgithub-issues:acme/widget#412\x1b[0m",
            " ".repeat(12)
        )
    );
    for (plain, colored) in plain.iter().zip(&colored) {
        assert_eq!(
            colored.replace("\x1b[2m", "").replace("\x1b[0m", ""),
            *plain
        );
    }
}

/// A project or a kind wider than its column pushes the title along and
/// keeps two spaces before it, rather than running into it.
#[test]
fn a_wide_cell_never_runs_into_the_next() {
    let mut wide = reading();
    wide.rows.truncate(1);
    wide.rows[0].project = "a-project-named-at-length".to_string();
    wide.rows[0].kind = Some("message".to_string());
    wide.rows[0].at = now() - TimeDelta::days(400);
    wide.rows[0].left = crate::deadline::left(now(), wide.rows[0].at);
    let lines = lines(&wide, now(), &Utc, &Style::colored(false));
    assert!(lines[3].starts_with("  400d ago  hard  "), "{:?}", lines[3]);
    assert!(
        lines[3].contains("a-project-named-at-length  message  Ship the release notes"),
        "{:?}",
        lines[3]
    );
}
