//! What is due, in time order, and the move that sets a deadline
//! (§FS-022-deadlines.6, §FS-022-deadlines.7): one reading the Timing page
//! draws and `ephor timing` prints, and one move `D` and `ephor deadline` both
//! make, so the two surfaces cannot describe one deadline two ways
//! (§REQ-002-parity.2, §AR-009-surfaces).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Display;

use chrono::{DateTime, SubsecRound, TimeDelta, TimeZone, Utc};
use serde::{Deserialize, Serialize};

use crate::deadline::{self, By, Change, Clock, Deadlines, Due, Entry, Kept, Standing, Stated};
use crate::deadline::{When, Which, Word};
use crate::error::{EphorError, Result};
use crate::feed::deadline_store::Store;
use crate::feed::model::Item;
use crate::feed::refresh::UNATTRIBUTED;
use crate::matter::Matter;

use super::{views, Session};

/// What the timing reading is asked: which projects, where not every one the
/// session reads, and whether ended deadlines are listed too
/// (§FS-022-deadlines.6.2).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ask {
    pub projects: Option<BTreeSet<String>>,
    pub all: bool,
}

/// The groups a row is listed under, in the order they are listed
/// (§FS-022-deadlines.6.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Group {
    HardPassed,
    HardNear,
    SoftPassed,
    Ahead,
    NotInFeed,
    Ended,
}

impl Group {
    /// The heading the group is listed under.
    pub fn heading(self) -> &'static str {
        match self {
            Group::HardPassed => Standing::HardPassed.heading(),
            Group::HardNear => Standing::HardNear.heading(),
            Group::SoftPassed => Standing::SoftPassed.heading(),
            Group::Ahead => Standing::Ahead.heading(),
            Group::NotInFeed => "not in the feed",
            Group::Ended => "ended",
        }
    }

    fn of(standing: Standing) -> Group {
        match standing {
            Standing::HardPassed => Group::HardPassed,
            Standing::HardNear => Group::HardNear,
            Standing::SoftPassed => Group::SoftPassed,
            Standing::Ahead => Group::Ahead,
        }
    }
}

/// The timing reading (§FS-022-deadlines.6), as `ephor timing --json`
/// prints it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timing {
    pub now: DateTime<Utc>,
    /// The site's length for near, as it is written: `3d`
    /// (§FS-022-deadlines.3.1).
    pub near: String,
    pub counts: Counts,
    pub rows: Vec<Row>,
    /// What sources stated that does not read as a time
    /// (§FS-022-deadlines.6.4).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unreadable: Vec<Unreadable>,
    /// What the reader set aside, in force nowhere and listed after the rows
    /// so it can be found and taken back (§FS-022-deadlines.6.5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub set_aside: Vec<SetAside>,
}

/// One deadline the reader set aside with `none`: the time the source states
/// for it, which is in force nowhere (§FS-022-deadlines.6.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetAside {
    pub id: String,
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The deadline set aside.
    pub which: Which,
    /// The time the source states for it, or stated when it was set aside
    /// where the matter is not in the feed.
    pub at: DateTime<Utc>,
    pub left_seconds: i64,
    pub left: String,
    pub in_feed: bool,
}

impl SetAside {
    fn of(key: &str, about: &Entry, which: Which, at: DateTime<Utc>, now: DateTime<Utc>) -> Self {
        SetAside {
            id: key.to_string(),
            project: about.project.clone(),
            kind: about.kind.clone(),
            title: about.title.clone(),
            url: about.url.clone(),
            which,
            at,
            left_seconds: (at - now).num_seconds(),
            left: deadline::left(now, at),
            in_feed: false,
        }
    }

    /// The line laid out as a row is, at `now`, its time on `zone`'s clock:
    /// nothing after the title, the heading above it saying what it is
    /// (§FS-022-deadlines.6.5).
    pub fn cells<Z: TimeZone>(&self, now: DateTime<Utc>, zone: &Z) -> Cells
    where
        Z::Offset: Display,
    {
        Cells {
            left: deadline::left(now, self.at),
            which: self.which.label().to_string(),
            when: on_clock(self.at, zone),
            project: self.project.clone(),
            kind: self.kind.clone().unwrap_or_default(),
            title: self.title.clone(),
            other: None,
            by: None,
            reason: None,
        }
    }
}

