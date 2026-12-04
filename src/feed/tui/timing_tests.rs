//! The Timing page over a reading made by hand (§FS-022-deadlines.8): its
//! rows under their headings, the cursor, the empty page, the keys, and the
//! line `D` opens holding.

use std::collections::BTreeMap;

use chrono::{DateTime, FixedOffset, Local, TimeDelta, TimeZone, Utc};
use ratatui::crossterm::event::KeyCode;
use serde_json::json;

use super::*;
use crate::api::timing::{Counts, SetAside, Unreadable};
use crate::deadline::{By, Stated, When};
use crate::feed::tui::Matters;

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 4, 10, 0, 0).unwrap()
}

fn stated(at: DateTime<Utc>, by: By) -> Option<Stated> {
    Some(Stated { at, by })
}

/// One row, deciding by its hard deadline where it has one.
fn row(id: &str, title: &str, group: Group, soft: Option<Stated>, hard: Option<Stated>) -> Row {
    let (deciding, at) = match (group, soft, hard) {
        (Group::SoftPassed, Some(soft), _) => (Which::Soft, soft.at),
        (_, _, Some(hard)) => (Which::Hard, hard.at),
        (_, Some(soft), None) => (Which::Soft, soft.at),
        _ => unreachable!("a row has a deadline"),
    };
    Row {
        id: id.to_string(),
        project: "ephor".to_string(),
        kind: Some("issue".to_string()),
        title: title.to_string(),
        url: None,
        group,
        deciding,
        at,
        left_seconds: (at - now()).num_seconds(),
        left: crate::deadline::left(now(), at),
        soft,
        hard,
        source: None,
        reason: None,
        in_feed: group != Group::NotInFeed,
    }
}

/// Three rows the feed reports, one in each of three groups, and one entry of
/// the reader's whose matter left the feed.
fn reading() -> Timing {
    let rows = vec![
        row(
            "forge:ephor/412",
            "Ship the release notes",
            Group::HardPassed,
            stated(now() - TimeDelta::days(9), By::Source),
            stated(now() - TimeDelta::hours(50), By::Reader),
        ),
        row(
            "forge:ephor/1046",
            "Read front matter as a declaration",
            Group::HardNear,
            None,
            stated(now() + TimeDelta::hours(30), By::Source),
        ),
        row(
            "rhei:pins.3",
            "Move the pin",
            Group::SoftPassed,
            stated(now() - TimeDelta::hours(3), By::Source),
            stated(now() + TimeDelta::days(12), By::Source),
        ),
        row(
            "forge:ephor/377",
            "Retire the old reader",
            Group::NotInFeed,
            None,
            stated(now() + TimeDelta::days(9), By::Reader),
        ),
    ];
    Timing {
        now: now(),
        near: "3d".to_string(),
        counts: Counts {
            hard_passed: 1,
            hard_near: 1,
            soft_passed: 1,
            ahead: 0,
        },
        rows,
        unreadable: Vec::new(),
        set_aside: Vec::new(),
    }
}

fn item(id: &str, title: &str) -> Item {
    Item {
        id: id.to_string(),
        project: "ephor".to_string(),
        source: "forge".to_string(),
        kind: ItemKind::Issue,
        role: None,
        title: title.to_string(),
        url: None,
        state: Some("open".to_string()),
        needs_response: false,
        updated_at: now(),
        raw: json!({}),
    }
}

/// The matters the three rows in the feed lead to.
fn items() -> Matters {
    [
        ("forge:ephor/412", "Ship the release notes"),
        ("forge:ephor/1046", "Read front matter as a declaration"),
        ("rhei:pins.3", "Move the pin"),
    ]
    .into_iter()
    .map(|(id, title)| (("ephor".to_string(), id.to_string()), item(id, title)))
    .collect()
}

fn page() -> TimingScreen {
    TimingScreen::new(reading(), items())
}

