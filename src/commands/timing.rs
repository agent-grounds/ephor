//! `ephor timing` and `ephor deadline` (§FS-022-deadlines.6,
//! §FS-022-deadlines.7, §FS-011-command-line.14): what is due as a table, and
//! the move that sets a deadline, rendered from the session's reading and
//! move. Presentation only (§AR-009-surfaces.4): each row's cells are the
//! reading's, the page lays out the same ones, and only the layout is decided
//! here.

use std::fmt::Display;
use std::process::ExitCode;

use chrono::{DateTime, Local, TimeZone, Utc};

use super::{emit, report};
use crate::api::timing::{Ask, Cells, Timing, SET_ASIDE};
use crate::api::Session;
use crate::cli::{DeadlineArgs, TimingArgs};
use crate::deadline::{Change, When};
use crate::error::{registry_error, Result};
use crate::feed::commands::known_project;
use crate::feed::config::load_config;
use crate::feed::render::Style;
use crate::scope::Projects;

/// The widths of the columns before the title: how long is left, which
/// deadline, its time, the project and the kind (§FS-022-deadlines.6.1). The
/// time is never wider than `Dec 13 23:59`; a project or a kind wider than its
/// column pushes the title along rather than being cut.
const WIDTHS: [usize; 5] = [8, 4, 12, 12, 6];

/// Where the id line starts: under the deadline's own column, so the line
/// below a row reads as that row's (§FS-022-deadlines.6.1).
const UNDER: usize = 2 + WIDTHS[0] + 2;

/// `ephor timing` (§FS-022-deadlines.6): every matter with a deadline in
/// force, by where it stands, and `4` under `--check` where a hard deadline
/// listed is near or has passed (§FS-022-deadlines.6.3). The project named and
/// the scope selectors narrow it as they narrow `ephor monitors`
/// (§FS-011-command-line.9); it reads the cache and the reader's deadlines and
/// fetches nothing.
pub fn timing(args: &TimingArgs, scope: &Projects) -> Result<ExitCode> {
    let config = load_config()?;
    let asked: Vec<String> = args.project.iter().cloned().collect();
    for project in &asked {
        scope.admit(project)?;
        known_project(&config, project)?;
    }
    // Every watched project where nothing narrowed the reading, which also
    // keeps what nothing claimed in it; otherwise the projects named.
    let named = scope.narrow(&asked, config.projects.keys())?;
    let session = Session::open_over(&config, scope)?;
    let ask = Ask {
        projects: (!named.is_empty()).then(|| named.into_iter().collect()),
        all: args.all,
    };
    let now = Utc::now();
    let reading = session.timing(&ask, now)?;
    if args.json {
        emit(&reading);
    } else {
        for line in lines(&reading, now, &Local, &Style::detect()) {
            println!("{line}");
        }
    }
    Ok(match args.check && reading.pressing() {
        true => ExitCode::from(4),
        false => ExitCode::SUCCESS,
    })
}

/// The reading as lines of text, its times on `zone`'s clock: the header, a
/// heading per group with its rows, each row's id on the line below it, dim
/// where colour is wanted, and after the table a `note:` for each value a
/// source stated that does not read (§FS-022-deadlines.6.1,
/// §FS-022-deadlines.6.4).
pub(crate) fn lines<Z: TimeZone>(
    reading: &Timing,
    now: DateTime<Utc>,
    zone: &Z,
    style: &Style,
) -> Vec<String>
where
    Z::Offset: Display,
{
    let mut lines = vec![reading.header()];
    if !reading.rows.is_empty() || !reading.set_aside.is_empty() {
        lines.push(String::new());
    }
    for (group, rows) in reading.groups() {
        lines.push(group.heading().to_string());
        for row in rows {
            lines.push(laid_out(&row.cells(now, zone)));
            lines.push(format!("{}{}", " ".repeat(UNDER), style.dim(&row.id)));
        }
    }
    // What the reader set aside, after the rows and laid out as they are
    // (§FS-022-deadlines.6.5).
    if !reading.set_aside.is_empty() {
        lines.push(SET_ASIDE.to_string());
    }
    for aside in &reading.set_aside {
        lines.push(laid_out(&aside.cells(now, zone)));
        lines.push(format!("{}{}", " ".repeat(UNDER), style.dim(&aside.id)));
    }
    if !reading.unreadable.is_empty() {
        lines.push(String::new());
    }
    for unreadable in &reading.unreadable {
        lines.push(unreadable.says());
    }
    lines
}

/// One row's cells as a line of the table (§FS-022-deadlines.6.1).
fn laid_out(cells: &Cells) -> String {
    let mut line = String::from("  ");
    for (cell, width) in [
        &cells.left,
        &cells.which,
        &cells.when,
        &cells.project,
        &cells.kind,
    ]
    .into_iter()
    .zip(WIDTHS)
    {
        line.push_str(&pad(cell, width + 2));
    }
    line.push_str(&cells.title);
    if let Some(other) = &cells.other {
        line.push_str(&format!("  · {other}"));
    }
    if let Some(by) = &cells.by {
        line.push_str(&format!("  ({by})"));
    }
    if let Some(reason) = &cells.reason {
        line.push_str(&format!("  · {reason}"));
    }
    line
}

fn pad(text: &str, width: usize) -> String {
    let short = width.saturating_sub(text.chars().count()).max(2);
    format!("{text}{}", " ".repeat(short))
}

/// `ephor deadline <ID>` (§FS-022-deadlines.7): read each `<WHEN>` on this
/// machine's clock (§FS-022-deadlines.7.1), then make the move `D` makes and
/// say its sentence, or print it as an `outcome` under `--json`. A refusal
/// about a matter that exists exits `1`, as every refused move does; a time
/// that does not read is refused before anything is opened, as a value given
/// wrong (§FS-022-deadlines.7.2).
pub fn deadline(args: &DeadlineArgs) -> Result<ExitCode> {
    let now = Utc::now();
    let read = |text: Option<&str>| -> Result<Option<When>> {
        text.map(|text| When::read(text, now, &Local).map_err(registry_error))
            .transpose()
    };
    let change = Change {
        soft: read(args.soft.as_deref())?,
        hard: read(args.hard.as_deref())?,
    };
    let config = load_config()?;
    let mut session = Session::open(&config)?;
    let outcome = session.set_deadline(args.project.as_deref(), &args.id, change, now)?;
    Ok(report(&outcome, args.json))
}

#[cfg(test)]
#[path = "timing_tests.rs"]
mod tests;