/// The heading what the reader set aside is listed under
/// (§FS-022-deadlines.6.5).
pub const SET_ASIDE: &str = "set aside";

/// How many matters in the feed stand where (§FS-022-deadlines.3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    pub hard_passed: usize,
    pub hard_near: usize,
    pub soft_passed: usize,
    pub ahead: usize,
}

/// One matter with a deadline, or one entry of the reader's whose matter is
/// not in the feed (§FS-022-deadlines.6.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    pub id: String,
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub group: Group,
    /// The deadline the row is about, and its time.
    pub deciding: Which,
    pub at: DateTime<Utc>,
    /// How far `at` is from the reading's `now`, negative where it passed.
    pub left_seconds: i64,
    /// The same, as a row says it: `in 2d`, `2d ago`.
    pub left: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soft: Option<Stated>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hard: Option<Stated>,
    /// What the source states where the reader's word stands over it or sets
    /// it aside (§FS-022-deadlines.2.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceSays>,
    /// Why the source states its deadline, in its words (`milestone v0.9`),
    /// where a deadline it states is in force on the row
    /// (§FS-022-deadlines.6.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub in_feed: bool,
}

/// What a source states, beside the reader's word that stands over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceSays {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soft: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hard: Option<DateTime<Utc>>,
}

/// A value a source stated under one of the two names that does not read as
/// a time, as the source wrote it (§FS-022-deadlines.6.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unreadable {
    pub id: String,
    pub project: String,
    pub which: Which,
    pub said: String,
}

impl Unreadable {
    /// The note the command prints after its table and the page shows under
    /// its rows, the same words on both (§FS-022-deadlines.6.4).
    pub fn says(&self) -> String {
        format!(
            "note: {} states a {} deadline ephor cannot read: '{}'",
            self.id,
            self.which.label(),
            self.said
        )
    }
}

/// One row laid out for a table, the same for the command and the page
/// (§AR-009-surfaces): how long is left, which deadline decides, its time on
/// the reader's clock, the project, the kind and the title; the other
/// deadline where both stand, `yours` where the deciding one is the
/// reader's word, and last why the source states its deadline, where it says
/// (§FS-022-deadlines.6.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cells {
    pub left: String,
    pub which: String,
    pub when: String,
    pub project: String,
    pub kind: String,
    pub title: String,
    pub other: Option<String>,
    pub by: Option<String>,
    pub reason: Option<String>,
}

impl Row {
    /// The row laid out at `now`, its time on `zone`'s clock.
    pub fn cells<Z: TimeZone>(&self, now: DateTime<Utc>, zone: &Z) -> Cells
    where
        Z::Offset: Display,
    {
        let deciding = match self.deciding {
            Which::Soft => self.soft,
            Which::Hard => self.hard,
        };
        let other = match self.deciding {
            Which::Soft => self.hard.map(|stated| (Which::Hard, stated)),
            Which::Hard => self.soft.map(|stated| (Which::Soft, stated)),
        };
        Cells {
            left: deadline::left(now, self.at),
            which: self.deciding.label().to_string(),
            when: on_clock(self.at, zone),
            project: self.project.clone(),
            kind: self.kind.clone().unwrap_or_default(),
            title: self.title.clone(),
            other: other.map(|(which, stated)| {
                let left = deadline::left(now, stated.at);
                match (stated.at <= now, left.as_str()) {
                    (true, "now") => format!("{} passed just now", which.label()),
                    (true, _) => format!("{} passed {left}", which.label()),
                    (false, _) => format!("{} {left}", which.label()),
                }
            }),
            by: deciding
                .filter(|stated| stated.by == By::Reader)
                .map(|_| "yours".to_string()),
            reason: self.reason.clone(),
        }
    }
}

impl Timing {
    /// `ephor — timing   2 due · 4 with a deadline · near is 3d`, or that
    /// nothing has one (§FS-022-deadlines.6).
    pub fn header(&self) -> String {
        if self.rows.is_empty() {
            return "ephor — timing   no matter has a deadline".to_string();
        }
        let due = self.counts.hard_passed + self.counts.hard_near + self.counts.soft_passed;
        let with = self
            .rows
            .iter()
            .filter(|row| row.group != Group::Ended)
            .count();
        format!(
            "ephor — timing   {due} due · {with} with a deadline · near is {}",
            self.near
        )
    }

