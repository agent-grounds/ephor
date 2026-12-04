//! A matter's deadlines (§FS-022-deadlines): what its source states, what the
//! reader set, which of them stands, and where it stands at a given moment.
//!
//! Core (§AR-001-layers.1): every function here is handed `now`, the length
//! that counts as near and the zone it needs, and nothing here reads a file,
//! the clock or the environment. The reader's own entries are read by the
//! engine and handed in as [`Own`]; the reading that merges a project's
//! matters writes what is in force onto each one, at every reading and never
//! into the cache (§AR-006-matters.1).

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Datelike, LocalResult, NaiveDate, NaiveDateTime, SubsecRound, TimeDelta};
use chrono::{TimeZone, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::matter::Matter;

/// The reserved `raw` key a source states its soft deadline under
/// (§FS-022-deadlines.2.1).
pub const SOFT: &str = "soft_deadline";
/// The reserved `raw` key a source states its hard deadline under
/// (§FS-022-deadlines.2.1).
pub const HARD: &str = "hard_deadline";
/// The reserved `raw` keys a source says why it states each deadline under,
/// in its own few words (§FS-022-deadlines.2.1). A forge's adapter fills the
/// one beside the date it took from somewhere with where; ephor only repeats
/// it. A reason travels with its own deadline, so the row never gives one
/// for a time that is not in force.
pub const SOFT_REASON: &str = "soft_deadline_reason";
/// See [`SOFT_REASON`].
pub const HARD_REASON: &str = "hard_deadline_reason";
/// ephor's own annotation of what is in force, written at every reading and
/// never stored (§FS-022-deadlines.9). A report's own key of this name is
/// not read (§FS-022-deadlines.2.1).
pub const IN_FORCE: &str = "deadline";

/// What `defaults.deadline_near` is where the site says nothing
/// (§FS-022-deadlines.3.1).
pub fn near_default() -> TimeDelta {
    TimeDelta::days(3)
}

/// One of the two deadlines a matter may carry (§FS-022-deadlines.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Which {
    Soft,
    Hard,
}

impl Which {
    /// How a row and a sentence name it.
    pub fn label(self) -> &'static str {
        match self {
            Which::Soft => "soft",
            Which::Hard => "hard",
        }
    }

    /// The `raw` key a source states it under (§FS-022-deadlines.2.1).
    pub fn key(self) -> &'static str {
        match self {
            Which::Soft => SOFT,
            Which::Hard => HARD,
        }
    }

    /// The `raw` key a source says why it states it under
    /// (§FS-022-deadlines.2.1).
    pub fn reason_key(self) -> &'static str {
        match self {
            Which::Soft => SOFT_REASON,
            Which::Hard => HARD_REASON,
        }
    }
}

/// Whose word a deadline in force is (§FS-022-deadlines.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    Source,
    Reader,
}

/// One deadline in force: when, and who said it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stated {
    pub at: DateTime<Utc>,
    pub by: By,
}

/// The deadlines in force on one matter, as the `deadline` annotation carries
/// them (§FS-022-deadlines.9). Either may be absent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deadlines {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soft: Option<Stated>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hard: Option<Stated>,
}

/// The moment a standing is judged at, and how far ahead a hard deadline
/// counts as near; zero means never near (§FS-022-deadlines.3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    pub now: DateTime<Utc>,
    pub near: TimeDelta,
}

/// Where what is in force stands (§FS-022-deadlines.3), most pressing first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Standing {
    HardPassed,
    HardNear,
    SoftPassed,
    Ahead,
}

/// A moment in a deadline's life that brings a read matter back
/// (§FS-022-deadlines.4), least severe first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Crossing {
    Soft,
    Near,
    Hard,
}

impl Deadlines {
    /// What the `deadline` annotation on a report's `raw` says is in force:
    /// empty where it is absent or malformed.
    pub fn of_raw(raw: &Value) -> Deadlines {
        raw.get(IN_FORCE)
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.soft.is_none() && self.hard.is_none()
    }

    pub fn get(&self, which: Which) -> Option<Stated> {
        match which {
            Which::Soft => self.soft,
            Which::Hard => self.hard,
        }
    }