/// §FS-022-deadlines.8, §FS-022-deadlines.6.1: the header the command prints,
/// a heading for each group that has rows, in the reading's order, and under
/// each one row per matter laid out from the command's own cells — how long,
/// which, when on the reader's clock, project, kind, title, the other
/// deadline and whose word it is — with the id line left out.
#[test]
fn the_rows_stand_under_their_groups_as_the_command_lays_them_out() {
    let page = page();
    assert_eq!(
        page.title(),
        " ephor — timing   3 due · 4 with a deadline · near is 3d"
    );
    let text = page.text();
    let at = |needle: &str| {
        text.find(needle)
            .unwrap_or_else(|| panic!("{needle:?} missing from:\n{text}"))
    };
    assert!(at("hard deadline passed") < at("Ship the release notes"));
    assert!(at("Ship the release notes") < at("hard deadline near"));
    assert!(at("hard deadline near") < at("Read front matter"));
    assert!(at("Read front matter") < at("soft deadline passed"));
    assert!(at("soft deadline passed") < at("Move the pin"));
    assert!(at("Move the pin") < at("not in the feed"));
    assert!(at("not in the feed") < at("Retire the old reader"));
    assert!(!text.contains("\n ahead"), "no row is ahead:\n{text}");

    let first = text
        .lines()
        .find(|line| line.contains("Ship the release notes"))
        .unwrap();
    let cells = reading().rows[0].cells(now(), &Local);
    assert!(first.starts_with(" ▸ 2d ago    hard  "), "{first}");
    assert!(first.contains(&cells.when), "{first}");
    assert!(
        first.contains("ephor    issue   Ship the release notes"),
        "{first}"
    );
    assert!(
        first.ends_with("  · soft passed 9d ago  (yours)"),
        "{first}"
    );
    let near = text
        .lines()
        .find(|line| line.contains("Read front matter"))
        .unwrap();
    assert!(near.starts_with("   in 30h    hard  "), "{near}");
    assert!(!near.contains("yours"), "the source's word: {near}");
    let soft = text
        .lines()
        .find(|line| line.contains("Move the pin"))
        .unwrap();
    assert!(soft.contains("3h ago    soft  "), "{soft}");
    assert!(soft.ends_with("  · hard in 12d"), "{soft}");
    assert!(!text.contains("forge:ephor/412"), "no id line:\n{text}");
}

/// §FS-022-deadlines.6.4: what a source said that does not read is said
/// after the rows, as the command says it.
#[test]
fn what_a_source_said_that_does_not_read_is_said_after_the_rows() {
    let mut reading = reading();
    reading.unreadable.push(Unreadable {
        id: "rhei:pins.7".to_string(),
        project: "rhei".to_string(),
        which: Which::Hard,
        said: "next tuesday".to_string(),
    });
    let text = TimingScreen::new(reading, items()).text();
    let last = text.lines().last().unwrap();
    assert_eq!(
        last,
        " note: rhei:pins.7 states a hard deadline ephor cannot read: 'next tuesday'"
    );
}

/// §FS-022-deadlines.8.1: `j` and `k`, or the arrows, move, and stop at
/// either end; a fresh reading keeps the cursor on the matter it was on,
/// wherever that matter's row moved to.
#[test]
fn the_cursor_moves_and_stays_on_its_matter_across_a_reading() {
    let mut page = page();
    let on = |page: &TimingScreen| {
        page.text()
            .lines()
            .find(|line| line.starts_with(" ▸"))
            .map(str::to_string)
            .unwrap()
    };
    assert!(on(&page).contains("Ship the release notes"));
    page.handle_key(KeyCode::Char('k'));
    assert!(on(&page).contains("Ship the release notes"), "the top");
    page.handle_key(KeyCode::Char('j'));
    page.handle_key(KeyCode::Down);
    assert!(on(&page).contains("Move the pin"), "{}", page.text());
    page.handle_key(KeyCode::Down);
    page.handle_key(KeyCode::Down);
    assert!(on(&page).contains("Retire the old reader"), "the bottom");
    page.handle_key(KeyCode::Up);
    assert!(on(&page).contains("Move the pin"));

    // Its hard deadline passed while the page was open: the row moved up to
    // the first group, and the cursor went with it.
    let mut moved = reading();
    moved.rows[2].group = Group::HardPassed;
    moved
        .rows
        .sort_by(|a, b| (a.group, a.at).cmp(&(b.group, b.at)));
    page.replace(moved, items());
    assert!(on(&page).contains("Move the pin"), "{}", page.text());
    assert!(
        page.text().find("Move the pin") < page.text().find("hard deadline near"),
        "{}",
        page.text()
    );
}