    /// A hard deadline listed is near or has passed: what `--check` answers
    /// `4` for (§FS-022-deadlines.6.3).
    pub fn pressing(&self) -> bool {
        self.rows
            .iter()
            .any(|row| matches!(row.group, Group::HardPassed | Group::HardNear))
    }

    /// The rows under their groups, in order, each group that has any.
    pub fn groups(&self) -> Vec<(Group, Vec<&Row>)> {
        let mut groups: Vec<(Group, Vec<&Row>)> = Vec::new();
        for row in &self.rows {
            match groups.last_mut() {
                Some((group, rows)) if *group == row.group => rows.push(row),
                _ => groups.push((row.group, vec![row])),
            }
        }
        groups
    }
}

impl Session {
    /// The timing reading (§FS-022-deadlines.6): every matter of the asked
    /// projects with a deadline in force, by where it stands, and every entry
    /// of the reader's whose matter no watched feed reports, for
    /// `defaults.recent_days` after its latest time passed
    /// (§FS-022-deadlines.5.3). Read from the cache and the deadlines the
    /// session holds; it fetches nothing and writes nothing.
    pub fn timing(&self, ask: &Ask, now: DateTime<Utc>) -> Result<Timing> {
        // Every time ephor makes is to the second, as the published reading
        // says it.
        let now = now.trunc_subsecs(0);
        let clock = self.clock(now);
        let wanted = |project: &str| {
            ask.projects
                .as_ref()
                .is_none_or(|projects| projects.contains(project))
        };
        let mut rows = Vec::new();
        let mut unreadable = Vec::new();
        let mut set_aside = Vec::new();
        // The keys and subjects each project's matters answer to: a kept entry
        // is read with its own project's matters (§FS-022-deadlines.5.2), so one
        // that none of them answers to is listed rather than lost.
        let mut answered: BTreeMap<&str, (BTreeSet<String>, BTreeSet<String>)> = BTreeMap::new();
        let in_feed = self
            .feeds
            .iter()
            .flat_map(|feed| {
                let project = feed.project.as_str();
                feed.matters()
                    .into_iter()
                    .map(move |matter| (project, matter))
            })
            .chain(
                self.unattributed
                    .iter()
                    .map(|item| (UNATTRIBUTED, Matter::of_item(item))),
            );
        for (project, matter) in in_feed {
            let (keys, subjects) = answered.entry(project).or_default();
            keys.insert(matter.key.as_str().to_string());
            subjects.insert(matter.subject());
            if !wanted(project) {
                continue;
            }
            let mut item = matter.as_item();
            item.project = project.to_string();
            let finished = item.is_finished();
            if !finished || ask.all {
                for (which, said) in deadline::said(&item.raw).unreadable {
                    unreadable.push(Unreadable {
                        id: item.id.clone(),
                        project: item.project.clone(),
                        which,
                        said,
                    });
                }
                for (which, at) in deadline::set_aside(&item.raw) {
                    set_aside.push(SetAside {
                        in_feed: true,
                        ..SetAside::of(&item.id, &about(&item), which, at, now)
                    });
                }
            }
            let deadlines = item.deadlines();
            let group = match item.standing(clock) {
                Some(standing) => Group::of(standing),
                None if finished && ask.all && !deadlines.is_empty() => Group::Ended,
                None => continue,
            };
            rows.extend(row_of_item(&item, &deadlines, group, clock));
        }
        let window = TimeDelta::try_days(i64::try_from(self.recent_days).unwrap_or(i64::MAX))
            .unwrap_or(TimeDelta::MAX);
        // Each project's entries, read with its own matters; then, where
        // nothing narrowed the reading, those of projects the site does not
        // watch, which no matter answers to (§FS-022-deadlines.5.3).
        let kept = self
            .feeds
            .iter()
            .map(|feed| (feed.project.as_str(), &feed.own))
            .chain(std::iter::once((UNATTRIBUTED, &self.unattributed_own)))
            .filter(|(project, _)| wanted(project))
            .flat_map(|(project, own)| own.iter().map(move |(key, entry)| (project, key, entry)))
            .chain(
                self.unwatched_own
                    .iter()
                    .filter(|_| ask.projects.is_none())
                    .flat_map(|(project, own)| {
                        own.iter()
                            .map(move |(key, entry)| (project.as_str(), key, entry))
                    }),
            );
        let nothing = (BTreeSet::new(), BTreeSet::new());
        for (project, key, entry) in kept {
            let (keys, subjects) = answered.get(project).unwrap_or(&nothing);
            if keys.contains(key) || subjects.contains(&entry.subject) {
                continue;
            }
            let deadlines = Deadlines {
                soft: deadline::in_force(None, entry.soft),
                hard: deadline::in_force(None, entry.hard),
            };
            // Its times, a time it set aside among them: an entry that only
            // sets aside is listed for as long as one that sets a time
            // (§FS-022-deadlines.6.5).
            let Some(latest) = [entry.soft, entry.hard]
                .into_iter()
                .flatten()
                .map(|word| match word {
                    Word::At(at) | Word::Aside(at) => at,
                })
                .max()
            else {
                continue;
            };
            let listed = latest
                .checked_add_signed(window)
                .is_none_or(|until| now <= until);
            let group = match (listed, ask.all) {
                (true, _) => Group::NotInFeed,
                (false, true) => Group::Ended,
                (false, false) => continue,
            };
            rows.extend(row_of_entry(key, entry, &deadlines, group, clock));
            for which in [Which::Soft, Which::Hard] {
                if let Some(Word::Aside(at)) = entry.word(which) {
                    set_aside.push(SetAside::of(key, entry, which, at, now));
                }
            }
        }
        rows.sort_by(|a, b| (a.group, a.at, &a.id).cmp(&(b.group, b.at, &b.id)));
        set_aside.sort_by(|a, b| (a.at, &a.id, a.which).cmp(&(b.at, &b.id, b.which)));
        let mut counts = Counts::default();
        for row in &rows {
            match row.group {
                Group::HardPassed => counts.hard_passed += 1,
                Group::HardNear => counts.hard_near += 1,
                Group::SoftPassed => counts.soft_passed += 1,
                Group::Ahead => counts.ahead += 1,
                Group::NotInFeed | Group::Ended => {}
            }
        }
        unreadable.sort_by(|a, b| (&a.id, a.which).cmp(&(&b.id, b.which)));
        Ok(Timing {
            now,
            near: length(self.near),
            counts,
            rows,
            unreadable,
            set_aside,
        })
    }