    /// The table of §FS-022-deadlines.3, judged in its order. None where
    /// nothing is in force; a finished matter is the caller's to leave out.
    pub fn standing(&self, clock: Clock) -> Option<Standing> {
        if self.is_empty() {
            return None;
        }
        if let Some(hard) = self.hard {
            if hard.at <= clock.now {
                return Some(Standing::HardPassed);
            }
            if clock.near > TimeDelta::zero() && hard.at - clock.now <= clock.near {
                return Some(Standing::HardNear);
            }
        }
        if self.soft.is_some_and(|soft| soft.at <= clock.now) {
            return Some(Standing::SoftPassed);
        }
        Some(Standing::Ahead)
    }

    /// The deadline the standing is about, and its time: the hard one where
    /// it passed or is near, the soft one where it passed, and otherwise the
    /// earliest still ahead (§FS-022-deadlines.3).
    pub fn deciding(&self, clock: Clock) -> Option<(Which, DateTime<Utc>)> {
        match self.standing(clock)? {
            Standing::HardPassed | Standing::HardNear => {
                self.hard.map(|hard| (Which::Hard, hard.at))
            }
            Standing::SoftPassed => self.soft.map(|soft| (Which::Soft, soft.at)),
            Standing::Ahead => [(Which::Hard, self.hard), (Which::Soft, self.soft)]
                .into_iter()
                .filter_map(|(which, stated)| Some((which, stated?.at)))
                .filter(|(_, at)| *at > clock.now)
                .min_by_key(|(_, at)| *at),
        }
    }

    /// Every crossing that has fired by `clock.now`, each told apart by the
    /// time of the deadline it belongs to (§FS-022-deadlines.4): the soft
    /// deadline passing, the hard one coming near (never where near is zero),
    /// and the hard one passing. Once the hard deadline has passed, its
    /// passing is the crossing it is about and its coming near is over, so a
    /// passing put away is not brought back as near by a longer near
    /// (§FS-022-deadlines.4.3).
    pub fn fired(&self, clock: Clock) -> Vec<(Crossing, DateTime<Utc>)> {
        let mut fired = Vec::new();
        if let Some(soft) = self.soft.filter(|soft| soft.at <= clock.now) {
            fired.push((Crossing::Soft, soft.at));
        }
        if let Some(hard) = self.hard {
            if hard.at <= clock.now {
                fired.push((Crossing::Hard, hard.at));
            } else if clock.near > TimeDelta::zero()
                && hard.at.checked_sub_signed(clock.near).unwrap_or(hard.at) <= clock.now
            {
                fired.push((Crossing::Near, hard.at));
            }
        }
        fired
    }

    /// When the next crossing fires, after `clock.now`: what a surface
    /// waits for before it reads the deadlines again (§FS-022-deadlines.8).
    pub fn next_crossing(&self, clock: Clock) -> Option<DateTime<Utc>> {
        let near = self
            .hard
            .filter(|_| clock.near > TimeDelta::zero())
            .and_then(|hard| hard.at.checked_sub_signed(clock.near));
        [
            self.soft.map(|soft| soft.at),
            near,
            self.hard.map(|hard| hard.at),
        ]
        .into_iter()
        .flatten()
        .filter(|at| *at > clock.now)
        .min()
    }
}

impl Standing {
    /// A hard deadline near or passed reads as waiting (§FS-022-deadlines.4.2).
    pub fn pressing(self) -> bool {
        matches!(self, Standing::HardPassed | Standing::HardNear)
    }

    /// Anything but ahead is due (§FS-022-deadlines.3).
    pub fn due(self) -> bool {
        self != Standing::Ahead
    }

    /// Where it sorts inside a category, most pressing first
    /// (§FS-003-feed-categories.6).
    pub fn rank(self) -> u8 {
        match self {
            Standing::HardPassed => 0,
            Standing::HardNear => 1,
            Standing::SoftPassed => 2,
            Standing::Ahead => 3,
        }
    }

    /// The group heading the timing reading lists it under
    /// (§FS-022-deadlines.6.1).
    pub fn heading(self) -> &'static str {
        match self {
            Standing::HardPassed => "hard deadline passed",
            Standing::HardNear => "hard deadline near",
            Standing::SoftPassed => "soft deadline passed",
            Standing::Ahead => "ahead",
        }
    }
}

impl Crossing {
    /// Why the matter is back, after the row's `⟳ ` (§FS-022-deadlines.4.1).
    pub fn reason(self) -> &'static str {
        match self {
            Crossing::Hard => "the hard deadline passed",
            Crossing::Near => "the hard deadline is near",
            Crossing::Soft => "the soft deadline passed",
        }
    }
}