/// §FS-022-deadlines.8.1: `enter` opens the matter as the overview opens it,
/// a row whose matter left the feed says how its deadline is taken away, and
/// `esc` goes back.
#[test]
fn enter_opens_the_matter_and_a_row_not_in_the_feed_says_so() {
    let mut page = page();
    match page.handle_key(KeyCode::Enter) {
        Action::OpenThread { item, or_url } => {
            assert_eq!(item.id, "forge:ephor/412");
            assert!(or_url, "as the overview's enter does");
        }
        _ => panic!("enter opens the matter"),
    }
    for _ in 0..3 {
        page.handle_key(KeyCode::Char('j'));
    }
    match page.handle_key(KeyCode::Enter) {
        Action::SetMessage(said) => assert_eq!(said, NOT_IN_THE_FEED),
        _ => panic!("a row not in the feed says so"),
    }
    assert!(matches!(page.handle_key(KeyCode::Esc), Action::Back));
}

/// §FS-022-deadlines.8.2: `D` asks about the row's matter; on a row whose
/// matter left the feed, about its id and title, with the reader's word as
/// what is in force, which is all the move reads of it.
#[test]
fn d_asks_about_the_rows_matter_even_where_it_left_the_feed() {
    let mut page = page();
    match page.handle_key(KeyCode::Char('D')) {
        Action::AskDeadline(item) => {
            assert_eq!(item.id, "forge:ephor/412");
            assert_eq!(item.title, "Ship the release notes");
        }
        _ => panic!("D asks"),
    }
    for _ in 0..3 {
        page.handle_key(KeyCode::Char('j'));
    }
    match page.handle_key(KeyCode::Char('D')) {
        Action::AskDeadline(item) => {
            assert_eq!(item.id, "forge:ephor/377");
            assert_eq!(item.title, "Retire the old reader");
            assert_eq!(
                item.deadlines().hard.map(|stated| stated.at),
                Some(now() + TimeDelta::days(9))
            );
        }
        _ => panic!("D asks about a row not in the feed too"),
    }
}

/// §FS-022-deadlines.6: where nothing has a deadline the page says so, under
/// the header that says the same, and its keys act on nothing.
#[test]
fn the_empty_page_says_no_matter_has_a_deadline() {
    let mut page = TimingScreen::new(
        Timing {
            now: now(),
            near: "3d".to_string(),
            counts: Counts::default(),
            rows: Vec::new(),
            unreadable: Vec::new(),
            set_aside: Vec::new(),
        },
        BTreeMap::new(),
    );
    assert_eq!(page.title(), " ephor — timing   no matter has a deadline");
    assert_eq!(page.text().trim(), NOTHING);
    for code in [KeyCode::Char('j'), KeyCode::Enter, KeyCode::Char('D')] {
        assert!(matches!(page.handle_key(code), Action::None));
    }
}

/// §FS-022-deadlines.8.1: the footer names the page's keys, and fits one line
/// of an 80-column terminal.
#[test]
fn the_footer_names_the_pages_keys() {
    let page = page();
    assert_eq!(
        page.footer(),
        " j/k move  enter open  D deadline  r refresh  esc back"
    );
    assert_eq!(super::super::footer::lines(page.footer(), 80).len(), 1);
}

/// §FS-022-deadlines.8.2: the prompt is titled with the matter, says how a
/// time is written, and opens holding what is in force, soft first.
#[test]
fn d_opens_its_prompt_holding_what_is_in_force() {
    let zone = FixedOffset::east_opt(3600).unwrap();
    let mut item = item("forge:ephor/412", "Ship the release notes");
    item.raw = json!({ "deadline": {
        "soft": { "at": "2026-12-08T16:00:00Z", "by": "source" },
        "hard": { "at": "2026-12-10T22:59:59Z", "by": "reader" }
    } });
    assert_eq!(
        in_force_line(&item.deadlines(), &zone),
        "soft 2026-12-08T17:00  hard 2026-12-10"
    );
    let prompt = deadline_prompt(item, "hard 2026-12-10".to_string());
    assert_eq!(prompt.title(), "deadline of Ship the release notes");
    assert_eq!(
        prompt.hint(),
        "soft|hard <when>   2026-12-10 · 2026-12-10T17:00 · 3d · none · clear"
    );
    assert_eq!(prompt.input(), "hard 2026-12-10");
    assert_eq!(in_force_line(&Deadlines::default(), &zone), "");
}