    /// The reader's entry kept for `project` under `id`, wherever the
    /// session holds it: what `D` on a row not in the feed offers to clear
    /// (§FS-022-deadlines.8.2). Two projects may keep an entry under one id,
    /// so the row's project says whose.
    pub fn kept(&self, project: &str, id: &str) -> Option<&Entry> {
        self.feeds
            .iter()
            .filter(|feed| feed.project == project)
            .map(|feed| &feed.own)
            .chain((project == UNATTRIBUTED).then_some(&self.unattributed_own))
            .chain(self.unwatched_own.get(project))
            .find_map(|own| own.get(id))
    }

    /// The entries kept for projects this site does not watch, held only by
    /// a session over every watched project, since a reading narrowed to
    /// projects lists the entries of those alone (§FS-022-deadlines.5.3).
    pub(crate) fn unwatched(&self, kept: &Kept) -> Kept {
        if self.narrowed {
            return Kept::new();
        }
        let watched = |project: &str| {
            project == UNATTRIBUTED
                || self.config.projects.contains_key(project)
                || self.projects.iter().any(|watched| watched == project)
                || self.feeds.iter().any(|feed| feed.project == project)
        };
        kept.iter()
            .filter(|(project, _)| !watched(project))
            .map(|(project, own)| (project.clone(), own.clone()))
            .collect()
    }

