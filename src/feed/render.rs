//! Plain-text rendering for `ephor status` and `ephor feed`, in the same aligned
//! style as `ephor list`. ANSI color only on a tty, honoring NO_COLOR.

use std::io::IsTerminal;

use chrono::{DateTime, Utc};

use crate::deadline::{Clock, Standing};
use crate::feed::cache::{is_unread_at, ProjectFeed, Seen};
use crate::feed::model::{Item, ItemKind};

pub struct Style {
    color: bool,
}

impl Style {
    pub fn detect() -> Self {
        Style {
            color: std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none(),
        }
    }

    fn paint(&self, code: &str, text: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }

    /// A style that paints, or one that never does, whatever stdout is.
    pub fn colored(color: bool) -> Self {
        Style { color }
    }

    pub fn red(&self, text: &str) -> String {
        self.paint("31", text)
    }

    pub fn green(&self, text: &str) -> String {
        self.paint("32", text)
    }

    pub fn amber(&self, text: &str) -> String {
        self.paint("33", text)
    }

    /// Bold that holds over what is painted inside it: an inner reset ends
    /// every attribute, bold among them, so bold is opened again after each.
    pub fn bold(&self, text: &str) -> String {
        self.paint("1", &text.replace("\x1b[0m", "\x1b[0m\x1b[1m"))
    }

    pub fn dim(&self, text: &str) -> String {
        self.paint("2", text)
    }
}

/// How long something took, in the shortest reading that is still true
/// (§FS-005-dispatch.18). Unlike [`age`], seconds are worth printing here: a
/// job that ran for forty seconds ran for forty seconds, and "now" would be
/// the one thing it is not.
pub fn span(seconds: i64) -> String {
    let seconds = seconds.max(0);
    if seconds < 60 {
        return format!("{seconds}s");
    }
    let minutes = seconds / 60;
    if minutes < 60 {
        return format!("{minutes}m");
    }
    let hours = minutes / 60;
    if hours < 48 {
        return match minutes % 60 {
            0 => format!("{hours}h"),
            rest => format!("{hours}h{rest}m"),
        };
    }
    format!("{}d", hours / 24)
}

pub fn age(now: DateTime<Utc>, then: DateTime<Utc>) -> String {
    let minutes = (now - then).num_minutes();
    if minutes < 1 {
        return "now".to_string();
    }
    if minutes < 60 {
        return format!("{minutes}m");
    }
    let hours = minutes / 60;
    if hours < 48 {
        return format!("{hours}h");
    }
    format!("{}d", hours / 24)
}

/// How long ago, as a phrase: `2m ago`, or `just now` under a minute, where
/// [`age`]'s bare `now` would read `now ago` (§FS-019-waiting.3).
pub fn ago(now: DateTime<Utc>, then: DateTime<Utc>) -> String {
    match age(now, then).as_str() {
        "now" => "just now".to_string(),
        age => format!("{age} ago"),
    }
}