/// §FS-022-deadlines.8.2, §FS-022-deadlines.7.1: the line opened holding what
/// is in force reads back as the same instants, whether it is the end of a
/// day, on the minute, or neither; and sent untouched it is no word of the
/// reader's, so the source's time is not pinned as theirs and nothing moves.
#[test]
fn the_line_opened_reads_back_as_the_same_instants() {
    let zone = FixedOffset::west_opt(5 * 3600).unwrap();
    for (soft, hard) in [
        ("2026-12-09T04:59:59Z", "2026-12-10T22:00:00Z"),
        ("2026-12-08T16:00:30Z", "2026-12-31T23:59:59Z"),
    ] {
        let deadlines = Deadlines {
            soft: stated(soft.parse().unwrap(), By::Source),
            hard: stated(hard.parse().unwrap(), By::Reader),
        };
        let line = in_force_line(&deadlines, &zone);
        let change = Change::read(&line, now(), &zone).unwrap();
        assert_eq!(change.soft, Some(When::At(soft.parse().unwrap())), "{line}");
        assert_eq!(change.hard, Some(When::At(hard.parse().unwrap())), "{line}");
        let sent = untouched_left_out(change, &line, &deadlines, &[], &zone);
        assert!(sent.is_empty(), "{line}: {sent:?}");
    }
}

/// §FS-022-deadlines.8.2: a pair typed beside the one the prompt opened
/// holding is the reader's word and the untouched one is not, so the source's
/// hard deadline is not made the reader's by a soft one added to the line.
#[test]
fn only_what_the_reader_typed_is_sent() {
    let zone = FixedOffset::east_opt(3600).unwrap();
    let opened = Deadlines {
        soft: None,
        hard: stated("2026-12-10T16:00:00Z".parse().unwrap(), By::Source),
    };
    let line = format!("{}  soft 5d", in_force_line(&opened, &zone));
    assert_eq!(line, "hard 2026-12-10T17:00  soft 5d");
    let change = Change::read(&line, now(), &zone).unwrap();
    let sent = untouched_left_out(change, &line, &opened, &[], &zone);
    assert_eq!(sent.hard, None);
    assert_eq!(sent.soft, Some(When::At(now() + TimeDelta::days(5))));
    // A pair the reader changed is theirs, and so is one where nothing was
    // in force when the prompt opened.
    let line = "hard 2026-12-10T18:00";
    let sent = untouched_left_out(
        Change::read(line, now(), &zone).unwrap(),
        line,
        &opened,
        &[],
        &zone,
    );
    assert_eq!(
        sent.hard,
        Some(When::At("2026-12-10T17:00:00Z".parse().unwrap()))
    );
}

/// §FS-022-deadlines.8.2: an instant the clock shows twice is written so that
/// it reads back as itself, the second pass with its offset; and a length
/// set, cut to the second, reads back as itself too.
#[test]
fn a_time_the_clock_shows_twice_is_written_to_read_back_as_itself() {
    let zone = crate::deadline::tests::Summer;
    for (instant, line) in [
        ("2026-10-25T00:30:00Z", "hard 2026-10-25T02:30"),
        ("2026-10-25T01:30:00Z", "hard 2026-10-25T02:30:00+01:00"),
    ] {
        let at: DateTime<Utc> = instant.parse().unwrap();
        let deadlines = Deadlines {
            soft: None,
            hard: stated(at, By::Reader),
        };
        assert_eq!(in_force_line(&deadlines, &zone), line);
        let read = Change::read(line, now(), &zone).unwrap();
        assert_eq!(read.hard, Some(When::At(at)), "{line}");
    }
    let set = now() + TimeDelta::nanoseconds(598_956_161);
    let Ok(When::At(at)) = When::read("3d", set, &zone) else {
        panic!("a length reads");
    };
    let deadlines = Deadlines {
        soft: stated(at, By::Reader),
        hard: None,
    };
    let line = in_force_line(&deadlines, &zone);
    assert_eq!(
        Change::read(&line, set, &zone).unwrap().soft,
        Some(When::At(at)),
        "{line}"
    );
}