    /// What is due across the matters shown, by standing; None where nothing
    /// is (§FS-019-waiting.3). A crossing the reader put away still counts
    /// (§FS-022-deadlines.4.3).
    pub fn due(&self, now: DateTime<Utc>) -> Option<Due> {
        let clock = self.clock(now);
        let mut due = Due::default();
        for item in self.items() {
            if let Some(standing) = item.standing(clock) {
                due.count(standing);
            }
        }
        (due.total() > 0).then_some(due)
    }

    /// Set, set aside or clear one or both deadlines of the matter `id`
    /// (§FS-022-deadlines.7), saying each on the reader's own clock. A refusal
    /// about a matter that exists is an outcome that did not succeed; an id
    /// that names nothing is an error, and so is one that names a matter in
    /// more than one project where `project` does not say which
    /// (§FS-022-deadlines.7.2).
    pub fn set_deadline(
        &mut self,
        project: Option<&str>,
        id: &str,
        change: Change,
        now: DateTime<Utc>,
    ) -> Result<views::Outcome> {
        self.set_deadline_in(project, id, change, now, &chrono::Local)
    }

    /// [`Session::set_deadline`], saying times on `zone`'s clock.
    pub(crate) fn set_deadline_in<Z: TimeZone>(
        &mut self,
        project: Option<&str>,
        id: &str,
        change: Change,
        now: DateTime<Utc>,
        zone: &Z,
    ) -> Result<views::Outcome>
    where
        Z::Offset: Display,
    {
        let only_clears = [change.soft, change.hard]
            .into_iter()
            .flatten()
            .all(|when| when == When::Clear);
        // Every project whose feed reports the id; one is named, or is the
        // only one, and never guessed at (§FS-022-deadlines.7.2).
        let reporting: Vec<(String, Item)> = self
            .reporting(id)
            .into_iter()
            .filter(|(home, _)| project.is_none_or(|asked| asked == home))
            .collect();
        let (home, item) = match reporting.as_slice() {
            [] => return self.clear_kept(project, id, change, only_clears),
            [(home, item)] => (home.clone(), item.clone()),
            many => {
                let projects: Vec<String> = many.iter().map(|(home, _)| home.clone()).collect();
                return Err(ambiguous(id, &projects));
            }
        };
        if item.is_finished() && !only_clears {
            return Ok(views::Outcome::refused(format!(
                "'{}' is finished, and a finished matter has no deadline",
                item.title
            )));
        }
        // The keys the home project's matters answer to, and this matter's
        // subject among them: an entry is found under its project
        // (§FS-022-deadlines.5.2).
        let (keys, matter): (BTreeSet<String>, Option<Matter>) =
            match self.feeds.iter().find(|feed| feed.project == home) {
                Some(feed) => {
                    let matters = feed.matters();
                    let keys = matters
                        .iter()
                        .map(|matter| matter.key.as_str().to_string())
                        .collect();
                    let matter = matters.into_iter().find(|matter| matter.key.as_str() == id);
                    (keys, matter)
                }
                None => (
                    self.unattributed
                        .iter()
                        .map(|item| item.id.clone())
                        .collect(),
                    None,
                ),
            };
        let subject = matter.unwrap_or_else(|| Matter::of_item(&item)).subject();
        let source = deadline::said(&item.raw);
        let mut before = Entry::default();
        let written = home.clone();
        Store::site().change(|kept| {
            // The project's own entries: another project's entry under the
            // same id is that project's, and is left alone.
            let own = kept.entry(written.clone()).or_default();
            // The entry follows its matter to the row's current key
            // (§FS-022-deadlines.5.2).
            let found = if own.contains_key(id) {
                Some(id.to_string())
            } else {
                own.iter()
                    .find(|(kept, entry)| entry.subject == subject && !keys.contains(*kept))
                    .map(|(kept, _)| kept.clone())
            };
            let mut entry = found
                .and_then(|found| own.remove(&found))
                .unwrap_or_default();
            before = entry.clone();
            entry.project = written;
            entry.subject = subject;
            entry.kind = Some(item.kind.label().to_string());
            entry.title = item.title.clone();
            entry.url = item.url.clone();
            entry.set_at = now.trunc_subsecs(0);
            for which in [Which::Soft, Which::Hard] {
                if let Some(when) = change.get(which) {
                    entry.set(
                        which,
                        match when {
                            When::At(at) => Some(Word::At(at)),
                            When::Aside => source.get(which).map(Word::Aside),
                            When::Clear => None,
                        },
                    );
                }
                // `none` holds only while the source states the time it was
                // set against (§FS-022-deadlines.2.4).
                if let Some(Word::Aside(aside)) = entry.word(which) {
                    if source.get(which) != Some(aside) {
                        entry.set(which, None);
                    }
                }
            }
            own.insert(id.to_string(), entry);
        })?;
        self.reload_deadlines()?;
        let title = &item.title;
        let unreadable = |which: Which| {
            source
                .unreadable
                .iter()
                .find(|(stated, _)| *stated == which)
                .map(|(_, text)| text.as_str())
        };
        let mut said: Vec<String> = Vec::new();
        for which in [Which::Soft, Which::Hard] {
            let Some(when) = change.get(which) else {
                continue;
            };
            let label = which.label();
            let stated = source.get(which);
            said.push(match (when, stated) {
                (When::At(at), _) => {
                    let mut says = format!(
                        "{label} deadline of '{title}' set to {} ({})",
                        on_clock(at, zone),
                        deadline::left(now, at)
                    );
                    if let Some(stated) = stated.filter(|stated| *stated != at) {
                        says.push_str(&format!("; the source says {}", on_clock(stated, zone)));
                    }
                    says
                }
                (When::Aside, Some(stated)) => format!(
                    "{label} deadline of '{title}' set aside; the source says {}, and will be heard again if it says another time",
                    on_clock(stated, zone)
                ),
                // A value the source states that does not read is not
                // silence, and there is nothing in it to set aside
                // (§FS-022-deadlines.7.2).
                (When::Aside, None) if unreadable(which).is_some() => format!(
                    "the source states a {label} deadline ephor cannot read ('{}') for '{title}'; \
                     there is nothing to set aside{}",
                    unreadable(which).unwrap_or_default(),
                    if before.word(which).is_some() {
                        ", and yours was cleared"
                    } else {
                        ""
                    }
                ),
                (When::Aside, None) if before.word(which).is_some() => {
                    format!("the source states no {label} deadline for '{title}'; yours was cleared")
                }
                (When::Aside, None) => format!(
                    "the source states no {label} deadline for '{title}'; there was nothing to clear"
                ),
                // What stands on a finished matter is nothing, whatever its
                // source states (§FS-022-deadlines.1).
                (When::Clear, _) if item.is_finished() => format!(
                    "your {label} deadline of '{title}' cleared; '{title}' is finished, and a \
                     finished matter has no deadline"
                ),
                (When::Clear, Some(stated)) => format!(
                    "your {label} deadline of '{title}' cleared; the source's stands: {}",
                    on_clock(stated, zone)
                ),
                (When::Clear, None) => {
                    format!("your {label} deadline of '{title}' cleared; it has none now")
                }
            });
        }
        let inverted = self
            .reporting(id)
            .into_iter()
            .find(|(reported, _)| *reported == home)
            .map(|(_, item)| item.deadlines())
            .is_some_and(|in_force| {
            matches!((in_force.soft, in_force.hard), (Some(soft), Some(hard)) if soft.at > hard.at)
        });
        if inverted
            && [change.soft, change.hard]
                .iter()
                .any(|when| matches!(when, Some(When::At(_))))
        {
            said.push("the soft deadline is after the hard one".to_string());
        }
        Ok(views::Outcome::ok(said.join("; ")))
    }