/// How long is left until `at`, or how long ago it was: `in 2d`, `2d ago`,
/// `now` (§FS-022-deadlines.6.1). The grain of a row's age: minutes under an
/// hour, hours under two days, then days. A time still ahead is rounded up
/// at its grain, so what is left is never said shorter than it is; one that
/// passed is rounded down, and under a minute ago it is `now`.
pub fn left(now: DateTime<Utc>, at: DateTime<Utc>) -> String {
    let delta = at - now;
    if delta > TimeDelta::zero() {
        let seconds = delta.num_seconds().unsigned_abs() + u64::from(delta.subsec_nanos() > 0);
        let minutes = seconds.div_ceil(60);
        let hours = seconds.div_ceil(60 * 60);
        let span = if minutes < 60 {
            format!("{minutes}m")
        } else if hours < 48 {
            format!("{hours}h")
        } else {
            format!("{}d", seconds.div_ceil(60 * 60 * 24))
        };
        return format!("in {span}");
    }
    let minutes = delta.num_minutes().unsigned_abs();
    if minutes < 1 {
        return "now".to_string();
    }
    let span = if minutes < 60 {
        format!("{minutes}m")
    } else if minutes / 60 < 48 {
        format!("{}h", minutes / 60)
    } else {
        format!("{}d", minutes / 60 / 24)
    };
    format!("{span} ago")
}

/// The one phrase a row carries after its title (§FS-022-deadlines.9):
/// `hard deadline passed 2d ago`, `hard deadline in 2d`,
/// `soft deadline passed 3h ago`, `soft deadline in 5d`. None where nothing
/// is in force.
pub fn phrase(deadlines: &Deadlines, clock: Clock) -> Option<(Standing, String)> {
    let standing = deadlines.standing(clock)?;
    let (which, at) = deadlines.deciding(clock)?;
    let when = left(clock.now, at);
    let said = match standing {
        Standing::HardPassed | Standing::SoftPassed if when == "now" => {
            format!("{} deadline passed just now", which.label())
        }
        Standing::HardPassed | Standing::SoftPassed => {
            format!("{} deadline passed {when}", which.label())
        }
        Standing::HardNear | Standing::Ahead => format!("{} deadline {when}", which.label()),
    };
    Some((standing, said))
}

/// What a source states about one matter's deadlines, read from its report
/// (§FS-022-deadlines.2.1). A value that does not read as a time is left out
/// of `soft` and `hard` and kept in `unreadable`, as the source wrote it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    pub soft: Option<DateTime<Utc>>,
    pub hard: Option<DateTime<Utc>>,
    pub unreadable: Vec<(Which, String)>,
}

impl Said {
    pub fn get(&self, which: Which) -> Option<DateTime<Utc>> {
        match which {
            Which::Soft => self.soft,
            Which::Hard => self.hard,
        }
    }
}

/// What a report's `raw` states under the two reserved keys
/// (§FS-022-deadlines.2.1). A key that is absent, or null, is silence.
pub fn said(raw: &Value) -> Said {
    let mut said = Said::default();
    for which in [Which::Soft, Which::Hard] {
        let read = match raw.get(which.key()) {
            None | Some(Value::Null) => continue,
            Some(Value::String(text)) => read_source(text).ok_or_else(|| text.clone()),
            Some(other) => Err(other.to_string()),
        };
        match (read, which) {
            (Ok(at), Which::Soft) => said.soft = Some(at),
            (Ok(at), Which::Hard) => said.hard = Some(at),
            (Err(text), _) => said.unreadable.push((which, text)),
        }
    }
    said
}

/// Why the source states the `which` deadline a report's `raw` carries,
/// where it says (§FS-022-deadlines.2.1): its words under that deadline's
/// reason key, trimmed. None where it says nothing, or nothing but blanks, or
/// not as a string, and where it states no such deadline: a reason is about
/// a date.
pub fn reason(raw: &Value, which: Which) -> Option<String> {
    raw.get(which.key())?;
    raw.get(which.reason_key())
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|said| !said.is_empty())
        .map(String::from)
}

/// What a source is told it may write, after a time of its that does not
/// read (§FS-022-deadlines.2.1).
pub const SOURCE_FORMS: &str =
    "write an instant with its offset (2026-12-10T17:00:00Z) or a date (2026-12-10)";

