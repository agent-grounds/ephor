//! The Waiting screen over a reading made by hand (§FS-019-waiting).

use std::collections::BTreeMap;
use std::path::PathBuf;

use chrono::Utc;
use ratatui::crossterm::event::KeyCode;
use serde_json::json;

use super::{WaitingScreen, NO_REVIEW, NO_RUN_ID};
use crate::api::views;
use crate::feed::model::{Item, ItemKind};
use crate::feed::tui::Action;

fn matter(id: &str, title: &str) -> Item {
    Item {
        id: id.to_string(),
        project: "widget".to_string(),
        source: "forge".to_string(),
        kind: ItemKind::Issue,
        role: None,
        title: title.to_string(),
        url: None,
        state: Some("open".to_string()),
        needs_response: false,
        updated_at: Utc::now(),
        raw: json!({}),
    }
}

fn gate(ticket: &str, review: Option<&str>) -> views::OnYou {
    views::OnYou {
        kind: "gate",
        ticket: ticket.to_string(),
        title: "Approve the fix for the release gate".to_string(),
        state: "human-gate".to_string(),
        project: "widget".to_string(),
        root: PathBuf::from("/w/widget-7/panta"),
        plan: PathBuf::from("/w/widget-7/panta/widget-7.md"),
        item: review.map(str::to_string),
        matter: review.map(|_| "release-minor fails on push".to_string()),
        waiting_on: None,
        movable: true,
        review: review.map(str::to_string),
        since: None,
        holds: None,
    }
}

fn poll() -> views::OnYou {
    views::OnYou {
        kind: "poll",
        ticket: "widget-9.approve-1".to_string(),
        title: "Approve the plan".to_string(),
        state: "plan-approval".to_string(),
        project: "widget".to_string(),
        root: PathBuf::from("/w/widget-9/panta"),
        plan: PathBuf::from("/w/widget-9/panta/widget-9.md"),
        item: None,
        matter: None,
        waiting_on: Some("author".to_string()),
        movable: false,
        review: None,
        since: None,
        holds: None,
    }
}

fn new_row(id: &str, title: &str) -> views::NewMatter {
    views::NewMatter {
        id: id.to_string(),
        project: "widget".to_string(),
        kind: ItemKind::Issue,
        title: title.to_string(),
        url: None,
        updated_at: Utc::now(),
        unread: true,
        proposal: views::Proposal {
            entry: "fix".to_string(),
            kind: "agent",
            description: "Fix it".to_string(),
            gate: "ready",
            unambiguous: true,
            ..views::Proposal::default()
        },
    }
}

fn running(run: Option<&str>) -> views::RunningRoot {
    views::RunningRoot {
        root: PathBuf::from("/w/widget-3/panta"),
        project: "widget".to_string(),
        item: None,
        matter: Some("Leave a fan-out with a free arm".to_string()),
        plan: Some(PathBuf::from("/w/widget-3/panta/widget-3.md")),
        entry: Some("implement".to_string()),
        branch: Some("fix/issue-3".to_string()),
        tickets: vec![views::RunningTicket {
            ticket: "widget-3.review-1".to_string(),
            title: "Review round 2".to_string(),
            state: Some("review".to_string()),
        }],
        run: run.map(str::to_string),
        started_at: None,
        attach: None,
        paused: None,
    }
}

fn reading(
    on_you: Vec<views::OnYou>,
    new: Vec<views::NewMatter>,
    run: Vec<views::RunningRoot>,
) -> views::Waiting {
    views::Waiting {
        refusal: None,
        on_you,
        new,
        held: Vec::new(),
        running: run,
        queued: Vec::new(),
        adopt: None,
        decided: views::Decided::default(),
        overview: views::Overview {
            matters: 143,
            unread: 12,
            refreshed_at: None,
            monitors: None,
            ..Default::default()
        },
    }
}