/// Two deadlines the reader set aside: one on a matter in the feed, one kept
/// for a matter that left it (§FS-022-deadlines.6.5).
fn set_aside() -> Vec<SetAside> {
    let aside = |id: &str, title: &str, days: i64, in_feed: bool| SetAside {
        id: id.to_string(),
        project: "ephor".to_string(),
        kind: Some("issue".to_string()),
        title: title.to_string(),
        url: None,
        which: Which::Hard,
        at: now() + TimeDelta::days(days),
        left_seconds: days * 86_400,
        left: crate::deadline::left(now(), now() + TimeDelta::days(days)),
        in_feed,
    };
    vec![
        aside("forge:ephor/90", "Only the source speaks", 4, true),
        aside("forge:ephor/91", "Set aside and gone", 6, false),
    ]
}

/// §FS-022-deadlines.6.5, §FS-022-deadlines.8.1: what the reader set aside
/// follows the rows under its heading, laid out as a row is; the cursor
/// reaches each line, `enter` opens a matter in the feed and says how one
/// that left it is taken away, `D` asks about either, and a fresh reading
/// keeps the cursor on the same line.
#[test]
fn what_the_reader_set_aside_follows_the_rows_and_the_cursor_reaches_it() {
    let mut reading = reading();
    reading.set_aside = set_aside();
    let mut items = items();
    items.insert(
        ("ephor".to_string(), "forge:ephor/90".to_string()),
        item("forge:ephor/90", "Only the source speaks"),
    );
    let mut page = TimingScreen::new(reading.clone(), items.clone());
    let text = page.text();
    let heading = text
        .lines()
        .position(|line| line == " set aside")
        .unwrap_or_else(|| panic!("{text}"));
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines[heading - 1].contains("Retire the old reader"),
        "after the rows: {text}"
    );
    assert!(
        lines[heading + 1].starts_with("   in 4d     hard  ")
            && lines[heading + 1].contains("Only the source speaks"),
        "{text}"
    );
    assert!(lines[heading + 2].contains("Set aside and gone"), "{text}");
    for _ in 0..4 {
        page.handle_key(KeyCode::Char('j'));
    }
    let on = |page: &TimingScreen| {
        page.text()
            .lines()
            .find(|line| line.starts_with(" ▸"))
            .map(str::to_string)
            .unwrap()
    };
    assert!(
        on(&page).contains("Only the source speaks"),
        "{}",
        page.text()
    );
    match page.handle_key(KeyCode::Enter) {
        Action::OpenThread { item, .. } => assert_eq!(item.id, "forge:ephor/90"),
        _ => panic!("enter opens the matter"),
    }
    match page.handle_key(KeyCode::Char('D')) {
        Action::AskDeadline(item) => assert_eq!(item.id, "forge:ephor/90"),
        _ => panic!("D asks"),
    }
    page.handle_key(KeyCode::Char('j'));
    page.handle_key(KeyCode::Char('j'));
    assert!(on(&page).contains("Set aside and gone"), "the last line");
    match page.handle_key(KeyCode::Enter) {
        Action::SetMessage(said) => assert_eq!(said, NOT_IN_THE_FEED),
        _ => panic!("a line not in the feed says so"),
    }
    match page.handle_key(KeyCode::Char('D')) {
        Action::AskDeadline(item) => {
            assert_eq!(item.id, "forge:ephor/91");
            assert_eq!(item.title, "Set aside and gone");
            assert!(item.deadlines().is_empty(), "nothing is in force");
        }
        _ => panic!("D asks about a line not in the feed too"),
    }
    let mut again = reading;
    again.rows.remove(0);
    page.replace(again, items);
    assert!(on(&page).contains("Set aside and gone"), "{}", page.text());
}