/// A source's time (§FS-022-deadlines.2.1): an RFC 3339 instant with any
/// offset, to the second, or a bare `YYYY-MM-DD`, which is 23:59:59 UTC of
/// that day. None for anything else, a two-digit year or an unpadded field
/// among it.
pub fn read_source(text: &str) -> Option<DateTime<Utc>> {
    let text = text.trim();
    if !shaped(text) {
        return None;
    }
    if let Ok(at) = DateTime::parse_from_rfc3339(text) {
        return within(at.with_timezone(&Utc));
    }
    let day = NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()?;
    within(day.and_hms_opt(23, 59, 59)?.and_utc())
}

/// Whether `text` is written as a time is (§FS-022-deadlines.2.1,
/// §FS-022-deadlines.7.1), before chrono reads it: a date of four, two and
/// two digits, alone or followed by `T` and a time of two and two digits,
/// with two more for the second where there is one, and the fraction and
/// offset after that left for chrono to read. chrono alone would take
/// `26-12-10` as the year 26, `2026-1-5` unpadded, and a 60th second no
/// RFC 3339 reader takes.
fn shaped(text: &str) -> bool {
    let bytes = text.as_bytes();
    let digits = |from: usize, to: usize| {
        bytes
            .get(from..to)
            .is_some_and(|part| part.iter().all(u8::is_ascii_digit))
    };
    let is = |at: usize, byte: u8| bytes.get(at) == Some(&byte);
    if !(digits(0, 4) && is(4, b'-') && digits(5, 7) && is(7, b'-') && digits(8, 10)) {
        return false;
    }
    if bytes.len() == 10 {
        return true;
    }
    let time = is(10, b'T') || is(10, b't');
    if !(time && digits(11, 13) && is(13, b':') && digits(14, 16)) {
        return false;
    }
    match bytes.get(16) {
        None => true,
        Some(b':') => digits(17, 19) && &bytes[17..19] < b"60".as_slice(),
        Some(_) => false,
    }
}

/// An instant as ephor keeps every deadline (§FS-022-deadlines.1): to the
/// second, a fraction dropped, and one every RFC 3339 reader takes, its year
/// written in four digits; None for one before the year 1 or after 9999.
fn within(at: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let at = at.trunc_subsecs(0);
    (1..=9999).contains(&at.year()).then_some(at)
}

/// The reader's word on one deadline (§FS-022-deadlines.2.3,
/// §FS-022-deadlines.2.4), kept as `{"at": "<instant>"}` or
/// `{"none": "<instant the source stated>"}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Word {
    /// This time stands, whatever the source says.
    At(DateTime<Utc>),
    /// What the source states is set aside while it keeps stating this time.
    #[serde(rename = "none")]
    Aside(DateTime<Utc>),
}

/// The reader's entry for one matter (§FS-022-deadlines.5), with what the
/// matter was called when it was last written, so it can be listed after its
/// row is gone (§FS-022-deadlines.5.3).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// The project the entry is kept under. The file says it once, as the
    /// key the project's entries are kept under, and reading fills it in.
    #[serde(skip)]
    pub project: String,
    /// The matter's subject when the entry was last written: how it is found
    /// again after the row's key changes (§FS-022-deadlines.5.2).
    pub subject: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soft: Option<Word>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hard: Option<Word>,
    pub set_at: DateTime<Utc>,
}

impl Entry {
    pub fn word(&self, which: Which) -> Option<Word> {
        match which {
            Which::Soft => self.soft,
            Which::Hard => self.hard,
        }
    }

    pub fn set(&mut self, which: Which, word: Option<Word>) {
        match which {
            Which::Soft => self.soft = word,
            Which::Hard => self.hard = word,
        }
    }
}

/// The reader's entries for one project's matters, keyed by matter key.
pub type Own = BTreeMap<String, Entry>;

/// Every entry the reader keeps, by project and then by matter key: two
/// projects may report one id, and each keeps its own entry for it
/// (§FS-022-deadlines.5).
pub type Kept = BTreeMap<String, Own>;

/// One deadline in force (§FS-022-deadlines.2.3, §FS-022-deadlines.2.4): the
/// reader's time stands; the reader's `none` sets the source aside only while
/// the source still states the time it was set against; otherwise the source's
/// word.
pub fn in_force(source: Option<DateTime<Utc>>, word: Option<Word>) -> Option<Stated> {
    match (source, word) {
        // A store written by hand may hold a fraction of a second; what is
        // in force is to the second all the same (§FS-022-deadlines.1).
        (_, Some(Word::At(at))) => Some(Stated {
            at: at.trunc_subsecs(0),
            by: By::Reader,
        }),
        (Some(stated), Some(Word::Aside(aside))) if stated == aside => None,
        (Some(at), _) => Some(Stated { at, by: By::Source }),
        (None, _) => None,
    }
}