/// The three sections in order, each headed by its name and count, with the
/// header counting them and the footer opening on the overview line
/// (§FS-019-waiting.1, §FS-019-waiting.3).
#[test]
fn the_screen_is_three_sections_in_order_under_a_counting_header() {
    let screen = WaitingScreen::new(
        reading(
            vec![gate("widget-7.ask-1", Some("forge:widget/7")), poll()],
            vec![new_row(
                "forge:widget/31",
                "transition refuses a valid Prior",
            )],
            vec![running(Some("3f9a2c"))],
        ),
        BTreeMap::new(),
    );
    assert_eq!(
        screen.title(),
        " ephor — waiting   2 on you · 1 new · 1 running · never refreshed"
    );
    assert!(
        screen
            .footer()
            .starts_with(" overview: 143 matters · 12 changed since you looked"),
        "{}",
        screen.footer()
    );
    let text = screen.text();
    let at = |needle: &str| {
        text.find(needle)
            .unwrap_or_else(|| panic!("{needle} missing from:\n{text}"))
    };
    assert!(at("WAITING ON YOU · 2") < at("NEW · 1"));
    assert!(at("NEW · 1") < at("RUNNING · 1"));
    assert!(at("Approve the fix for the release gate") < at("NEW · 1"));
    assert!(text.contains("human-gate"), "{text}");
    assert!(
        text.contains("waiting on author · not yours to move here"),
        "{text}"
    );
    assert!(text.contains("transition refuses a valid Prior"), "{text}");
    assert!(text.contains("widget-3.review-1 [review]"), "{text}");
    // The running row names the entry that laid the work and its branch
    // (§FS-019-waiting.1.3).
    assert!(text.contains("implement  fix/issue-3"), "{text}");
    assert!(!text.contains(crate::api::waiting::QUIET), "{text}");
}

/// A gate the runtime listed says on its row how long it has waited and what
/// it holds, and an unknown start reads as unknown (§FS-019-waiting.1.1.1).
#[test]
fn a_listed_gate_says_how_long_it_has_waited_and_what_it_holds() {
    let mut old = gate("widget-7.ask-1", None);
    old.since = Some(Some(Utc::now() - chrono::Duration::days(3)));
    old.holds = Some(4);
    let mut unknown = gate("widget-7.ask-2", None);
    unknown.since = Some(None);
    unknown.holds = Some(1);
    let screen = WaitingScreen::new(
        reading(vec![old, unknown], Vec::new(), Vec::new()),
        BTreeMap::new(),
    );
    let text = screen.text();
    assert!(
        text.contains("human-gate · waited 3d · holds 4 tasks"),
        "{text}"
    );
    assert!(
        text.contains("human-gate · waited unknown · holds 1 task"),
        "{text}"
    );
}

/// The header says how old the feed under the reading is, and a run between
/// two turns says so rather than showing nothing (§FS-019-waiting.3,
/// §FS-019-waiting.1.3).
#[test]
fn the_header_says_how_old_the_feed_is_and_a_run_between_turns_says_so() {
    let mut idle = running(Some("3f9a2c"));
    idle.tickets.clear();
    let mut view = reading(Vec::new(), Vec::new(), vec![idle]);
    view.overview.refreshed_at = Some(chrono::Utc::now() - chrono::Duration::minutes(2));
    let screen = WaitingScreen::new(view, BTreeMap::new());
    assert_eq!(
        screen.title(),
        " ephor — waiting   0 on you · 0 new · 1 running · refreshed 2m ago"
    );
    let text = screen.text();
    assert!(text.contains("between turns"), "{text}");

    // On a narrow screen the title gives way, and the facts after it stay.
    let long = "A title long enough to run well past the edge of any screen it is drawn on";
    let mut far = running(Some("3f9a2c"));
    far.matter = Some(long.to_string());
    far.tickets.clear();
    let mut narrow = WaitingScreen::new(
        reading(Vec::new(), vec![new_row("forge:widget/9", long)], vec![far]),
        BTreeMap::new(),
    );
    narrow.width = 100;
    let text = narrow.text();
    for line in text.lines() {
        assert!(unicode_width::UnicodeWidthStr::width(line) <= 100, "{line}");
    }
    assert!(text.contains("…   → fix"), "{text}");
    assert!(
        text.contains("…   implement  fix/issue-3   between turns"),
        "{text}"
    );

    // Under a minute it is `just now`, never `now ago`.
    let mut fresh = reading(Vec::new(), Vec::new(), Vec::new());
    fresh.overview.refreshed_at = Some(chrono::Utc::now());
    assert!(WaitingScreen::new(fresh, BTreeMap::new())
        .title()
        .ends_with("· refreshed just now"),);
}