/// One project's status reading, headed by its age: the oldest asking of its
/// own histories, never the last refresh run that touched it
/// (§FS-011-command-line.12, [`crate::feed::age`]). Its rows are judged at
/// `clock`, which is what a deadline stands against (§FS-022-deadlines.9).
pub fn render_project(
    feed: &ProjectFeed,
    age_of: Option<DateTime<Utc>>,
    seen: &Seen,
    style: &Style,
    recent_days: u64,
    clock: Clock,
) {
    let now = clock.now;
    match age_of {
        Some(fetched) if age(now, fetched) == "now" => {
            println!("{}  (fetched just now)", style.bold(&feed.project))
        }
        Some(fetched) => {
            println!(
                "{}  (fetched {} ago)",
                style.bold(&feed.project),
                age(now, fetched)
            )
        }
        None => println!("{}  (never fetched)", style.bold(&feed.project)),
    }

    for (name, slot) in &feed.providers {
        if let Some(error) = &slot.error {
            // Say what the reader lost, not just that something went wrong:
            // a failed provider leaves either its last-good items or nothing,
            // and on screen both look like a source with no news.
            let lost = if slot.stale {
                " — showing last-good items"
            } else {
                " — NO DATA"
            };
            let kind = if slot.unreachable {
                "unreachable: "
            } else {
                ""
            };
            eprintln!(
                "  {} {}",
                style.dim(&format!("[{name}]")),
                style.red(&format!("{kind}{error}{lost}"))
            );
        }
    }

    let mut items: Vec<Item> = feed
        .items()
        .filter(|item| item.is_visible(now, recent_days))
        .collect();
    if items.is_empty() {
        println!("  (no items)");
        return;
    }
    items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));

    // The categories of §FS-003-feed-categories.1, in the order they are
    // worked: status, then prs, ci, issues, tasks, messages — and Recent last,
    // which is every finished item whatever its kind. The plain renderer
    // prints no headers, so a row's category is its position plus its
    // `[state]`.
    for kind in [
        ItemKind::Status,
        ItemKind::Pr,
        ItemKind::Ci,
        ItemKind::Issue,
        ItemKind::Task,
        ItemKind::Message,
    ] {
        for item in items
            .iter()
            .filter(|item| item.kind == kind && !item.is_finished())
        {
            println!(
                "{}",
                render_item_line(item, feed, seen, style, false, clock)
            );
        }
    }
    for item in items.iter().filter(|item| item.is_finished()) {
        println!(
            "{}",
            render_item_line(item, feed, seen, style, false, clock)
        );
    }
}

/// One row of `ephor feed` and `ephor status <project>`, judged at `clock`:
/// `*` where it moved or a deadline crossed since the reader put it away
/// (§FS-003-feed-categories.2), the deadline's phrase after the title
/// (§FS-022-deadlines.9), and `← needs response` where it awaits an answer or
/// its hard deadline is near or passed (§FS-022-deadlines.4.2).
pub fn render_item_line(
    item: &Item,
    feed: &ProjectFeed,
    seen: &Seen,
    style: &Style,
    with_project: bool,
    clock: Clock,
) -> String {
    let now = clock.now;
    let unread = is_unread_at(seen, item, clock);
    let marker = if unread { "*" } else { " " };
    let mut line = format!("  {marker} {:<6} ", item.kind.label());
    if with_project {
        line.push_str(&format!("{:<12}  ", item.project));
    }
    line.push_str(&format!("{:<4}  ", age(now, item.updated_at)));

    let mut title = item.title.clone();
    // The same words the overview says after the title, coloured by where the
    // deadline stands (§FS-022-deadlines.9, §REQ-002-parity.2).
    if let Some(phrase) = deadline_phrase(item, clock, style) {
        title = format!("{title}  {phrase}");
    }
    if let Some(state) = &item.state {
        title = format!("{title}  [{state}]");
    }
    if let Some(reason) = item.blocking_reason() {
        title = format!("{title}  {}", style.red(&reason));
    }
    if let Some(gate) = crate::feed::gate::Gate::of(item) {
        title = format!("{title}  {}", gate.summary());
        let breakdown = gate.breakdown();
        if !breakdown.is_empty() {
            title = format!("{title}  {}", style.dim(&format!("({breakdown})")));
        }
    }
    // One token for the files the reader is waited on about, never their
    // names: the conversation names them (§FS-007-matters.3).
    if let Some(mark) = item.files_mark() {
        title = format!("{title}  {mark}");
    }
    if feed.is_stale(item) {
        title = style.dim(&format!("{title} (stale)"));
    } else if item.needs_response || item.pressing(clock) {
        title = style.bold(&format!("{title}  ← needs response"));
    }
    line.push_str(&title);
    if let Some(url) = &item.url {
        line.push_str(&format!("  {}", style.dim(url)));
    }
    line
}