/// The deadlines the reader set aside on a matter whose `raw` carries what is
/// in force, each with the time its source states: one the source states while
/// nothing of its kind is in force, which only a `none` set against that very
/// time leaves so (§FS-022-deadlines.2.4, §FS-022-deadlines.6.5).
pub fn set_aside(raw: &Value) -> Vec<(Which, DateTime<Utc>)> {
    let source = said(raw);
    let in_force = Deadlines::of_raw(raw);
    [Which::Soft, Which::Hard]
        .into_iter()
        .filter(|which| in_force.get(*which).is_none())
        .filter_map(|which| Some((which, source.get(which)?)))
        .collect()
}

/// The reader's entry for a matter: the one under its key, else one written
/// for the same subject under a key no matter in `keys` has any more
/// (§FS-022-deadlines.5.2).
pub fn entry_for<'a>(
    own: &'a Own,
    key: &str,
    subject: &str,
    keys: &BTreeSet<&str>,
) -> Option<&'a Entry> {
    own.get(key).or_else(|| {
        own.iter()
            .find(|(kept, entry)| entry.subject == subject && !keys.contains(kept.as_str()))
            .map(|(_, entry)| entry)
    })
}

/// Write what is in force onto each matter's `raw` under [`IN_FORCE`], after
/// taking away any key a report carried under that name
/// (§FS-022-deadlines.2.1, §FS-022-deadlines.9). The whole key is absent where
/// nothing is in force.
pub fn annotate(matters: &mut [Matter], own: &Own) {
    let keys: BTreeSet<String> = matters
        .iter()
        .map(|matter| matter.key.as_str().to_string())
        .collect();
    let keys: BTreeSet<&str> = keys.iter().map(String::as_str).collect();
    // An entry filed under a key no row has is the only one found by subject,
    // so the subject is worked out only where such an entry exists.
    let orphaned = own.keys().any(|kept| !keys.contains(kept.as_str()));
    for matter in matters.iter_mut() {
        if let Some(raw) = matter.raw.as_object_mut() {
            raw.remove(IN_FORCE);
        }
        let entry = match own.get(matter.key.as_str()) {
            Some(entry) => Some(entry),
            None if orphaned => entry_for(own, matter.key.as_str(), &matter.subject(), &keys),
            None => None,
        };
        let source = said(&matter.raw);
        let deadlines = Deadlines {
            soft: in_force(source.soft, entry.and_then(|entry| entry.soft)),
            hard: in_force(source.hard, entry.and_then(|entry| entry.hard)),
        };
        if deadlines.is_empty() {
            continue;
        }
        if matter.raw.is_null() {
            matter.raw = Value::Object(serde_json::Map::new());
        }
        if let Some(raw) = matter.raw.as_object_mut() {
            raw.insert(
                IN_FORCE.to_string(),
                serde_json::to_value(deadlines).expect("deadlines serialize"),
            );
        }
    }
}

/// What the reader typed for one deadline (§FS-022-deadlines.7.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    At(DateTime<Utc>),
    /// `none`: set aside what the source states.
    Aside,
    /// `clear`: take the reader's word back.
    Clear,
}

/// The tail of every refusal of a time, naming every form that reads
/// (§FS-022-deadlines.7.1).
const FORMS: &str = "write a date (2026-12-10), a date and time (2026-12-10T17:00), an instant with its offset, a length from now (3d, 12h, 2w), none or clear";