/// With nothing on the reader and nothing new, the screen says so and still
/// shows what is running and what is held; the overview line stays in the
/// footer (§FS-019-waiting.2).
#[test]
fn an_empty_screen_is_an_answer_that_still_shows_running() {
    let mut view = reading(Vec::new(), Vec::new(), vec![running(None)]);
    view.held = vec![views::HeldMatter {
        id: "forge:widget/88".to_string(),
        project: "widget".to_string(),
        kind: ItemKind::Issue,
        title: "Rename the lock".to_string(),
        label: "human-discussion".to_string(),
    }];
    view.decided = views::Decided {
        laid: 5,
        dismissed: 1,
    };
    let screen = WaitingScreen::new(view, BTreeMap::new());
    let text = screen.text();
    assert!(
        text.starts_with(&format!(
            "  {} No gate is open and every matter not held has work laid or a recorded decision.",
            crate::api::waiting::QUIET
        )),
        "{text}"
    );
    assert!(
        text.contains("decided today: 5 laid · 1 needs no work"),
        "{text}"
    );
    assert!(text.contains("WAITING ON YOU · 0"), "{text}");
    assert!(
        text.contains("1 matter is held, and offered nothing: Rename the lock (human-discussion)"),
        "{text}"
    );
    assert!(text.contains("RUNNING · 1"), "{text}");
    assert!(screen.footer().contains("overview: 143 matters"));
}

/// Where the runtime cannot run anything, its sentence stands in for the
/// empty sections it would have filled (§FS-019-waiting.2).
#[test]
fn a_refusal_stands_in_for_the_sections_the_runtime_fills() {
    let mut view = reading(
        Vec::new(),
        vec![new_row("forge:widget/31", "A new one")],
        Vec::new(),
    );
    view.refusal = Some("Nothing can run here: the runner is not on PATH".to_string());
    let text = WaitingScreen::new(view, BTreeMap::new()).text();
    assert_eq!(
        text.matches("Nothing can run here").count(),
        2,
        "once under each section it empties:\n{text}"
    );
    assert!(text.contains("A new one"), "{text}");
}

/// Enter does what the row is (§FS-019-waiting.4): a gate opens its review,
/// a gate no matter on the feed is about says so, a poll with no matter
/// reads its plan, a new matter is processed and `l` opens it as the overview
/// opens it (§FS-019-waiting.7.1), and a run
/// attaches — or says it left nothing to attach to. Esc on the floor does
/// nothing, and q leaves.
#[test]
fn enter_does_what_the_row_is() {
    let reviewed = matter("forge:widget/7", "release-minor fails on push");
    let fresh = matter("forge:widget/31", "transition refuses a valid Prior");
    let items = BTreeMap::from([
        (
            (reviewed.project.clone(), reviewed.id.clone()),
            reviewed.clone(),
        ),
        ((fresh.project.clone(), fresh.id.clone()), fresh.clone()),
    ]);
    let mut screen = WaitingScreen::new(
        reading(
            vec![
                gate("widget-7.ask-1", Some("forge:widget/7")),
                gate("loose-1.ask-1", None),
                poll(),
            ],
            vec![new_row(
                "forge:widget/31",
                "transition refuses a valid Prior",
            )],
            vec![running(Some("3f9a2c")), running(None)],
        ),
        items,
    );

    match screen.handle_key(KeyCode::Enter) {
        Action::OpenGateBrief { item, ticket } => {
            assert_eq!(item.id, "forge:widget/7");
            assert_eq!(ticket, "widget-7.ask-1");
        }
        _ => panic!("a gate opens its review, or its form where it has one"),
    }
    screen.handle_key(KeyCode::Char('j'));
    match screen.handle_key(KeyCode::Enter) {
        Action::SetMessage(says) => assert_eq!(says, NO_REVIEW),
        _ => panic!("a gate with no matter says so"),
    }
    match screen.handle_key(KeyCode::Char('e')) {
        Action::ReadPlan(plan) => assert_eq!(plan, PathBuf::from("/w/widget-7/panta/widget-7.md")),
        _ => panic!("e reads the plan behind a gate"),
    }
    screen.handle_key(KeyCode::Down);
    match screen.handle_key(KeyCode::Enter) {
        Action::ReadPlan(plan) => assert_eq!(plan, PathBuf::from("/w/widget-9/panta/widget-9.md")),
        _ => panic!("a poll with no matter reads its plan"),
    }
    screen.handle_key(KeyCode::Char('j'));
    match screen.handle_key(KeyCode::Enter) {
        Action::ProcessMatter {
            item,
            entry,
            choosing,
        } => {
            assert_eq!(item.id, fresh.id);
            assert_eq!(entry, None, "the proposal, not a pick");
            assert!(!choosing);
        }
        _ => panic!("a new matter is processed (§FS-019-waiting.7.1)"),
    }
    match screen.handle_key(KeyCode::Char('l')) {
        Action::OpenThread { item, or_url } => {
            assert_eq!(item.id, fresh.id);
            assert!(or_url);
        }
        _ => panic!("l opens a new matter as the overview opens it"),
    }
    screen.handle_key(KeyCode::Char('j'));
    match screen.handle_key(KeyCode::Enter) {
        Action::AttachRun { id, root } => {
            assert_eq!(id, "3f9a2c");
            assert_eq!(root, PathBuf::from("/w/widget-3/panta"));
        }
        _ => panic!("a running row attaches"),
    }
    screen.handle_key(KeyCode::Char('G'));
    match screen.handle_key(KeyCode::Enter) {
        Action::SetMessage(says) => assert_eq!(says, NO_RUN_ID),
        _ => panic!("a run with no id says so"),
    }
    assert!(matches!(screen.handle_key(KeyCode::Esc), Action::None));
    assert!(matches!(
        screen.handle_key(KeyCode::Char('q')),
        Action::Quit
    ));
    assert!(matches!(
        screen.handle_key(KeyCode::Char('r')),
        Action::Refresh
    ));
}

