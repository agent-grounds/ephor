//! The Timing page (§FS-022-deadlines.8): what is due, in time order, and the
//! `D` that sets a matter's deadline wherever the matter is a row
//! (§FS-022-deadlines.8.2).
//!
//! The reading is the API's, the same one `ephor timing --json` prints, and
//! each row is laid out from the cells the command lays out, so the page `T`
//! opens and the command cannot say one deadline two ways
//! (§REQ-002-parity.2, §AR-009-surfaces.1). The screen holds the cursor;
//! every reading is taken by the shell, off the draw path, and nothing here
//! reads a store or writes. What `D` asks is the surface's, and the move is
//! the one `ephor deadline` makes.

use std::fmt::Display;

use chrono::{DateTime, Local, SubsecRound, TimeZone, Timelike, Utc};
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use crate::api::timing::{Ask, Cells, Group, Row, SetAside, Timing, SET_ASIDE};
use crate::deadline::{Change, Deadlines, When, Which, IN_FORCE};
use crate::feed::model::{Item, ItemKind};

use super::prompt::{Asking, Prompt};
use super::{Action, Matters, Screen};

/// What `enter` says on a row whose matter no watched feed reports
/// (§FS-022-deadlines.8.1).
pub(crate) const NOT_IN_THE_FEED: &str =
    "not in the feed; D, then hard clear or soft clear, takes its deadline away";

/// What `D` says where the line sent changes nothing: every pair in it is
/// what the prompt opened holding (§FS-022-deadlines.8.2).
pub(crate) const NOTHING_CHANGED: &str = "nothing changed";

/// What the page says where nothing has a deadline (§FS-022-deadlines.6).
pub(crate) const NOTHING: &str = "no matter has a deadline";

/// The keys, said on the page (§FS-022-deadlines.8.1).
pub(crate) const KEYS: &str = " j/k move  enter open  D deadline  r refresh  esc back";

/// What `D`'s prompt says under its line: the two pairs, and the ways a time
/// is written (§FS-022-deadlines.8.2, §FS-022-deadlines.7.1). It fits the
/// prompt an 80-column terminal draws.
pub(crate) const HINT: &str =
    "soft|hard <when>   2026-12-10 · 2026-12-10T17:00 · 3d · none · clear";

/// The narrowest the project column is, as wide as `project` is.
const PROJECT_AT_LEAST: usize = 9;

/// The widest the project column grows, the command's own: a longer project
/// pushes its own row along rather than every row (§FS-022-deadlines.6.1).
const PROJECT_AT_MOST: usize = 14;

/// The fewest columns a row's title keeps, fewer than the Waiting screen's,
/// so that on an 80-column terminal what follows the title stays on screen.
const TITLE_AT_LEAST: usize = 12;