/// §FS-022-deadlines.8.1: `r` fetches what the sources have now, the refresh
/// every page runs.
#[test]
fn r_refreshes_as_on_the_overview() {
    assert!(matches!(
        page().handle_key(KeyCode::Char('r')),
        Action::Refresh
    ));
}

/// §FS-022-deadlines.8.2: on a matter whose deadline the reader set aside,
/// the line opens holding `none` for it beside what is in force; sent as it
/// opened it changes nothing, and `clear` written over it is sent.
#[test]
fn d_opens_holding_none_for_what_was_set_aside() {
    let zone = FixedOffset::east_opt(3600).unwrap();
    let mut item = item("forge:ephor/90", "Only the source speaks");
    item.raw = json!({
        "soft_deadline": "2026-12-08T16:00:00Z",
        "hard_deadline": "2026-12-14T15:19:00Z",
        "deadline": { "soft": { "at": "2026-12-08T16:00:00Z", "by": "source" } }
    });
    assert_eq!(aside_of(&item), [Which::Hard]);
    let line = opening_line(&item, &zone);
    assert_eq!(line, "soft 2026-12-08T17:00  hard none");
    let sent = untouched_left_out(
        Change::read(&line, now(), &zone).unwrap(),
        &line,
        &item.deadlines(),
        &aside_of(&item),
        &zone,
    );
    assert!(sent.is_empty(), "{sent:?}");
    let line = "soft 2026-12-08T17:00  hard clear";
    let sent = untouched_left_out(
        Change::read(line, now(), &zone).unwrap(),
        line,
        &item.deadlines(),
        &aside_of(&item),
        &zone,
    );
    assert_eq!((sent.soft, sent.hard), (None, Some(When::Clear)));
}

/// The prompt's hint fits the box an 80-column terminal draws, and names
/// every way of writing a time (§FS-022-deadlines.7.1).
#[test]
fn the_hint_fits_an_80_column_prompt() {
    assert!(unicode_width::UnicodeWidthStr::width(HINT) <= 74, "{HINT}");
    for form in ["soft", "hard", "2026-12-10T17:00", "3d", "none", "clear"] {
        assert!(HINT.contains(form), "{form}");
    }
}