/// A reading taken again keeps the cursor on the row it was on, whatever
/// appeared above it (§FS-005-dispatch.15.1).
#[test]
fn a_fresh_reading_keeps_the_cursor_on_its_row() {
    let mut screen = WaitingScreen::new(
        reading(
            vec![gate("widget-7.ask-1", None)],
            vec![new_row("forge:widget/31", "Thirty-one")],
            Vec::new(),
        ),
        BTreeMap::new(),
    );
    screen.handle_key(KeyCode::Char('j'));
    screen.replace(
        reading(
            vec![gate("widget-6.ask-1", None), gate("widget-7.ask-1", None)],
            vec![
                new_row("forge:widget/32", "Thirty-two"),
                new_row("forge:widget/31", "Thirty-one"),
            ],
            Vec::new(),
        ),
        BTreeMap::new(),
    );
    let text = screen.text();
    let cursor = text
        .lines()
        .find(|line| line.contains('▸'))
        .unwrap_or_else(|| panic!("no cursor in:\n{text}"));
    assert!(cursor.contains("Thirty-one"), "{cursor}");
}

/// A few held matters are named on their line; more than a line has room for
/// are counted by the label that holds them, and the command lists each
/// (§FS-019-waiting.1.2).
#[test]
fn many_held_matters_are_counted_by_the_label_that_holds_them() {
    let held = |n: usize, label: &str| views::HeldMatter {
        id: format!("forge:widget/{n}"),
        project: "widget".to_string(),
        kind: ItemKind::Issue,
        title: format!("Held {n}"),
        label: label.to_string(),
    };
    let mut view = reading(Vec::new(), Vec::new(), Vec::new());
    view.held = (1..=4).map(|n| held(n, "human-discussion")).collect();
    view.held.push(held(5, "on-hold"));
    let text = WaitingScreen::new(view, BTreeMap::new()).text();
    assert!(
        text.contains(
            "5 matters are held, and offered nothing: 4 by human-discussion · 1 by on-hold"
        ),
        "{text}"
    );
    assert!(!text.contains("Held 1"), "{text}");
}

/// Before the first reading lands the screen says it is reading, and shows
/// neither the quiet sentence nor an empty section: those are answers, and
/// there is none yet (§FS-019-waiting.2). The first reading replaces it.
#[test]
fn a_screen_not_yet_read_says_so_rather_than_nothing() {
    let mut screen = WaitingScreen::pending();
    assert!(!screen.is_read());
    let text = screen.text();
    assert!(text.contains(super::READING), "{text}");
    assert!(!text.contains(crate::api::waiting::QUIET), "{text}");
    assert!(!text.contains("WAITING ON YOU"), "{text}");
    assert!(!screen.title().contains("0 on you"), "{}", screen.title());
    assert!(
        !screen.footer().contains("overview:"),
        "{}",
        screen.footer()
    );

    screen.replace(reading(Vec::new(), Vec::new(), Vec::new()), BTreeMap::new());
    assert!(screen.is_read());
    assert!(screen.text().contains(crate::api::waiting::QUIET));
}