/// The row's deadline phrase (§FS-022-deadlines.9): red where the matter is
/// pressing, amber where its soft deadline passed, dim where it is ahead. None
/// where it has no standing, finished matters included (§FS-022-deadlines.1).
fn deadline_phrase(item: &Item, clock: Clock, style: &Style) -> Option<String> {
    item.standing(clock)?;
    let (standing, phrase) = crate::deadline::phrase(&item.deadlines(), clock)?;
    Some(match standing {
        Standing::HardPassed | Standing::HardNear => style.red(&phrase),
        Standing::SoftPassed => style.amber(&phrase),
        Standing::Ahead => style.dim(&phrase),
    })
}

/// The forge's refusal and the reasons it gave, verbatim
/// (§FS-001-forge-interface.1). Prints nothing for a gate that does not block.
pub fn render_gate_blockers(gate: &crate::feed::gate::Gate, style: &Style) {
    if !gate.blocked && gate.blockers.is_empty() {
        return;
    }
    println!("{}", style.red(crate::feed::gate::BLOCKED));
    for blocker in &gate.blockers {
        println!("  • {blocker}");
    }
    println!();
}

/// What failed, one entry per distinct failure (§FS-004-quick-actions.4).
///
/// The count line comes first because it is the correction: a reader who saw
/// `✗6` on the row is about to find out that six jobs hit two problems, and
/// leading with the traces would let them read the same error six times before
/// noticing.
pub fn render_failures(
    failures: Vec<crate::feed::gate::Failure>,
    gate: Option<&crate::feed::gate::Gate>,
    style: &Style,
) {
    let jobs = failures.len();
    let grouped = crate::feed::gate::group(failures);
    if grouped.is_empty() {
        // A gate can be red without a failed job — blocked on an approval, on
        // a downstream repository, on jobs never started. Saying so is the
        // answer; printing nothing reads as a lookup that quietly failed.
        let reason = match gate {
            Some(gate) if gate.failed() > 0 => "the forge reported no detail for them".to_string(),
            _ => "nothing failed — the gate is blocked for the reasons above".to_string(),
        };
        println!("{}", style.dim(&format!("No failures to show: {reason}.")));
        return;
    }

    let headline = if grouped.len() == jobs {
        format!("{jobs} failed jobs")
    } else {
        format!("{jobs} failed jobs · {} distinct failures", grouped.len())
    };
    println!("{}\n", style.bold(&headline));

    for (failure, count) in grouped {
        let mut heading = String::new();
        if count > 1 {
            heading.push_str(&format!("{count} jobs"));
        }
        if !failure.job.is_empty() {
            if !heading.is_empty() {
                heading.push_str(" · ");
            }
            heading.push_str(&failure.job);
        }
        if heading.is_empty() {
            heading.push_str("failed job");
        }
        println!("{} {}", style.red("──"), style.bold(&heading));
        if let Some(url) = &failure.url {
            // One link for a group of jobs that failed identically. Saying so
            // is the difference between a link and a link the reader thinks
            // covers all six.
            let note = if count > 1 {
                "  (log of one of them)"
            } else {
                ""
            };
            println!("   {}{}", style.dim(url), style.dim(note));
        }
        for line in failure.trace.lines() {
            println!("   {line}");
        }
        println!();
    }
}