/// The rows as `width` by `height` columns draw them, line by line.
fn shown(page: &mut TimingScreen, width: u16, height: u16) -> Vec<String> {
    let mut terminal =
        ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| page.draw(frame, frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    (0..height)
        .map(|y| (0..width).map(|x| buffer[(x, y)].symbol()).collect())
        .collect()
}

/// §FS-022-deadlines.6.1: at 80 columns a row's title gives way so whose
/// word it is stays on screen, however long its title, and however long
/// another row's project.
#[test]
fn at_80_columns_a_long_title_leaves_room_for_whose_word_it_is() {
    let mut reading = reading();
    reading.rows[0].soft = None;
    reading.rows[2].project = "the-organization-wide-release-notes".into();
    reading.rows[0].title = "Ship the release notes for every repository we hold".into();
    reading.rows[1].title = "Read front matter as a declaration, in every reader".into();
    reading.rows[1].hard = stated(now() + TimeDelta::hours(30), By::Reader);
    let mut page = TimingScreen::new(reading, items());
    let shown = shown(&mut page, 80, 12);
    for title in ["Ship the rel", "Read front"] {
        let line = shown
            .iter()
            .find(|line| line.contains(title))
            .unwrap_or_else(|| panic!("{shown:#?}"));
        assert!(line.contains('…'), "{line}");
        assert!(line.trim_end().ends_with("(yours)"), "{line}");
    }
    let near = shown
        .iter()
        .find(|line| line.contains("Read front"))
        .unwrap();
    assert!(
        near.contains(&format!("ephor{}issue", " ".repeat(9))),
        "the project column is at most the command's: {near}"
    );
}

/// §FS-022-deadlines.8.1: the cursor's row is on the page with what belongs to
/// it: back on the first row the page is at its top, the first row of a group
/// shows the heading above it, and the last row brings the notes after the
/// table into view.
#[test]
fn the_page_scrolls_to_what_belongs_to_the_cursors_row() {
    let mut reading = reading();
    reading.unreadable.push(Unreadable {
        id: "rhei:pins.7".to_string(),
        project: "rhei".to_string(),
        which: Which::Hard,
        said: "next tuesday".to_string(),
    });
    let mut page = TimingScreen::new(reading, items());
    shown(&mut page, 100, 6);
    for _ in 0..3 {
        page.handle_key(KeyCode::Char('j'));
    }
    let bottom = shown(&mut page, 100, 6);
    assert!(
        bottom.last().unwrap().contains("note: rhei:pins.7"),
        "{bottom:#?}"
    );
    assert!(
        bottom.iter().any(|line| line.starts_with(" ▸")),
        "{bottom:#?}"
    );
    page.handle_key(KeyCode::Char('k'));
    page.handle_key(KeyCode::Char('k'));
    let group = shown(&mut page, 100, 6);
    let heading = group
        .iter()
        .position(|line| line.starts_with(" hard deadline near"))
        .unwrap_or_else(|| panic!("{group:#?}"));
    assert!(group[heading + 1].starts_with(" ▸"), "{group:#?}");
    page.handle_key(KeyCode::Char('k'));
    let top = shown(&mut page, 100, 6);
    assert_eq!(top[0].trim(), "", "{top:#?}");
    assert!(top[1].starts_with(" hard deadline passed"), "{top:#?}");
}

/// §FS-022-deadlines.8.1: the page keeps the cursor's row on screen when it
/// has a line less to draw in, a message taking that line.
#[test]
fn the_cursors_row_stays_on_a_page_that_shrinks() {
    let mut page = page();
    shown(&mut page, 100, 10);
    for _ in 0..3 {
        page.handle_key(KeyCode::Char('j'));
    }
    for height in [10, 9, 6, 4] {
        let rows = shown(&mut page, 100, height);
        assert!(
            rows.iter().any(|line| line.starts_with(" ▸")),
            "{height}: {rows:#?}"
        );
    }
}

/// §FS-022-deadlines.8.1: at every height down to one line, on every row, the
/// cursor's row is on the page, and frame after frame it stays where it was:
/// a row whose heading and the page's top do not both fit is not scrolled to
/// them on one frame and back to itself on the next.
#[test]
fn the_cursors_row_stands_still_at_every_height() {
    let mut reading = reading();
    reading.unreadable.push(Unreadable {
        id: "rhei:pins.7".to_string(),
        project: "rhei".to_string(),
        which: Which::Hard,
        said: "next tuesday".to_string(),
    });
    for height in 1..=8 {
        for selected in 0..reading.rows.len() {
            let mut page = TimingScreen::new(reading.clone(), items());
            shown(&mut page, 100, height);
            for _ in 0..selected {
                page.handle_key(KeyCode::Char('j'));
            }
            let frames: Vec<_> = (0..3).map(|_| shown(&mut page, 100, height)).collect();
            assert!(
                frames[0].iter().any(|line| line.starts_with(" ▸")),
                "row {selected} at {height} lines: {:#?}",
                frames[0]
            );
            assert!(
                frames.windows(2).all(|pair| pair[0] == pair[1]),
                "row {selected} at {height} lines moves: {frames:#?}"
            );
        }
    }
}

/// The page as a 110-column terminal draws it: a title too long for the
/// room gives way, so the other deadline and whose word it is stay on screen.
#[test]
fn a_long_title_gives_way_so_the_rest_of_the_row_is_seen() {
    let mut reading = reading();
    reading.rows[0].title =
        "Ship the release notes for every repository the organization holds".into();
    let mut page = TimingScreen::new(reading, items());
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(110, 12)).unwrap();
    terminal
        .draw(|frame| page.draw(frame, frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer().clone();
    let shown: Vec<String> = (0..12)
        .map(|y| (0..110).map(|x| buffer[(x, y)].symbol()).collect())
        .collect();
    let first = shown
        .iter()
        .find(|line| line.contains("Ship the release"))
        .unwrap_or_else(|| panic!("{shown:#?}"));
    assert!(first.contains('…'), "{first}");
    assert!(first.trim_end().ends_with("(yours)"), "{first}");
}