    /// The matter `id` as `project`'s feed reports it: the row a surface that
    /// knows its row's project means, where another project may report the
    /// same id (§FS-022-deadlines.8.2).
    pub fn item_in(&self, project: &str, id: &str) -> Option<Item> {
        self.reporting(id)
            .into_iter()
            .find(|(home, _)| home == project)
            .map(|(_, item)| item)
    }

    /// Every project whose feed reports the matter `id`, with its row there,
    /// in the order the session reads them, what nothing claimed last.
    fn reporting(&self, id: &str) -> Vec<(String, Item)> {
        self.feeds
            .iter()
            .filter_map(|feed| {
                feed.items()
                    .find(|item| item.id == id)
                    .map(|item| (feed.project.clone(), item))
            })
            .chain(
                self.unattributed
                    .iter()
                    .find(|item| item.id == id)
                    .map(|item| (UNATTRIBUTED.to_string(), item.clone())),
            )
            .collect()
    }

    /// The move on an id no feed reports: only a kept entry can be named, and
    /// only `clear` is taken (§FS-022-deadlines.5.3, §FS-022-deadlines.7.2).
    /// Where more than one project keeps an entry under the id, `project`
    /// says whose.
    fn clear_kept(
        &mut self,
        project: Option<&str>,
        id: &str,
        change: Change,
        only_clears: bool,
    ) -> Result<views::Outcome> {
        let store = Store::site();
        let kept = store.read()?;
        let holding: Vec<String> = kept
            .iter()
            .filter(|(home, own)| {
                own.contains_key(id) && project.is_none_or(|asked| asked == home.as_str())
            })
            .map(|(home, _)| home.clone())
            .collect();
        let home = match holding.as_slice() {
            [] => {
                return Err(EphorError::Command(match project {
                    Some(project) => format!(
                        "no matter '{id}' in the feed of {project}, and no deadline kept for it"
                    ),
                    None => format!("no matter '{id}' in the feed, and no deadline kept for it"),
                }))
            }
            [home] => home.clone(),
            many => return Err(ambiguous(id, many)),
        };
        let entry = kept[&home][id].clone();
        if !only_clears {
            return Ok(views::Outcome::refused(format!(
                "'{}' is not in the feed; its deadline can only be cleared",
                entry.title
            )));
        }
        store.change(|kept| {
            if let Some(kept) = kept.get_mut(&home).and_then(|own| own.get_mut(id)) {
                for which in [Which::Soft, Which::Hard] {
                    if change.get(which).is_some() {
                        kept.set(which, None);
                    }
                }
            }
        })?;
        self.reload_deadlines()?;
        let said: Vec<String> = [Which::Soft, Which::Hard]
            .into_iter()
            .filter(|which| change.get(*which).is_some())
            .map(|which| {
                format!(
                    "your {} deadline of '{}' cleared; it has none now",
                    which.label(),
                    entry.title
                )
            })
            .collect();
        Ok(views::Outcome::ok(said.join("; ")))
    }