/// Everything on the page, where each line the cursor reaches sits, and
/// whether a heading stands right above it.
type Layout = (Vec<Line<'static>>, Vec<usize>, Vec<bool>);

/// A line the cursor reaches: a row, or a deadline the reader set aside
/// (§FS-022-deadlines.6.5).
#[derive(Clone, Copy)]
enum Under<'a> {
    Row(&'a Row),
    Aside(&'a SetAside),
}

impl Under<'_> {
    fn id(&self) -> &str {
        match self {
            Under::Row(row) => &row.id,
            Under::Aside(aside) => &aside.id,
        }
    }

    fn project(&self) -> &str {
        match self {
            Under::Row(row) => &row.project,
            Under::Aside(aside) => &aside.project,
        }
    }

    /// Where its matter is found among the rows' matters.
    fn place(&self) -> (String, String) {
        (self.project().to_string(), self.id().to_string())
    }

    fn in_feed(&self) -> bool {
        match self {
            Under::Row(row) => row.in_feed,
            Under::Aside(aside) => aside.in_feed,
        }
    }

    /// The matter a line whose matter left the feed has no item behind it
    /// for. `D` asks about its id and title, which is all the move reads of
    /// a matter not in the feed (§FS-022-deadlines.5.3); a row's carries the
    /// reader's word as what is in force.
    fn stand_in(&self) -> Item {
        match self {
            Under::Row(row) => stand_in(row),
            Under::Aside(aside) => Item {
                id: aside.id.clone(),
                project: aside.project.clone(),
                source: String::new(),
                kind: aside
                    .kind
                    .as_deref()
                    .and_then(ItemKind::parse)
                    .unwrap_or(ItemKind::Issue),
                role: None,
                title: aside.title.clone(),
                url: aside.url.clone(),
                state: None,
                needs_response: false,
                updated_at: aside.at,
                raw: serde_json::Value::Object(serde_json::Map::new()),
            },
        }
    }
}

pub(crate) struct TimingScreen {
    timing: Timing,
    /// The matters the rows lead to, by project and feed id, resolved by the
    /// shell when the reading was taken: what `enter` opens and `D` asks about.
    items: Matters,
    /// The line the cursor is on: a row, in the reading's order
    /// (§FS-022-deadlines.6.1), or after the rows a deadline the reader set
    /// aside (§FS-022-deadlines.6.5).
    selected: usize,
    scroll: u16,
    viewport: u16,
    /// The columns the last frame had; 0 before any, which cuts nothing.
    width: u16,
}

impl TimingScreen {
    pub fn new(timing: Timing, items: Matters) -> Self {
        TimingScreen {
            timing,
            items,
            selected: 0,
            scroll: 0,
            viewport: 0,
            width: 0,
        }
    }

    /// What the cursor is on.
    fn under(&self) -> Option<Under<'_>> {
        let rows = &self.timing.rows;
        match rows.get(self.selected) {
            Some(row) => Some(Under::Row(row)),
            None => self
                .timing
                .set_aside
                .get(self.selected - rows.len())
                .map(Under::Aside),
        }
    }

    /// How many lines the cursor moves over.
    fn reach(&self) -> usize {
        self.timing.rows.len() + self.timing.set_aside.len()
    }

    /// What tells the line under the cursor from every other, across
    /// readings: a row's matter, or the matter and the deadline set aside.
    fn key(&self) -> Option<(String, Option<Which>)> {
        Some(match self.under()? {
            Under::Row(row) => (row.id.clone(), None),
            Under::Aside(aside) => (aside.id.clone(), Some(aside.which)),
        })
    }

    /// When the reading on the page was taken.
    pub fn taken(&self) -> DateTime<Utc> {
        self.timing.now
    }

    /// The reading as though it had been taken `by` earlier, for a test of
    /// the page's own clock.
    #[cfg(test)]
    pub fn backdate(&mut self, by: chrono::TimeDelta) {
        self.timing.now -= by;
    }

    /// A fresh reading, with the cursor kept on the matter it was on: the
    /// rows are in time order and move between groups as time passes, and a
    /// row that moved would otherwise change what the next key acts on.
    pub fn replace(&mut self, timing: Timing, items: Matters) {
        let on = self.key();
        self.timing = timing;
        self.items = items;
        let found = on.and_then(|on| {
            (0..self.reach()).find(|&at| {
                self.selected = at;
                self.key().as_ref() == Some(&on)
            })
        });
        self.selected = found
            .unwrap_or(self.selected)
            .min(self.reach().saturating_sub(1));
        self.follow_selection();
    }

    /// The header the command prints (§FS-022-deadlines.6).
    pub fn title(&self) -> String {
        format!(" {}", self.timing.header())
    }

    pub fn footer(&self) -> &'static str {
        KEYS
    }

    /// The page's keys (§FS-022-deadlines.8.1). `T` closes it from the shell,
    /// as it opens it.
    pub fn handle_key(&mut self, code: KeyCode) -> Action {
        let last = self.reach().saturating_sub(1);
        match code {
            KeyCode::Esc => Action::Back,
            KeyCode::Char('j') | KeyCode::Down => {
                self.selected = (self.selected + 1).min(last);
                self.follow_selection();
                Action::None
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.selected = self.selected.saturating_sub(1);
                self.follow_selection();
                Action::None
            }
            KeyCode::Enter => self.open(),
            KeyCode::Char('D') => match self.under() {
                Some(under) => Action::AskDeadline(match self.items.get(&under.place()) {
                    Some(item) => item.clone(),
                    None => under.stand_in(),
                }),
                None => Action::None,
            },
            // The refresh every other page runs; the page reads again when it
            // lands (§FS-022-deadlines.8.1).
            KeyCode::Char('r') => Action::Refresh,
            _ => Action::None,
        }
    }

    /// `enter`: the matter, as `enter` on the overview opens it; a row whose
    /// matter left the feed says how its deadline is taken away
    /// (§FS-022-deadlines.8.1).
    fn open(&self) -> Action {
        let Some(under) = self.under() else {
            return Action::None;
        };
        match (under.in_feed(), self.items.get(&under.place())) {
            (true, Some(item)) => Action::OpenThread {
                item: item.clone(),
                or_url: true,
            },
            (true, None) => Action::SetMessage(super::waiting::LEFT_THE_FEED.to_string()),
            (false, _) => Action::SetMessage(NOT_IN_THE_FEED.to_string()),
        }
    }

    /// Everything on the page, with where each row sits, so the scroll can
    /// follow the cursor without a second layout. The header is the title
    /// bar's; the id lines the command prints are left out
    /// (§FS-022-deadlines.8).
    fn layout(&self) -> Layout {
        let dim = Style::default().fg(Color::DarkGray);
        let mut lines = vec![Line::from("")];
        let mut offsets = Vec::new();
        let mut headed = Vec::new();
        if self.reach() == 0 {
            lines.push(Line::from(Span::styled(format!(" {NOTHING}"), dim)));
            return (lines, offsets, headed);
        }
        let project = self
            .timing
            .rows
            .iter()
            .map(|row| row.project.as_str())
            .chain(
                self.timing
                    .set_aside
                    .iter()
                    .map(|aside| aside.project.as_str()),
            )
            .map(|project| UnicodeWidthStr::width(project) + 2)
            .max()
            .unwrap_or_default()
            .clamp(PROJECT_AT_LEAST, PROJECT_AT_MOST);
        let now = self.timing.now;
        let mut index = 0;
        for (group, rows) in self.timing.groups() {
            lines.push(Line::from(Span::styled(
                format!(" {}", group.heading()),
                tone(group).add_modifier(Modifier::BOLD),
            )));
            for (at, row) in rows.into_iter().enumerate() {
                offsets.push(lines.len());
                headed.push(at == 0);
                let cells = row.cells(now, &Local);
                let selected = index == self.selected;
                lines.push(self.row_line(cells, tone(row.group), selected, project));
                index += 1;
            }
        }
        // What the reader set aside, after the rows and laid out as they are,
        // for the cursor to reach (§FS-022-deadlines.6.5).
        if !self.timing.set_aside.is_empty() {
            lines.push(Line::from(Span::styled(
                format!(" {SET_ASIDE}"),
                dim.add_modifier(Modifier::BOLD),
            )));
        }
        for (at, aside) in self.timing.set_aside.iter().enumerate() {
            offsets.push(lines.len());
            headed.push(at == 0);
            let cells = aside.cells(now, &Local);
            lines.push(self.row_line(cells, dim, index == self.selected, project));
            index += 1;
        }
        if !self.timing.unreadable.is_empty() {
            lines.push(Line::from(""));
        }
        for unreadable in &self.timing.unreadable {
            lines.push(Line::from(Span::styled(
                format!(" {}", unreadable.says()),
                Style::default().fg(Color::Yellow),
            )));
        }
        (lines, offsets, headed)
    }

    /// One row, from the cells `ephor timing` lays out, on the reader's
    /// clock (§FS-022-deadlines.6.1), its time in `time`'s colour. The title
    /// gives way at the edge, down to twelve columns, so on an 80-column
    /// terminal the other deadline or whose word it is stays on screen after
    /// a title of any length.
    fn row_line(&self, cells: Cells, time: Style, selected: bool, project: usize) -> Line<'static> {
        let dim = Style::default().fg(Color::DarkGray);
        let title = match selected {
            true => Style::default().add_modifier(Modifier::BOLD),
            false => Style::default(),
        };
        let mut spans = vec![
            Span::styled(format!(" {} ", if selected { "▸" } else { " " }), dim),
            Span::styled(format!("{:<10}", cells.left), time),
            Span::styled(format!("{:<6}", cells.which), dim),
            Span::styled(format!("{:<14}", cells.when), dim),
            Span::styled(padded(&cells.project, project), dim),
            Span::styled(format!("{:<8}", cells.kind), dim),
            Span::styled(cells.title, title),
        ];
        if let Some(other) = cells.other {
            spans.push(Span::styled(format!("  · {other}"), dim));
        }
        if let Some(by) = cells.by {
            spans.push(Span::styled(
                format!("  ({by})"),
                Style::default().fg(Color::Cyan),
            ));
        }
        if let Some(reason) = cells.reason {
            spans.push(Span::styled(format!("  · {reason}"), dim));
        }
        super::waiting::fitted(spans, 6, TITLE_AT_LEAST, self.width)
    }

    /// Bring the selected row into the viewport, with what belongs to it: the
    /// first row of a group with its heading above it, the page's first row
    /// with the top of the page, and the last row with everything after it,
    /// the notes of §FS-022-deadlines.6.4 among it, so no line of the page is
    /// out of the cursor's reach (§FS-022-deadlines.8.1). Where all of that
    /// does not fit, the row itself does, at one place that depends on the
    /// row and the room alone, so every frame draws it where the last did.
    fn follow_selection(&mut self) {
        if self.viewport == 0 {
            return;
        }
        let (lines, offsets, headed) = self.layout();
        let Some(&at) = offsets.get(self.selected) else {
            return;
        };
        let first = self.selected == 0;
        let heads = headed[self.selected];
        let last = self.selected + 1 == offsets.len();
        let top = match (first, heads) {
            (true, _) => 0,
            (false, true) => at - 1,
            (false, false) => at,
        } as u16;
        let bottom = if last { lines.len() } else { at + 1 } as u16;
        let fitted = bottom.saturating_sub(self.viewport).min(at as u16);
        if bottom - top > self.viewport {
            self.scroll = fitted;
        } else if top < self.scroll {
            self.scroll = top;
        } else if bottom > self.scroll.saturating_add(self.viewport) {
            self.scroll = fitted;
        }
    }

    pub fn draw(&mut self, frame: &mut ratatui::Frame, area: Rect) {
        self.viewport = area.height;
        self.width = area.width;
        // The room may have changed since the last frame, a message taking a
        // line of it: the cursor's row stays on the page.
        self.follow_selection();
        let (lines, ..) = self.layout();
        let max_scroll = lines.len().saturating_sub(area.height as usize);
        self.scroll = self.scroll.min(max_scroll as u16);
        frame.render_widget(Paragraph::new(lines).scroll((self.scroll, 0)), area);
    }

    /// The page as text, for tests.
    #[cfg(test)]
    pub fn text(&self) -> String {
        let (lines, ..) = self.layout();
        lines
            .iter()
            .map(|line| {
                line.spans
                    .iter()
                    .map(|span| span.content.as_ref())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// A group's colour, and its rows' time: red where the hard deadline is near
/// or passed, yellow where the soft one passed, dim otherwise, as the
/// overview's phrase is coloured (§FS-022-deadlines.9).
fn tone(group: Group) -> Style {
    match group {
        Group::HardPassed | Group::HardNear => Style::default().fg(Color::Red),
        Group::SoftPassed => Style::default().fg(Color::Yellow),
        Group::Ahead | Group::NotInFeed | Group::Ended => Style::default().fg(Color::DarkGray),
    }
}

/// A cell padded to its column, and at least two spaces after one wider than
/// it, as the command pads it.
fn padded(text: &str, width: usize) -> String {
    let short = width.saturating_sub(UnicodeWidthStr::width(text)).max(2);
    format!("{text}{}", " ".repeat(short))
}

/// A row whose matter left the feed has no item behind it. `D` asks about its
/// id and title, which is all the move reads of a matter not in the feed,
/// with the reader's word as what is in force (§FS-022-deadlines.5.3).
fn stand_in(row: &Row) -> Item {
    let deadlines = Deadlines {
        soft: row.soft,
        hard: row.hard,
    };
    let mut raw = serde_json::Map::new();
    raw.insert(
        IN_FORCE.to_string(),
        serde_json::to_value(deadlines).expect("deadlines serialize"),
    );
    Item {
        id: row.id.clone(),
        project: row.project.clone(),
        source: String::new(),
        kind: row
            .kind
            .as_deref()
            .and_then(ItemKind::parse)
            .unwrap_or(ItemKind::Issue),
        role: None,
        title: row.title.clone(),
        url: row.url.clone(),
        state: None,
        needs_response: false,
        updated_at: row.at,
        raw: serde_json::Value::Object(raw),
    }
}

/// `clear` for each deadline the reader kept, soft first: what `D`'s line
/// opens holding on a row whose matter is not in the feed, where `clear` is
/// the only change taken (§FS-022-deadlines.8.1). A deadline kept set aside
/// is one kept.
fn clearing_line(soft: bool, hard: bool) -> String {
    [(Which::Soft, soft), (Which::Hard, hard)]
        .into_iter()
        .filter(|(_, kept)| *kept)
        .map(|(which, _)| format!("{} clear", which.label()))
        .collect::<Vec<_>>()
        .join("  ")
}

/// What is in force, as `D`'s line opens holding it: a pair for each deadline
/// that stands, soft first (§FS-022-deadlines.8.2).
#[cfg(test)]
pub(crate) fn in_force_line<Z: TimeZone>(deadlines: &Deadlines, zone: &Z) -> String
where
    Z::Offset: Display,
{
    line_of(deadlines, &[], zone)
}

/// What `D`'s line opens holding on a matter in the feed: what is in force,
/// and `none` for each deadline the reader set aside, so that `clear` written
/// over it takes the setting-aside back (§FS-022-deadlines.8.2).
pub(crate) fn opening_line<Z: TimeZone>(item: &Item, zone: &Z) -> String
where
    Z::Offset: Display,
{
    line_of(&item.deadlines(), &aside_of(item), zone)
}

/// The deadlines the reader set aside on `item` (§FS-022-deadlines.6.5).
pub(crate) fn aside_of(item: &Item) -> Vec<Which> {
    crate::deadline::set_aside(&item.raw)
        .into_iter()
        .map(|(which, _)| which)
        .collect()
}

/// A pair for each deadline the line holds something for, soft first.
fn line_of<Z: TimeZone>(deadlines: &Deadlines, aside: &[Which], zone: &Z) -> String
where
    Z::Offset: Display,
{
    [Which::Soft, Which::Hard]
        .into_iter()
        .filter_map(|which| {
            Some(format!(
                "{} {}",
                which.label(),
                held(deadlines, aside, which, zone)?
            ))
        })
        .collect::<Vec<_>>()
        .join("  ")
}

/// What the line holds for one deadline: its time where it is in force, and
/// `none` where the reader set it aside.
fn held<Z: TimeZone>(
    deadlines: &Deadlines,
    aside: &[Which],
    which: Which,
    zone: &Z,
) -> Option<String>
where
    Z::Offset: Display,
{
    match deadlines.get(which) {
        Some(stated) => Some(written(stated.at, zone)),
        None => aside.contains(&which).then(|| "none".to_string()),
    }
}

/// A time as `<when>` is written on `zone`'s clock, in the form that reads
/// back as this same instant (§FS-022-deadlines.7.1): the bare date where it
/// is the end of that day, the date and the minute where it is on one, and to
/// the second otherwise; and where that time is one the clock shows twice and
/// this is the second, the instant with its offset.
pub(crate) fn written<Z: TimeZone>(at: DateTime<Utc>, zone: &Z) -> String
where
    Z::Offset: Display,
{
    let local = at.with_timezone(zone);
    let form = match (local.hour(), local.minute(), local.second()) {
        (23, 59, 59) => "%Y-%m-%d",
        (_, _, 0) => "%Y-%m-%dT%H:%M",
        _ => "%Y-%m-%dT%H:%M:%S",
    };
    let bare = local.format(form).to_string();
    // A time is written to the second, so the instant it must read back as
    // is this one cut to the second.
    match When::read(&bare, at, zone) {
        Ok(When::At(read)) if read == at.trunc_subsecs(0) => bare,
        _ => local.format("%Y-%m-%dT%H:%M:%S%:z").to_string(),
    }
}

/// `change` without every pair the line sent exactly as the prompt opened
/// holding it (§FS-022-deadlines.8.2): what the prompt opens holding is what
/// is in force, whoever said it, and `none` for what the reader set `aside`,
/// and sending it back is no word of the reader's, so it neither pins the
/// source's time as the reader's nor moves anything.
pub(crate) fn untouched_left_out<Z: TimeZone>(
    mut change: Change,
    line: &str,
    opened: &Deadlines,
    aside: &[Which],
    zone: &Z,
) -> Change
where
    Z::Offset: Display,
{
    let words: Vec<&str> = line.split_whitespace().collect();
    for pair in words.chunks(2) {
        let (which, slot) = match pair[0] {
            "soft" => (Which::Soft, &mut change.soft),
            "hard" => (Which::Hard, &mut change.hard),
            _ => continue,
        };
        let held = held(opened, aside, which, zone);
        if held.is_some() && pair.get(1).copied() == held.as_deref() {
            *slot = None;
        }
    }
    change
}

/// `D`'s prompt about `item`, opened holding `line` (§FS-022-deadlines.8.2).
pub(super) fn deadline_prompt(item: Item, line: String) -> Prompt {
    let title = format!("deadline of {}", item.title);
    Prompt::new(Asking::Deadline(item), title, HINT).with_input(line)
}

/// What the shell does about the page and about `D` (§FS-022-deadlines.8).
/// Off the draw path, like the Monitors page's: opening, reading again after
/// a `D`, a refresh landing or a crossing, and the move `D`'s line asks for.
impl super::App {
    /// `T`: open the page over whatever is on screen, or close it back to
    /// where the reader was (§FS-022-deadlines.8). The operations board, the
    /// burn page and the Monitors page are one modal layer with it: opened
    /// over one of them it replaces it, and keeps the screen the layer was
    /// opened over. Opening it reads the reader's deadlines again, so one set
    /// with `ephor deadline` since is on it; a store that does not read is
    /// said on the status line and the page stays closed
    /// (§FS-022-deadlines.5.4).
    pub(super) fn toggle_timing(&mut self) {
        if matches!(self.screen, Screen::Timing(_)) {
            self.close_timing();
            return;
        }
        if let Err(err) = self.ctx.reload_deadlines() {
            self.message = err.to_string();
            return;
        }
        self.rebuild_view();
        let Some((timing, items)) = self.read_timing() else {
            return;
        };
        let previous = std::mem::replace(
            &mut self.screen,
            Screen::Timing(TimingScreen::new(timing, items)),
        );
        if !matches!(
            previous,
            Screen::Operations(_) | Screen::Burn(_) | Screen::Monitors(_)
        ) {
            self.saved = Some(previous);
        }
    }

    /// `T` or `esc` on the page: back to the screen it was opened over
    /// (§FS-022-deadlines.8).
    pub(super) fn close_timing(&mut self) {
        self.screen = self.saved.take().unwrap_or_else(|| self.home_screen());
    }

    /// Leaving a matter opened from the page: the page again, the cursor on
    /// the row it was on, and the reading taken again, since the page missed
    /// every reading while the matter covered it (§FS-022-deadlines.8.1).
    /// False where the matter was not opened from the page.
    pub(super) fn back_to_timing(&mut self) -> bool {
        let Screen::Thread(thread) = &mut self.screen else {
            return false;
        };
        let Some(page) = thread.timing.take() else {
            return false;
        };
        self.screen = Screen::Timing(*page);
        self.reload_timing();
        true
    }

    /// Take the reading again, with the cursor on the matter it was on. A
    /// closed page costs nothing.
    pub(super) fn reload_timing(&mut self) -> bool {
        if !matches!(self.screen, Screen::Timing(_)) {
            return false;
        }
        let Some((timing, items)) = self.read_timing() else {
            return false;
        };
        if let Screen::Timing(page) = &mut self.screen {
            page.replace(timing, items);
        }
        true
    }

    /// The reading `ephor timing` prints, over every project this screen
    /// reads, and the matters its rows lead to; a refusal is said on the
    /// status line.
    fn read_timing(&mut self) -> Option<(Timing, Matters)> {
        match self.ctx.timing(&Ask::default(), Utc::now()) {
            Ok(timing) => {
                let items = self.timing_items(&timing);
                Some((timing, items))
            }
            Err(err) => {
                self.message = err.to_string();
                None
            }
        }
    }

    /// The matters the rows lead to, resolved once with the reading, in one
    /// walk of the feeds, each under its own project.
    fn timing_items(&self, timing: &Timing) -> Matters {
        let wanted: std::collections::BTreeSet<(&str, &str)> = timing
            .rows
            .iter()
            .filter(|row| row.in_feed)
            .map(|row| (row.project.as_str(), row.id.as_str()))
            .chain(
                timing
                    .set_aside
                    .iter()
                    .filter(|aside| aside.in_feed)
                    .map(|aside| (aside.project.as_str(), aside.id.as_str())),
            )
            .collect();
        if wanted.is_empty() {
            return Matters::new();
        }
        self.ctx
            .feeds
            .iter()
            .flat_map(|feed| feed.items().map(move |item| (feed.project.clone(), item)))
            .chain(
                self.ctx
                    .unattributed
                    .iter()
                    .map(|item| (crate::feed::refresh::UNATTRIBUTED.to_string(), item.clone())),
            )
            .filter(|(project, item)| wanted.contains(&(project.as_str(), item.id.as_str())))
            .map(|(project, mut item)| {
                // The project whose feed reports it, as its row says, is the
                // one `D` moves (§FS-022-deadlines.8.2).
                item.project = project.clone();
                ((project, item.id.clone()), item)
            })
            .collect()
    }

    /// `D` on a row that is a matter: the prompt, opened holding what is in
    /// force and `none` for what the reader set aside (§FS-022-deadlines.8.2);
    /// on a row whose matter is not in the feed, where `clear` is the only
    /// change taken, holding `clear` for each deadline kept, set aside or not
    /// (§FS-022-deadlines.8.1).
    pub(super) fn ask_deadline(&mut self, item: Item) {
        let line = match (
            self.ctx.item_in(&item.project, &item.id),
            self.ctx.kept(&item.project, &item.id),
        ) {
            (Some(_), _) => opening_line(&item, &Local),
            (None, Some(kept)) => clearing_line(kept.soft.is_some(), kept.hard.is_some()),
            (None, None) => {
                let in_force = item.deadlines();
                clearing_line(in_force.soft.is_some(), in_force.hard.is_some())
            }
        };
        self.prompt = Some(deadline_prompt(item, line));
    }

    /// `D`'s line, read as `ephor deadline`'s flags are and handed to the
    /// move it makes, whose sentence is the status line. A line that does
    /// not read opens the prompt again with the line kept, and says why
    /// (§FS-022-deadlines.8.2).
    pub(super) fn deadline_answered(&mut self, item: Item, line: &str) {
        let now = Utc::now();
        let change = match Change::read(line, now, &Local) {
            Ok(change) => {
                untouched_left_out(change, line, &item.deadlines(), &aside_of(&item), &Local)
            }
            Err(refusal) => {
                self.message = refusal;
                self.prompt = Some(deadline_prompt(item, line.to_string()));
                return;
            }
        };
        if change.is_empty() {
            self.message = NOTHING_CHANGED.to_string();
            return;
        }
        // The row's own project: another project may report the same id, and
        // `D` is about the row it was pressed on (§FS-022-deadlines.8.2).
        self.message = match self
            .ctx
            .set_deadline(Some(&item.project), &item.id, change, now)
        {
            Ok(outcome) => outcome.says,
            Err(err) => err.to_string(),
        };
        self.rebuild_view();
        self.reload_timing();
    }

    /// A deadline crossing come while the interface is open
    /// (§FS-022-deadlines.4): what is back and what is unread are worked out
    /// again on every screen, and the open page reads again, so a deadline
    /// that passes is seen to pass (§FS-022-deadlines.8). True where one
    /// came.
    pub(super) fn tick_crossing(&mut self) -> bool {
        if self.crossing.is_none_or(|at| Utc::now() < at) {
            return false;
        }
        self.ctx.recompute_resurfacing();
        self.rebuild_view();
        self.reload_timing();
        true
    }

    /// The open page reads again once a minute has passed since its reading
    /// was taken, so how long is left on each row ages as the clock does
    /// (§FS-022-deadlines.8). True where it read again.
    pub(super) fn tick_timing(&mut self) -> bool {
        let Screen::Timing(page) = &self.screen else {
            return false;
        };
        if Utc::now() - page.taken() < chrono::TimeDelta::minutes(1) {
            return false;
        }
        self.reload_timing()
    }
}

#[cfg(test)]
#[path = "timing_tests.rs"]
mod tests;
