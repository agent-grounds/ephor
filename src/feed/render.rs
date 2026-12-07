//! Plain-text rendering for `ephor status` and `ephor feed`, in the same aligned
//! style as `ephor list`. ANSI color only on a tty, honoring NO_COLOR.

use std::io::IsTerminal;

use chrono::{DateTime, Utc};

use crate::feed::cache::{ProjectFeed, Seen};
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

    pub fn bold(&self, text: &str) -> String {
        self.paint("1", text)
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

/// The mark a matter that needs a response carries after its title, on the
/// feed and on a Waiting screen's new row alike (§FS-019-waiting.1.2).
pub const NEEDS_RESPONSE: &str = "  ← needs response";

/// A matter's state as it reads after its title, `  [state]`, or nothing
/// where the source reports none — the one form the feed and a Waiting
/// screen's new row share (§FS-019-waiting.1.2).
pub fn stated(state: Option<&str>) -> String {
    state
        .map(|state| format!("  [{state}]"))
        .unwrap_or_default()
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
/// (§FS-011-command-line.12, [`crate::feed::age`]).
pub fn render_project(
    feed: &ProjectFeed,
    age_of: Option<DateTime<Utc>>,
    seen: &Seen,
    style: &Style,
    recent_days: u64,
) {
    let now = Utc::now();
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
        // A failed branch history's error stands beside the declared ones'
        // (§FS-001-forge-interface.6.1.1).
        if let Some(error) = &slot.error_line() {
            // Say what the reader lost, not just that something went wrong:
            // a failed provider leaves either its last-good items or nothing,
            // and on screen both look like a source with no news.
            let stale = slot.stale
                || slot
                    .heads
                    .iter()
                    .any(|head| head.history.error.is_some() && head.history.stale);
            let lost = if stale {
                " — showing last-good items"
            } else if slot.error.is_some() {
                " — NO DATA"
            } else {
                // Only a branch history failed, with nothing of its own yet:
                // the declared histories' rows stand as they were.
                ""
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
            println!("{}", render_item_line(item, feed, seen, style, false, now));
        }
    }
    for item in items.iter().filter(|item| item.is_finished()) {
        println!("{}", render_item_line(item, feed, seen, style, false, now));
    }
}

pub fn render_item_line(
    item: &Item,
    feed: &ProjectFeed,
    seen: &Seen,
    style: &Style,
    with_project: bool,
    now: DateTime<Utc>,
) -> String {
    let unread = crate::feed::cache::is_unread(seen, item);
    let marker = if unread { "*" } else { " " };
    let mut line = format!("  {marker} {:<6} ", item.kind.label());
    if with_project {
        line.push_str(&format!("{:<12}  ", item.project));
    }
    line.push_str(&format!("{:<4}  ", age(now, item.updated_at)));

    let mut title = format!("{}{}", item.title, stated(item.state.as_deref()));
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
    } else if item.needs_response {
        title = style.bold(&format!("{title}{NEEDS_RESPONSE}"));
    }
    line.push_str(&title);
    if let Some(url) = &item.url {
        line.push_str(&format!("  {}", style.dim(url)));
    }
    line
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

pub fn render_summary_row(
    feed: &ProjectFeed,
    seen: &Seen,
    recent_days: u64,
) -> (String, usize, usize, usize) {
    let now = Utc::now();
    let visible = || {
        feed.items()
            .filter(|item| item.is_visible(now, recent_days))
    };
    let unread = visible()
        .filter(|item| crate::feed::cache::is_unread(seen, item))
        .count();
    let needs = visible()
        .filter(|item| item.needs_response && crate::feed::cache::is_unread(seen, item))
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
            let line = render_item_line(&item, &feed, &seen, &style, true, now);
            assert!(
                line.starts_with(&format!("  * {label:<6} demo ")),
                "{line:?}"
            );
            let line = render_item_line(&item, &feed, &seen, &style, false, now);
            assert!(line.starts_with(&format!("  * {label:<6} now")), "{line:?}");
        }
    }
}