    /// Read the reader's deadlines again and attach them to every feed, read
    /// again what is in force on what nothing claimed, and recompute what is
    /// back and what is unread: what a surface does after a deadline is set
    /// (§FS-022-deadlines.8). The feeds themselves are not read again.
    pub fn reload_deadlines(&mut self) -> Result<()> {
        let kept = Store::site().read()?;
        let of = |project: &str| kept.get(project).cloned().unwrap_or_default();
        for feed in &mut self.feeds {
            feed.own = of(&feed.project);
        }
        self.unattributed_own = of(UNATTRIBUTED);
        self.unwatched_own = self.unwatched(&kept);
        let mut unclaimed: Vec<Matter> = self.unattributed.iter().map(Matter::of_item).collect();
        deadline::annotate(&mut unclaimed, &self.unattributed_own);
        self.unattributed = unclaimed.iter().map(Matter::as_item).collect();
        self.recompute_resurfacing();
        self.recompute_stats();
        Ok(())
    }
}

/// Why the source states the deadlines of the source's in force on a row,
/// the deciding one's first (§FS-022-deadlines.6.1): each reason is its own
/// deadline's, so one whose date the reader's word replaced is not given, and
/// a reason two deadlines share is given once.
fn reason_of(raw: &serde_json::Value, deadlines: Deadlines, deciding: Which) -> Option<String> {
    let mut said: Vec<String> = Vec::new();
    for which in [deciding, other_of(deciding)] {
        let in_force = match which {
            Which::Soft => deadlines.soft,
            Which::Hard => deadlines.hard,
        };
        if in_force.is_some_and(|stated| stated.by == By::Source) {
            if let Some(reason) = deadline::reason(raw, which) {
                if !said.contains(&reason) {
                    said.push(reason);
                }
            }
        }
    }
    (!said.is_empty()).then(|| said.join("; "))
}