impl When {
    /// One `<WHEN>` token, the table of §FS-022-deadlines.7.1: a date or a
    /// date and time on `zone`'s clock, an instant with its offset, a length
    /// from `now`, `none` or `clear`.
    pub fn read<Z: TimeZone>(text: &str, now: DateTime<Utc>, zone: &Z) -> Result<When, String> {
        let text = text.trim();
        let refused = || format!("'{text}' is not a time ephor reads: {FORMS}");
        match text {
            "none" => return Ok(When::Aside),
            "clear" => return Ok(When::Clear),
            _ => {}
        }
        // One `+` may stand before a length; a second sign, or a `-`, is
        // not a length from now.
        let length = text.strip_prefix('+').unwrap_or(text);
        if length.starts_with(['+', '-']) {
            return Err(refused());
        }
        if let Ok(length) = crate::interval::read(
            length,
            &[
                crate::interval::Unit::Minute,
                crate::interval::Unit::Hour,
                crate::interval::Unit::Day,
                crate::interval::Unit::Week,
            ],
        ) {
            // Cut to the second, as every deadline is, so the line `D`
            // opens holding reads back as this same instant
            // (§FS-022-deadlines.8.2).
            return now
                .checked_add_signed(length)
                .and_then(within)
                .map(When::At)
                .ok_or_else(refused);
        }
        if !shaped(text) {
            return Err(refused());
        }
        if let Ok(at) = DateTime::parse_from_rfc3339(text) {
            return within(at.with_timezone(&Utc))
                .map(When::At)
                .ok_or_else(refused);
        }
        let local = if let Ok(day) = NaiveDate::parse_from_str(text, "%Y-%m-%d") {
            day.and_hms_opt(23, 59, 59).ok_or_else(refused)?
        } else {
            ["%Y-%m-%dT%H:%M", "%Y-%m-%dT%H:%M:%S"]
                .iter()
                .find_map(|form| NaiveDateTime::parse_from_str(text, form).ok())
                .ok_or_else(refused)?
        };
        // Only an instant the clock itself shows as the time typed is that
        // time: at the very edge of a change of offset, a zone may offer one
        // that the clock shows an hour apart (§FS-022-deadlines.7.1).
        let candidates = match zone.from_local_datetime(&local) {
            LocalResult::Single(at) => vec![at],
            LocalResult::Ambiguous(one, other) => vec![one, other],
            LocalResult::None => Vec::new(),
        };
        let earliest = candidates
            .into_iter()
            .map(|at| at.with_timezone(&Utc))
            .filter(|at| at.with_timezone(zone).naive_local() == local)
            .min();
        match earliest {
            Some(at) => within(at).map(When::At).ok_or_else(refused),
            None => Err(format!(
                "'{text}' is not a time ephor reads: the clock here skips {}, in the hour a change of its offset leaves out; {FORMS}",
                local.format("%H:%M on %Y-%m-%d")
            )),
        }
    }
}

/// What the reader asked of a matter's two deadlines, from `ephor deadline`'s
/// flags or `D`'s line (§FS-022-deadlines.8.2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Change {
    pub soft: Option<When>,
    pub hard: Option<When>,
}

impl Change {
    /// The prompt's line: one or two pairs, `soft <when>` and `hard <when>`,
    /// in either order (§FS-022-deadlines.8.2).
    pub fn read<Z: TimeZone>(line: &str, now: DateTime<Utc>, zone: &Z) -> Result<Change, String> {
        let refused = || {
            format!(
                "'{}' is not a deadline ephor reads: write soft <when>, hard <when> or both",
                line.trim()
            )
        };
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.is_empty() || words.len() % 2 != 0 || words.len() > 4 {
            return Err(refused());
        }
        let mut change = Change::default();
        for pair in words.chunks(2) {
            let slot = match pair[0] {
                "soft" => &mut change.soft,
                "hard" => &mut change.hard,
                _ => return Err(refused()),
            };
            if slot.is_some() {
                return Err(refused());
            }
            *slot = Some(When::read(pair[1], now, zone)?);
        }
        Ok(change)
    }

    pub fn get(&self, which: Which) -> Option<When> {
        match which {
            Which::Soft => self.soft,
            Which::Hard => self.hard,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.soft.is_none() && self.hard.is_none()
    }
}

/// What is due across a set of matters, by standing (§FS-019-waiting.3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Due {
    pub hard_passed: usize,
    pub hard_near: usize,
    pub soft_passed: usize,
}

impl Due {
    pub fn total(&self) -> usize {
        self.hard_passed + self.hard_near + self.soft_passed
    }

    /// The Waiting line's sentence: `deadlines: 3 due`.
    pub fn say(&self) -> String {
        format!("deadlines: {} due", self.total())
    }

    /// Count one matter's standing; ahead counts for nothing.
    pub fn count(&mut self, standing: Standing) {
        match standing {
            Standing::HardPassed => self.hard_passed += 1,
            Standing::HardNear => self.hard_near += 1,
            Standing::SoftPassed => self.soft_passed += 1,
            Standing::Ahead => {}
        }
    }
}

#[cfg(test)]
#[path = "deadline_tests.rs"]
pub(crate) mod tests;