/// A new row says what processing it would do; `a` picks another workflow,
/// `x` asks why it needs none, and `A` previews every unambiguous row
/// (§FS-019-waiting.7.1, §FS-019-waiting.7.3, §FS-019-waiting.7.4,
/// §FS-019-waiting.7.5). Off a new row the three keys do nothing of the kind.
#[test]
fn a_new_row_proposes_and_its_keys_process_it() {
    let fresh = matter("forge:widget/31", "transition refuses a valid Prior");
    let items = BTreeMap::from([((fresh.project.clone(), fresh.id.clone()), fresh.clone())]);
    let mut wants = new_row("forge:widget/32", "Wants an input");
    wants.proposal = views::Proposal {
        entry: "review-change".to_string(),
        kind: "workflow",
        gate: "ready",
        refusal: Some("it still wants change_ref".to_string()),
        ..views::Proposal::default()
    };
    let mut screen = WaitingScreen::new(
        reading(
            vec![gate("widget-7.ask-1", None)],
            vec![
                new_row("forge:widget/31", "transition refuses a valid Prior"),
                wants,
            ],
            Vec::new(),
        ),
        items,
    );
    let text = screen.text();
    assert!(text.contains("→ fix"), "{text}");
    assert!(
        text.contains("→ review-change · it still wants change_ref"),
        "{text}"
    );
    assert!(
        screen.footer().contains("A process all"),
        "{}",
        screen.footer()
    );

    // On the gate, a and x are not processing.
    assert!(!matches!(
        screen.handle_key(KeyCode::Char('x')),
        Action::DismissMatter(_)
    ));
    screen.handle_key(KeyCode::Char('j'));
    match screen.handle_key(KeyCode::Char('a')) {
        Action::ProcessMatter { item, choosing, .. } => {
            assert_eq!(item.id, fresh.id);
            assert!(choosing, "a opens the chooser");
        }
        _ => panic!("a picks another workflow"),
    }
    match screen.handle_key(KeyCode::Char('x')) {
        Action::DismissMatter(item) => assert_eq!(item.id, fresh.id),
        _ => panic!("x records that it needs none"),
    }
    assert!(matches!(
        screen.handle_key(KeyCode::Char('A')),
        Action::PreviewProcessAll
    ));
    // A row whose matter left the feed since the reading says so.
    screen.handle_key(KeyCode::Char('j'));
    match screen.handle_key(KeyCode::Enter) {
        Action::SetMessage(says) => assert_eq!(says, super::LEFT_THE_FEED),
        _ => panic!("a row with no matter says so"),
    }
}

/// §FS-022-deadlines.8.2: `D` asks for the deadline of the matter a row is
/// about, on a gate, a new row and a running row alike; a row about no matter
/// says so, and one whose matter left the feed says that.
#[test]
fn d_asks_for_the_deadline_of_the_rows_matter() {
    let reviewed = matter("forge:widget/7", "release-minor fails on push");
    let fresh = matter("forge:widget/31", "transition refuses a valid Prior");
    let worked = matter("forge:widget/3", "Leave a fan-out with a free arm");
    let items = BTreeMap::from([
        (
            (reviewed.project.clone(), reviewed.id.clone()),
            reviewed.clone(),
        ),
        ((fresh.project.clone(), fresh.id.clone()), fresh.clone()),
        ((worked.project.clone(), worked.id.clone()), worked.clone()),
    ]);
    let mut run = running(None);
    run.item = Some(worked.id.clone());
    let mut screen = WaitingScreen::new(
        reading(
            vec![gate("widget-7.ask-1", Some("forge:widget/7")), poll()],
            vec![
                new_row("forge:widget/31", "transition refuses a valid Prior"),
                new_row("forge:widget/32", "Left the feed"),
            ],
            vec![run, running(Some("d3bd48"))],
        ),
        items,
    );
    let mut asked = Vec::new();
    for _ in 0..6 {
        asked.push(match screen.handle_key(KeyCode::Char('D')) {
            Action::AskDeadline(item) => item.id,
            Action::SetMessage(says) => says,
            _ => panic!("D asks or says why not"),
        });
        screen.handle_key(KeyCode::Char('j'));
    }
    assert_eq!(
        asked,
        [
            reviewed.id.as_str(),
            super::NO_MATTER,
            fresh.id.as_str(),
            super::LEFT_THE_FEED,
            worked.id.as_str(),
            super::NO_MATTER,
        ]
    );
}