/// The deadline that is not `which`.
fn other_of(which: Which) -> Which {
    match which {
        Which::Soft => Which::Hard,
        Which::Hard => Which::Soft,
    }
}

/// The refusal of an id more than one project reports, or keeps an entry
/// under, naming them and how to choose (§FS-022-deadlines.7.2).
fn ambiguous(id: &str, projects: &[String]) -> EphorError {
    let places: Vec<String> = projects
        .iter()
        .map(|project| format!("in {project}"))
        .collect();
    let choices: Vec<String> = projects
        .iter()
        .map(|project| format!("--project {project}"))
        .collect();
    EphorError::Command(format!(
        "'{id}' names a matter {}; say which with {}",
        listed(&places, "and"),
        listed(&choices, "or")
    ))
}

/// `a`, `a and b`, `a, b and c`.
fn listed(names: &[String], last: &str) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., final_one] => format!("{} {last} {final_one}", rest.join(", ")),
    }
}

/// What a row says of a matter in the feed, in the shape an entry keeps it.
fn about(item: &Item) -> Entry {
    Entry {
        project: item.project.clone(),
        kind: Some(item.kind.label().to_string()),
        title: item.title.clone(),
        url: item.url.clone(),
        ..Entry::default()
    }
}

/// The row for a matter in the feed.
fn row_of_item(item: &Item, deadlines: &Deadlines, group: Group, clock: Clock) -> Option<Row> {
    let (deciding, at) = deadlines.deciding(clock)?;
    let said = deadline::said(&item.raw);
    // What the source states, where the reader's word is what is in force or
    // the reader set it aside (§FS-022-deadlines.2.3).
    let beside = |which: Which| {
        said.get(which)
            .filter(|_| deadlines.get(which).map(|stated| stated.by) != Some(By::Source))
    };
    let source = SourceSays {
        soft: beside(Which::Soft),
        hard: beside(Which::Hard),
    };
    Some(Row {
        id: item.id.clone(),
        project: item.project.clone(),
        kind: Some(item.kind.label().to_string()),
        title: item.title.clone(),
        url: item.url.clone(),
        group,
        deciding,
        at,
        left_seconds: (at - clock.now).num_seconds(),
        left: deadline::left(clock.now, at),
        soft: deadlines.soft,
        hard: deadlines.hard,
        source: (source.soft.is_some() || source.hard.is_some()).then_some(source),
        reason: reason_of(&item.raw, *deadlines, deciding),
        in_feed: true,
    })
}

/// The row for a kept entry no watched feed reports, judged from the
/// reader's word alone (§FS-022-deadlines.5.3).
fn row_of_entry(
    key: &str,
    entry: &Entry,
    deadlines: &Deadlines,
    group: Group,
    clock: Clock,
) -> Option<Row> {
    let (deciding, at) = deadlines.deciding(clock)?;
    Some(Row {
        id: key.to_string(),
        project: entry.project.clone(),
        kind: entry.kind.clone(),
        title: entry.title.clone(),
        url: entry.url.clone(),
        group,
        deciding,
        at,
        left_seconds: (at - clock.now).num_seconds(),
        left: deadline::left(clock.now, at),
        soft: deadlines.soft,
        hard: deadlines.hard,
        source: None,
        reason: None,
        in_feed: false,
    })
}

/// A time on `zone`'s clock, as a row and a sentence say it: `Dec 8 23:59`.
fn on_clock<Z: TimeZone>(at: DateTime<Utc>, zone: &Z) -> String
where
    Z::Offset: Display,
{
    at.with_timezone(zone).format("%b %-d %H:%M").to_string()
}

/// A length as the configuration writes it: `3d`, `12h`, `2w`
/// (§FS-022-deadlines.3.1).
fn length(span: TimeDelta) -> String {
    let minutes = span.num_minutes();
    if minutes <= 0 {
        return "0h".to_string();
    }
    for (unit, size) in [('w', 60 * 24 * 7), ('d', 60 * 24), ('h', 60)] {
        if minutes % size == 0 {
            return format!("{}{unit}", minutes / size);
        }
    }
    format!("{minutes}m")
}

#[cfg(test)]
#[path = "timing_tests.rs"]
mod tests;