/// One project's row of the `ephor status` summary, judged at `clock`: what
/// is unread, a deadline crossing the reader has not put away included
/// (§FS-003-feed-categories.2), and what waits among it, a pressing deadline
/// counted with what needs a response (§FS-022-deadlines.4.2).
pub fn render_summary_row(
    feed: &ProjectFeed,
    seen: &Seen,
    recent_days: u64,
    clock: Clock,
) -> (String, usize, usize, usize) {
    let now = clock.now;
    let visible = || {
        feed.items()
            .filter(|item| item.is_visible(now, recent_days))
    };
    let unread = visible()
        .filter(|item| is_unread_at(seen, item, clock))
        .count();
    let needs = visible()
        .filter(|item| {
            (item.needs_response || item.pressing(clock)) && is_unread_at(seen, item, clock)
        })
        .count();
    // A red gate is a fact about a row, not a row of its own
    // (§FS-007-matters.5), so this counts the matters whose gate is red
    // wherever they sit rather than the rows of one kind.
    let failing = visible()
        .filter(|item| crate::feed::gate::Gate::of(item).is_some_and(|gate| gate.is_red()))
        .count();
    (feed.project.clone(), unread, needs, failing)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How long something took, in the shortest reading that is still true
    /// (§FS-005-dispatch.18) — seconds under a minute, because a job that ran
    /// for forty seconds did not run for "now".
    #[test]
    fn a_span_is_the_shortest_true_reading() {
        assert_eq!(span(0), "0s");
        assert_eq!(span(42), "42s");
        assert_eq!(span(59), "59s");
        assert_eq!(span(60), "1m");
        assert_eq!(span(5 * 60), "5m");
        assert_eq!(span(3_600), "1h");
        assert_eq!(span(3_600 + 13 * 60), "1h13m");
        assert_eq!(span(48 * 3_600), "2d");
        // A clock that went backwards is not a negative duration.
        assert_eq!(span(-5), "0s");
    }

    /// The kind column keeps a space after its longest word, so a status
    /// row, as every monitor's matter is (§FS-021-monitors.11.4), does not
    /// run into the project beside it.
    #[test]
    fn the_kind_never_runs_into_the_next_column() {
        let now = Utc::now();
        let clock = Clock {
            now,
            near: crate::deadline::near_default(),
        };
        let style = Style { color: false };
        let feed = ProjectFeed::default();
        let seen = Seen::default();
        for (kind, label) in [(ItemKind::Status, "status"), (ItemKind::Pr, "pr")] {
            let item = Item {
                id: "monitor:demo/coverage@20261125T060000Z".to_string(),
                project: "demo".to_string(),
                source: "monitor".to_string(),
                kind,
                role: None,
                title: "Line coverage dropped".to_string(),
                url: None,
                state: None,
                needs_response: false,
                updated_at: now,
                raw: serde_json::json!({}),
            };
            let line = render_item_line(&item, &feed, &seen, &style, true, clock);
            assert!(
                line.starts_with(&format!("  * {label:<6} demo ")),
                "{line:?}"
            );
            let line = render_item_line(&item, &feed, &seen, &style, false, clock);
            assert!(line.starts_with(&format!("  * {label:<6} now")), "{line:?}");
        }
    }

    fn clock() -> Clock {
        Clock {
            now: "2026-12-04T10:00:00Z".parse().unwrap(),
            near: chrono::TimeDelta::days(3),
        }
    }

    /// An open issue whose deadlines in force are `deadline`, as the reading
    /// writes them under `raw.deadline` (§FS-022-deadlines.9), read on
    /// Dec 1.
    fn issue(deadline: serde_json::Value) -> Item {
        Item {
            id: "github-issues:acme/widget#412".to_string(),
            project: "widget".to_string(),
            source: "github-issues".to_string(),
            kind: ItemKind::Issue,
            role: None,
            title: "Ship the release notes".to_string(),
            url: None,
            state: Some("open".to_string()),
            needs_response: false,
            updated_at: "2026-12-01T00:00:00Z".parse().unwrap(),
            raw: serde_json::json!({ "deadline": deadline }),
        }
    }

    /// `hours` from the clock's now, as the annotation states one.
    fn stated(hours: i64) -> serde_json::Value {
        let at = clock().now + chrono::TimeDelta::hours(hours);
        serde_json::json!({ "at": at.to_rfc3339(), "by": "source" })
    }

    /// §FS-022-deadlines.9: a row with a standing carries one phrase after
    /// its title and before its state, red where it is pressing, amber where
    /// its soft deadline passed and dim where it is ahead; a finished matter
    /// carries none (§FS-022-deadlines.1).
    #[test]
    fn the_row_says_where_its_deadline_stands_in_its_colour() {
        let feed = ProjectFeed::default();
        let seen = Seen::default();
        let colored = Style::colored(true);
        let cases = [
            (
                serde_json::json!({ "hard": stated(-60) }),
                "hard deadline passed 2d ago",
                "31",
            ),
            (
                serde_json::json!({ "hard": stated(60) }),
                "hard deadline in 3d",
                "31",
            ),
            (
                serde_json::json!({ "soft": stated(-3), "hard": stated(300) }),
                "soft deadline passed 3h ago",
                "33",
            ),
            (
                serde_json::json!({ "soft": stated(132) }),
                "soft deadline in 6d",
                "2",
            ),
        ];
        for (deadline, phrase, code) in cases {
            let item = issue(deadline);
            let plain =
                render_item_line(&item, &feed, &seen, &Style::colored(false), false, clock());
            assert!(
                plain.contains(&format!("Ship the release notes  {phrase}  [open]")),
                "{plain:?}"
            );
            let line = render_item_line(&item, &feed, &seen, &colored, false, clock());
            assert!(
                line.contains(&format!("\x1b[{code}m{phrase}\x1b[0m")),
                "{line:?}"
            );
        }
        let mut finished = issue(serde_json::json!({ "hard": stated(-60) }));
        finished.state = Some("closed".to_string());
        let line = render_item_line(
            &finished,
            &feed,
            &seen,
            &Style::colored(false),
            false,
            clock(),
        );
        assert!(!line.contains("deadline"), "{line:?}");
        assert!(!line.contains("needs response"), "{line:?}");
        let none = render_item_line(
            &issue(serde_json::Value::Null),
            &feed,
            &seen,
            &Style::colored(false),
            false,
            clock(),
        );
        assert!(!none.contains("deadline"), "{none:?}");
    }

    /// §FS-022-deadlines.4.2: on a terminal the red phrase of a pressing row
    /// does not end the bold the row is in, so `← needs response` is as bold
    /// as the rest of it.
    #[test]
    fn the_red_phrase_does_not_end_the_bold_of_a_pressing_row() {
        let item = issue(serde_json::json!({ "hard": stated(-60) }));
        let line = render_item_line(
            &item,
            &ProjectFeed::default(),
            &Seen::default(),
            &Style::colored(true),
            false,
            clock(),
        );
        let before = &line[..line.find("← needs response").expect("it waits")];
        let last = &before[before.rfind("\x1b[").expect("painted")..];
        assert!(last.starts_with("\x1b[1m"), "{line:?}");
        assert!(before.contains("\x1b[31mhard deadline passed 2d ago\x1b[0m"));
    }

    /// §FS-022-deadlines.4.1, §FS-022-deadlines.4.2: a read matter whose hard
    /// deadline passed since is marked unread and reads as waiting; marking
    /// it read with the crossings put away takes the mark off, and it still
    /// reads as waiting, because putting a reminder away is not doing the work
    /// (§FS-022-deadlines.4.3).
    #[test]
    fn a_crossing_marks_the_row_unread_and_a_pressing_row_waits() {
        let feed = ProjectFeed::default();
        let style = Style::colored(false);
        let item = issue(serde_json::json!({ "hard": stated(-60) }));
        let matter = crate::matter::Matter::of_item(&item);
        let mut seen = Seen::default();
        seen.insert(item.id.clone(), crate::feed::cache::Mark::of(&matter));
        let line = render_item_line(&item, &feed, &seen, &style, false, clock());
        assert!(line.starts_with("  * issue "), "{line:?}");
        assert!(line.ends_with("← needs response"), "{line:?}");
        seen.insert(
            item.id.clone(),
            crate::feed::cache::Mark::of_at(&matter, clock()),
        );
        let line = render_item_line(&item, &feed, &seen, &style, false, clock());
        assert!(line.starts_with("    issue "), "{line:?}");
        assert!(line.ends_with("← needs response"), "{line:?}");
        // Ahead is no reason to wait, and the summary counts what is unread
        // and what waits by the same rules.
        let ahead = issue(serde_json::json!({ "soft": stated(132) }));
        let line = render_item_line(&ahead, &feed, &Seen::default(), &style, false, clock());
        assert!(!line.contains("needs response"), "{line:?}");
    }
}