/// §FS-022-deadlines.8.2: where two projects report a matter under one id,
/// `D` on each project's row asks about that project's matter, never the
/// other's.
#[test]
fn d_asks_about_the_rows_own_projects_matter_where_two_report_one_id() {
    let ours = matter("forge:widget/31", "transition refuses a valid Prior");
    let mut theirs = ours.clone();
    theirs.project = "gadget".to_string();
    theirs.title = "the same issue, watched by gadget".to_string();
    let items = BTreeMap::from([
        ((ours.project.clone(), ours.id.clone()), ours.clone()),
        ((theirs.project.clone(), theirs.id.clone()), theirs.clone()),
    ]);
    let mut second = new_row("forge:widget/31", "the same issue, watched by gadget");
    second.project = "gadget".to_string();
    let mut screen = WaitingScreen::new(
        reading(
            Vec::new(),
            vec![
                new_row("forge:widget/31", "transition refuses a valid Prior"),
                second,
            ],
            Vec::new(),
        ),
        items,
    );
    let mut asked = Vec::new();
    for _ in 0..2 {
        match screen.handle_key(KeyCode::Char('D')) {
            Action::AskDeadline(item) => asked.push((item.project, item.title)),
            _ => panic!("D asks"),
        }
        screen.handle_key(KeyCode::Char('j'));
    }
    assert_eq!(
        asked,
        [
            ("widget".to_string(), ours.title),
            ("gadget".to_string(), theirs.title),
        ]
    );
}

/// With no new row, `A` says there is nothing to process rather than opening
/// an empty preview (§FS-019-waiting.7.5).
#[test]
fn process_all_with_nothing_new_says_so() {
    let mut screen = WaitingScreen::new(
        reading(vec![gate("widget-7.ask-1", None)], Vec::new(), Vec::new()),
        BTreeMap::new(),
    );
    match screen.handle_key(KeyCode::Char('A')) {
        Action::SetMessage(says) => assert!(says.contains("Nothing new"), "{says}"),
        _ => panic!("nothing to preview"),
    }
}

/// Work laid and waiting for a slot is one line under Running, with the
/// admission's reason; a proposal confirmed often enough names the setting
/// that would do it without the reader, in the footer (§FS-019-waiting.7.6,
/// §FS-019-waiting.7.7).
#[test]
fn queued_work_and_the_adopt_sentence_are_shown() {
    let mut view = reading(Vec::new(), Vec::new(), vec![running(None)]);
    view.queued = vec![views::QueuedMatter {
        id: "forge:widget/44".to_string(),
        project: "widget".to_string(),
        title: "Queued".to_string(),
        at: Utc::now(),
        says: Some("global work.max_active 1 is full".to_string()),
    }];
    view.adopt = Some(
        "fix-gate confirmed for 3 pull requests · \"autorun\": true on fix-gate would do it \
         without you"
            .to_string(),
    );
    let screen = WaitingScreen::new(view, BTreeMap::new());
    let text = screen.text();
    assert!(
        text.contains("queued 1 · widget/44 · global work.max_active 1 is full"),
        "{text}"
    );
    assert!(text.find("RUNNING · 1") < text.find("queued 1"), "{text}");
    assert!(
        screen
            .footer()
            .starts_with(" fix-gate confirmed for 3 pull requests"),
        "{}",
        screen.footer()
    );
}

/// §FS-021-monitors.20.1: where a watched project has a status, the overview
/// line counts the statuses, `down` and `unknown` always and `overdue` only
/// when it is not zero.
#[test]
fn the_overview_line_counts_the_statuses() {
    let mut view = reading(Vec::new(), Vec::new(), Vec::new());
    assert_eq!(
        view.overview_line(),
        "overview: 143 matters · 12 changed since you looked"
    );
    view.overview.monitors = Some(crate::monitors::counts::Counts {
        down: 1,
        unknown: 2,
        overdue: 1,
    });
    assert_eq!(
        view.overview_line(),
        "overview: 143 matters · 12 changed since you looked   \
         monitors: 1 down · 2 unknown · 1 overdue"
    );
}

/// §FS-021-monitors.20.1: on the screen the footer adds `M opens them` after
/// the monitors' segment, and only where there is one.
#[test]
fn the_footer_says_m_opens_the_monitors() {
    let mut view = reading(Vec::new(), Vec::new(), Vec::new());
    let screen = WaitingScreen::new(view.clone(), BTreeMap::new());
    assert!(
        !screen.footer().contains("M opens them"),
        "{}",
        screen.footer()
    );
    view.overview.monitors = Some(crate::monitors::counts::Counts {
        down: 1,
        unknown: 0,
        overdue: 0,
    });
    let screen = WaitingScreen::new(view, BTreeMap::new());
    assert!(
        screen
            .footer()
            .contains("monitors: 1 down · 0 unknown   M opens them   T timing  O overview"),
        "{}",
        screen.footer()
    );
}

/// A paused run keeps its row in Running, marked as paused and saying what it
/// waits on and when it next looks where a run between turns says so, and the
/// header and the section count the paused apart (§FS-019-waiting.1.3.1,
/// §FS-019-waiting.3).
#[test]
fn a_paused_run_says_what_it_waits_on_and_the_header_counts_it_apart() {
    let mut paused = running(Some("d3bd48"));
    paused.tickets.clear();
    paused.root = PathBuf::from("/w/widget-4/panta");
    paused.paused = Some(views::Paused {
        says: "stale words the screen does not draw".to_string(),
        waits: vec![views::PausedWait {
            ticket: "widget-4.ticket.ship".to_string(),
            task: "ship".to_string(),
            state: "holding".to_string(),
            kind: "poll",
            waiting_on: Some("a release tag".to_string()),
            next_attempt_at: None,
        }],
        next_look_at: Some(Utc::now() + chrono::Duration::seconds(26 * 60 + 30)),
    });
    let screen = WaitingScreen::new(
        reading(Vec::new(), Vec::new(), vec![running(None), paused]),
        BTreeMap::new(),
    );
    assert_eq!(
        screen.title(),
        " ephor — waiting   0 on you · 0 new · 1 running · 1 paused · never refreshed"
    );
    let text = screen.text();
    assert!(
        text.contains("RUNNING · 1 · PAUSED · 1   enter attach"),
        "{text}"
    );
    let row = text
        .lines()
        .find(|line| line.contains("paused ·"))
        .unwrap_or_else(|| panic!("no paused row in:\n{text}"));
    assert!(row.contains("⏸ "), "{row}");
    assert!(
        row.ends_with(
            "implement  fix/issue-3   paused · waiting on a release tag (ship) · next look in 26m"
        ),
        "{row}"
    );
    assert!(!text.contains("stale words"), "{text}");
    assert!(!text.contains("between turns"), "{text}");
}

/// A paused row drawn after its next look has come reads as the run about to
/// take a turn that it is, and the header and the section count it running
/// again: no frame says a next look that has passed (§FS-019-waiting.1.3.1).
#[test]
fn a_paused_run_whose_next_look_has_come_is_between_turns_again() {
    let mut paused = running(Some("d3bd48"));
    paused.tickets.clear();
    paused.paused = Some(views::Paused {
        says: "paused · waiting on a release tag (ship) · next look in 1s".to_string(),
        waits: vec![views::PausedWait {
            ticket: "widget-4.ticket.ship".to_string(),
            task: "ship".to_string(),
            state: "holding".to_string(),
            kind: "poll",
            waiting_on: Some("a release tag".to_string()),
            next_attempt_at: None,
        }],
        next_look_at: Some(Utc::now() - chrono::Duration::seconds(5)),
    });
    let screen = WaitingScreen::new(
        reading(Vec::new(), Vec::new(), vec![paused]),
        BTreeMap::new(),
    );
    assert_eq!(
        screen.title(),
        " ephor — waiting   0 on you · 0 new · 1 running · never refreshed"
    );
    let text = screen.text();
    assert!(text.contains("RUNNING · 1   enter attach"), "{text}");
    assert!(text.contains("between turns"), "{text}");
    assert!(!text.contains("paused"), "{text}");
    assert!(!text.contains("next look"), "{text}");
}
