//! Cached feed state under `~/.local/state/ephor/`: one JSON document per
//! project plus a global `seen.json` for unread tracking. Writes are atomic
//! (tmp file + rename) so an interrupted refresh never corrupts state, and a
//! project's cache is written under its lock (§AR-006-matters.4).

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::deadline::{Clock, Crossing};
use crate::error::{EphorError, Result};
use crate::feed::deadline_store::Store;
use crate::feed::history::History;
use crate::feed::model::Item;
use crate::matter::Matter;
use crate::paths;

/// What model the stored matters are in. The cache is a cache
/// (§AR-006-matters.4): a model change rebuilds it rather than migrating it,
/// because everything in it can be fetched again. `seen` is the one part that
/// survives, and it lives in its own file for exactly that reason. Model 3
/// keeps a source's answer per history (§FS-001-forge-interface.6.1).
pub const MODEL: u32 = 3;

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ProjectFeed {
    pub project: String,
    /// When a refresh run last asked this project: *a refresh produced this
    /// cache* (§AR-006-matters.4). Not the project's age, which is its
    /// histories' (§FS-011-command-line.12).
    #[serde(default)]
    pub fetched_at: Option<DateTime<Utc>>,
    /// The model the matters below were stored in. An older one is dropped on
    /// load; a refresh fills it again.
    #[serde(default)]
    pub model: u32,
    /// Bumped by every write of this file, so a reader can tell a newer cache
    /// from the one it shows even where the project's age did not move
    /// (§FS-001-forge-interface.7.1).
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub providers: BTreeMap<String, ProviderSlot>,
    /// The reader's deadlines for this feed's matters
    /// (§FS-022-deadlines.5). Attached by [`load_feed`] and never stored: the
    /// cache holds what sources said, and this is the reader's word
    /// (§AR-006-matters.4).
    #[serde(skip)]
    pub own: crate::deadline::Own,
}

/// Per-source results. A failing source keeps its last-good matters with
/// `stale: true` so one flaky source never blanks the feed.
///
/// What a refresh keeps is `histories`, one per capability the source answers
/// (§FS-001-forge-interface.6.1). Everything else here is what the slot as a
/// whole reads as, derived from them on every write
/// ([`crate::feed::history`]): the reports in the one order the merge reads
/// them (§AR-008-pipeline.2), and whether the source answered.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProviderSlot {
    /// When every history last answered completely: the oldest of their
    /// times, or none while any has never answered.
    #[serde(default)]
    pub fetched_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default)]
    pub stale: bool,
    /// The failure was "could not reach the destination" rather than anything
    /// the reader can fix — so the matters below are last-good data waiting
    /// out a network, not evidence that this source has nothing. Written only
    /// when true: a healthy slot should not carry a field about how it failed.
    #[serde(default, skip_serializing_if = "is_false")]
    pub unreachable: bool,
    /// What this source reported, as matters (§AR-006-matters.1).
    #[serde(default)]
    pub matters: Vec<Matter>,
    /// The source's answer per history (§AR-006-matters.4).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub histories: Vec<History>,
    /// Last successful fetch declaration per forge block, in configuration
    /// order; None for a block never successfully probed. Data failure does
    /// not roll this back (§FS-001-forge-interface.6.1). Empty for whole sources.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub declarations: Vec<Option<Vec<String>>>,
}

impl ProviderSlot {
    /// Current freshness requirements, distinct from retained report ownership
    /// (§FS-001-forge-interface.6.1).
    pub fn required_histories(&self) -> impl Iterator<Item = &History> {
        self.histories.iter().filter(|history| history.required())
    }
    /// The history answering `capability`, or the whole answer for None.
    pub fn history(&self, capability: Option<&str>) -> Option<&History> {
        self.histories
            .iter()
            .find(|history| history.capability.as_deref() == capability)
    }

    /// A slot that carries no histories — one written by hand rather than by a
    /// refresh — reads as one whole answer, asked and answered when it says.
    fn normalize(&mut self, stamped: Option<DateTime<Utc>>) {
        if !self.histories.is_empty() {
            return;
        }
        self.histories.push(History {
            capability: None,
            retained_only: false,
            asked_at: self.fetched_at.or(stamped),
            answered_at: self.fetched_at,
            error: self.error.clone(),
            stale: self.stale,
            unreachable: self.unreachable,
            cursor: None,
            blocks: vec![self.matters.len()],
        });
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl ProjectFeed {
    /// Everything every source reported, in provider-name order.
    pub fn reports(&self) -> impl Iterator<Item = &Matter> {
        self.providers.values().flat_map(|slot| slot.matters.iter())
    }

    /// The project's matters as the reader sees them: reports of one subject
    /// merged into one matter (§FS-003-feed-categories.5), and matters that
    /// reference each other linked (§FS-007-matters.2). `providers` is ordered
    /// by name, so the merge is the same on every read. Each carries what is in
    /// force of its deadlines, the reader's word over its source's, written
    /// here at every reading and never stored (§FS-022-deadlines.9).
    pub fn matters(&self) -> Vec<Matter> {
        let mut matters =
            crate::matter::link(crate::matter::merge(self.reports().cloned().collect()));
        crate::deadline::annotate(&mut matters, &self.own);
        matters
    }

    /// The project's items as the reader sees them: every source's report,
    /// with a subject that several sources found merged into one row
    /// (§FS-003-feed-categories.5). `providers` is ordered by name, so the
    /// merge is the same on every read.
    ///
    /// The flat shape is a rendering of the matters, not a second copy of
    /// them (§AR-006-matters.3): the surfaces still read it while they are
    /// ported onto the model.
    pub fn items(&self) -> impl Iterator<Item = Item> {
        self.matters()
            .into_iter()
            .map(|matter| matter.as_item())
            .collect::<Vec<_>>()
            .into_iter()
    }

    /// A merged matter keeps every contributing history's stale mark, without
    /// inheriting unrelated failures (§FS-001-forge-interface.6.1).
    pub fn is_stale(&self, item: &Item) -> bool {
        // Keep placement's subject rule: the flat item does not carry a weak
        // attribution claim, which can require its own row (§FS-008-attribution.3).
        let subject = self
            .reports()
            .find(|matter| matter.key.as_str() == item.id)
            .map(Matter::subject)
            .unwrap_or_else(|| Matter::of_item(item).subject());
        self.providers
            .values()
            .any(|slot| crate::feed::history::is_stale(slot, &subject))
    }

    /// How many sources answered at the last refresh — what the *observable*
    /// rung asks about (§FS-006-project-interface.10). Configured and silent
    /// is not being watched, whatever the configuration says.
    ///
    /// None where no refresh produced this cache: never run, or run under an
    /// older model and dropped on load. A dropped cache has no providers in
    /// it, and reading that as "every source failed" would send a reader to
    /// look at credentials when the answer is `ephor refresh`. `fetched_at` is
    /// what tells them apart — blanking clears it, and a refresh always sets
    /// it.
    ///
    /// The monitor slot counts here as it counts among the sources asked, so
    /// the sources answering never outnumber them, and never fall short of
    /// them when every one answered (§FS-021-monitors.17.5).
    pub fn answering(&self) -> Option<usize> {
        self.fetched_at?;
        Some(self.providers.values().filter(|slot| slot.ok).count())
    }

    /// How many of the world's sources answered: [`ProjectFeed::answering`]
    /// without the monitor slot, which is ephor's own reading and so never
    /// makes a project observable or reachable (§FS-021-monitors.17.5).
    pub fn world_answering(&self) -> Option<usize> {
        self.fetched_at?;
        Some(
            self.providers
                .iter()
                .filter(|(name, slot)| slot.ok && name.as_str() != crate::monitors::watch::SLOT)
                .count(),
        )
    }

    /// Why the monitor slot failed at the last refresh, where it did: every
    /// monitor's freshness says it as its cause (§FS-021-monitors.7.2,
    /// §FS-021-monitors.17.3).
    pub fn monitor_slot_error(&self) -> Option<&str> {
        self.providers
            .get(crate::monitors::watch::SLOT)
            .filter(|slot| !slot.ok)
            .map(|slot| slot.error.as_deref().unwrap_or("did not answer"))
    }

    /// Whether the last plain refresh answered a monitor slot: the project
    /// has monitors, declared or kept in its store, and the slot counts as
    /// one of its configured sources (§FS-021-monitors.17.5).
    pub fn has_monitors(&self) -> bool {
        self.providers.contains_key(crate::monitors::watch::SLOT)
    }

    /// How many sources were asked at all. Not the same as how many the
    /// configuration names: a task store is probed rather than
    /// configured (§FS-006-project-interface.7), and a shared source is
    /// declared once for the site and placed here
    /// (§DA-002-fetch-attribution-split) — both are sources of this project's
    /// matters and both write a slot. Counting the configured blocks instead
    /// reported more sources answering than were asked.
    pub fn asked(&self) -> Option<usize> {
        self.fetched_at?;
        Some(self.providers.len())
    }

    /// Every source that did not answer, with what it said. The refresh
    /// reported these when they happened; this is the same fact read back out
    /// of the cache, for a surface asking after the event
    /// (§FS-001-forge-interface.6).
    pub fn silent(&self) -> Vec<(&str, &str, bool)> {
        self.providers
            .iter()
            .filter(|(_, slot)| !slot.ok)
            .map(|(name, slot)| {
                (
                    name.as_str(),
                    slot.error.as_deref().unwrap_or("did not answer"),
                    slot.unreachable,
                )
            })
            .collect()
    }

    /// Whether any source reported a gate for this project — what establishes
    /// the *gated* rung until gate verbs are bound
    /// (§FS-006-project-interface.6).
    pub fn reports_a_gate(&self) -> bool {
        self.items()
            .any(|item| crate::feed::gate::Gate::of(&item).is_some())
    }
}

pub fn feed_dir() -> PathBuf {
    paths::state_dir().join("feed")
}

pub fn feed_path(project_id: &str) -> PathBuf {
    feed_dir().join(format!("{project_id}.json"))
}

fn seen_path() -> PathBuf {
    #[cfg(test)]
    if let Some(path) = TEST_SEEN.with(|seen| seen.borrow().clone()) {
        return path;
    }
    paths::state_dir().join("seen.json")
}

#[cfg(test)]
thread_local! {
    static TEST_SEEN: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Keep this thread's seen store at `path` until the guard drops, so a test of
/// a move that marks a row done never writes the reader's own.
#[cfg(test)]
pub(crate) fn use_test_seen(path: PathBuf) -> TestSeen {
    TEST_SEEN.with(|seen| {
        assert!(seen.borrow().is_none());
        *seen.borrow_mut() = Some(path);
    });
    TestSeen
}

#[cfg(test)]
pub(crate) struct TestSeen;

#[cfg(test)]
impl Drop for TestSeen {
    fn drop(&mut self) {
        TEST_SEEN.with(|seen| *seen.borrow_mut() = None);
    }
}

/// One project's cache, with the reader's deadlines for its matters attached
/// (§FS-022-deadlines.5). Every reading goes through here, so a store of
/// deadlines that does not read stops every reading and names the file
/// (§FS-022-deadlines.5.4).
pub fn load_feed(project_id: &str) -> Result<Option<ProjectFeed>> {
    let Some(mut feed) = read_feed(project_id)? else {
        return Ok(None);
    };
    feed.own = Store::site().for_project(project_id)?;
    Ok(Some(feed))
}

/// One project's cache as stored, with nothing of the reader's attached: what
/// a refresh reads, so a refresh never reads, writes or fails on the reader's
/// deadlines (§AR-006-matters.4), and what the doctor reads to judge what that
/// refresh left (§FS-022-deadlines.5.4).
pub(crate) fn read_feed(project_id: &str) -> Result<Option<ProjectFeed>> {
    let path = feed_path(project_id);
    if !path.exists() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path)
        .map_err(|err| EphorError::Command(format!("Cannot read {}: {err}", path.display())))?;
    let feed: ProjectFeed = serde_json::from_str(&text).map_err(|err| {
        EphorError::Command(format!("Corrupt feed cache {}: {err}", path.display()))
    })?;
    if feed.model != MODEL {
        // A cache in an older model is not migrated: it is dropped, and the
        // next refresh fetches it again (§AR-006-matters.4). What the reader
        // marked read is in `seen.json` and is untouched by this.
        return Ok(Some(ProjectFeed {
            project: feed.project,
            ..ProjectFeed::default()
        }));
    }
    let mut feed = feed;
    let stamped = feed.fetched_at;
    for slot in feed.providers.values_mut() {
        slot.normalize(stamped);
    }
    // Test-only scheduling seam: replace a cache after its bytes were read,
    // before the caller can establish a later observation baseline.
    #[cfg(test)]
    AFTER_TEST_FEED_READ.with(|pending| {
        let hook = {
            let mut pending = pending.borrow_mut();
            if pending
                .as_ref()
                .is_some_and(|(project, _)| project == project_id)
            {
                pending.take().map(|(_, hook)| hook)
            } else {
                None
            }
        };
        if let Some(hook) = hook {
            hook();
        }
    });
    Ok(Some(feed))
}

#[cfg(test)]
type FeedReadHook = (String, Box<dyn FnOnce()>);

#[cfg(test)]
thread_local! {
    static AFTER_TEST_FEED_READ: std::cell::RefCell<Option<FeedReadHook>> = const { std::cell::RefCell::new(None) };
}

/// One-shot, thread-local fixture hook for the initial-read replacement race
/// in §FS-001-forge-interface.7.1. It never changes a non-test cache read.
#[cfg(test)]
pub(crate) fn after_test_feed_read(project: &str, hook: impl FnOnce() + 'static) {
    AFTER_TEST_FEED_READ.with(|pending| {
        assert!(
            pending.borrow().is_none(),
            "a feed-read hook is already installed"
        );
        *pending.borrow_mut() = Some((project.into(), Box::new(hook)));
    });
}

pub fn store_feed(feed: &ProjectFeed) -> Result<()> {
    write_atomic(
        &feed_path(&feed.project),
        &serde_json::to_string_pretty(&ProjectFeed {
            project: feed.project.clone(),
            fetched_at: feed.fetched_at,
            model: MODEL,
            revision: feed.revision,
            providers: feed.providers.clone(),
            own: Default::default(),
        })
        .unwrap(),
    )
}

/// Write one project's cache as a refresh does (§AR-006-matters.4): take the
/// lock on the file, reload the latest cache, let `change` replace only what
/// its run asked, bump the revision, and write it whole. Two refreshes of one
/// project at once then cannot erase each other's answers: the second reads
/// what the first wrote before it replaces anything.
pub fn update<T>(project: &str, change: impl FnOnce(&mut ProjectFeed) -> T) -> Result<T> {
    let changed = update_if(project, |feed| Some(change(feed)))?;
    Ok(changed.expect("a change that always writes wrote"))
}

/// [`update`], for a change that may find nothing to write: None leaves the
/// file, and its revision, as they were.
pub fn update_if<T>(
    project: &str,
    change: impl FnOnce(&mut ProjectFeed) -> Option<T>,
) -> Result<Option<T>> {
    let path = feed_path(project);
    let parent = path.parent().unwrap_or(&path).to_path_buf();
    fs::create_dir_all(&parent)
        .map_err(|err| EphorError::Command(format!("Cannot create {}: {err}", parent.display())))?;
    let lock_path = path.with_extension("json.lock");
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .map_err(|err| {
            EphorError::Command(format!("Cannot open {}: {err}", lock_path.display()))
        })?;
    lock.lock().map_err(|err| {
        EphorError::Command(format!("Cannot lock {}: {err}", lock_path.display()))
    })?;
    let mut feed = read_feed(project)?.unwrap_or_else(|| ProjectFeed {
        project: project.to_string(),
        ..ProjectFeed::default()
    });
    let Some(changed) = change(&mut feed) else {
        return Ok(None);
    };
    feed.revision += 1;
    store_feed(&feed)?;
    drop(lock);
    Ok(Some(changed))
}

/// The deadline crossings the reader put away with a mark, each by the time
/// of the deadline it belongs to (§FS-022-deadlines.4.3). A crossing is still
/// pending where its deadline's time differs from the one recorded here, so a
/// deadline moved to a new time crosses again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Acked {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soft: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hard: Option<DateTime<Utc>>,
}

impl Acked {
    pub fn is_empty(&self) -> bool {
        self.soft.is_none() && self.near.is_none() && self.hard.is_none()
    }

    /// The time the crossing was put away at, where it was.
    pub fn get(&self, crossing: Crossing) -> Option<DateTime<Utc>> {
        match crossing {
            Crossing::Soft => self.soft,
            Crossing::Near => self.near,
            Crossing::Hard => self.hard,
        }
    }

    /// Every crossing that has fired, put away.
    fn of(fired: &[(Crossing, DateTime<Utc>)]) -> Acked {
        let mut acked = Acked::default();
        for (crossing, at) in fired {
            match crossing {
                Crossing::Soft => acked.soft = Some(*at),
                Crossing::Near => acked.near = Some(*at),
                Crossing::Hard => acked.hard = Some(*at),
            }
        }
        acked
    }
}

/// What the reader last saw of one matter. Older stores recorded only when it
/// was read; a store that also remembers the fingerprint lets the row say what
/// moved when the matter comes back (§FS-007-matters.5), so both shapes are
/// read and the fuller one is written. Which deadline crossings were put away
/// is recorded beside it, and a store written before deadlines reads as one
/// that put none away (§FS-022-deadlines.4.3).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Mark {
    Seen {
        read_at: DateTime<Utc>,
        #[serde(default)]
        print: crate::matter::Fingerprint,
        #[serde(default, skip_serializing_if = "Acked::is_empty")]
        due: Acked,
    },
    /// What a store written before fingerprints existed says.
    At(DateTime<Utc>),
}

impl Mark {
    /// What the matter looked like when it was read. It puts away no deadline
    /// crossing; [`Mark::of_at`] is the mark a reader's move leaves.
    pub fn of(matter: &Matter) -> Mark {
        Mark::Seen {
            read_at: matter.updated_at,
            print: matter.fingerprint.clone(),
            due: Acked::default(),
        }
    }

    /// [`Mark::of`], putting away every deadline crossing that has fired by
    /// `clock.now` (§FS-022-deadlines.4.3). A finished matter has none to put
    /// away (§FS-022-deadlines.1).
    pub fn of_at(matter: &Matter, clock: Clock) -> Mark {
        let due = if matter.is_finished() {
            Acked::default()
        } else {
            Acked::of(&matter.deadlines().fired(clock))
        };
        Mark::Seen {
            read_at: matter.updated_at,
            print: matter.fingerprint.clone(),
            due,
        }
    }

    pub fn at(read_at: DateTime<Utc>) -> Mark {
        Mark::Seen {
            read_at,
            print: crate::matter::Fingerprint::default(),
            due: Acked::default(),
        }
    }

    /// The crossings this mark put away; none for a store from before
    /// fingerprints.
    pub fn acked(&self) -> Acked {
        match self {
            Mark::Seen { due, .. } => *due,
            Mark::At(_) => Acked::default(),
        }
    }

    pub fn read_at(&self) -> DateTime<Utc> {
        match self {
            Mark::Seen { read_at, .. } => *read_at,
            Mark::At(read_at) => *read_at,
        }
    }

    /// What the matter looked like when it was read, where the store
    /// remembered it.
    pub fn print(&self) -> Option<&crate::matter::Fingerprint> {
        match self {
            Mark::Seen { print, .. } => Some(print),
            Mark::At(_) => None,
        }
    }
}

pub type Seen = BTreeMap<String, Mark>;

/// Why a matter is back in front of the reader, where the store remembers
/// enough to say (§FS-007-matters.5). None when it was never read, when
/// nothing moved, or when it was read before ephor kept fingerprints — in
/// which case the row reappears as it always did, without inventing a reason.
pub fn resurfacing(seen: &Seen, matter: &Matter) -> Option<String> {
    let mark = seen.get(matter.key.as_str())?;
    if matter.updated_at <= mark.read_at() {
        return None;
    }
    matter.fingerprint.resurfacing(mark.print()?)
}

pub fn load_seen() -> Result<Seen> {
    let path = seen_path();
    if !path.exists() {
        return Ok(Seen::new());
    }
    let text = fs::read_to_string(&path)
        .map_err(|err| EphorError::Command(format!("Cannot read {}: {err}", path.display())))?;
    serde_json::from_str(&text)
        .map_err(|err| EphorError::Command(format!("Corrupt seen file {}: {err}", path.display())))
}

pub fn store_seen(seen: &Seen) -> Result<()> {
    write_atomic(&seen_path(), &serde_json::to_string_pretty(seen).unwrap())
}

/// Whether a matter has moved since the reader last looked at it. The key is
/// the matter's own (§AR-006-matters.4), which is why marking read survives a
/// model rebuild: reading is per version, not per row
/// (§FS-003-feed-categories.2).
pub fn is_unread(seen: &Seen, item: &Item) -> bool {
    match seen.get(&item.id) {
        None => true,
        Some(mark) => item.updated_at > mark.read_at(),
    }
}

/// The most severe deadline crossing that has fired and that the reader has
/// not put away (§FS-022-deadlines.4.1). None where the matter is finished,
/// was never read, or has no deadline in force.
pub fn pending(seen: &Seen, item: &Item, clock: Clock) -> Option<Crossing> {
    if item.is_finished() {
        return None;
    }
    unacked(seen.get(&item.id)?, &item.deadlines(), clock)
}

fn unacked(mark: &Mark, deadlines: &crate::deadline::Deadlines, clock: Clock) -> Option<Crossing> {
    let acked = mark.acked();
    deadlines
        .fired(clock)
        .into_iter()
        .rev()
        .find(|(crossing, at)| acked.get(*crossing) != Some(*at))
        .map(|(crossing, _)| crossing)
}

/// [`is_unread`], or a deadline crossing the reader has not put away: unread
/// is per version and per crossing (§FS-003-feed-categories.2).
pub fn is_unread_at(seen: &Seen, item: &Item, clock: Clock) -> bool {
    is_unread(seen, item) || pending(seen, item, clock).is_some()
}

/// Why a read matter is back (§FS-007-matters.5): what moved, where it moved,
/// and otherwise the crossing that brought it back, `⟳ the soft deadline
/// passed` (§FS-022-deadlines.4.1).
pub fn back(seen: &Seen, matter: &Matter, clock: Clock) -> Option<String> {
    resurfacing(seen, matter).or_else(|| crossed(seen, matter, clock))
}

/// The deadline crossing that brought a read matter back, as its row says it:
/// `⟳ the soft deadline passed` (§FS-022-deadlines.4.1). None where it is
/// finished, was never read, or no crossing is pending.
pub fn crossed(seen: &Seen, matter: &Matter, clock: Clock) -> Option<String> {
    if matter.is_finished() {
        return None;
    }
    let crossing = unacked(seen.get(matter.key.as_str())?, &matter.deadlines(), clock)?;
    Some(format!("⟳ {}", crossing.reason()))
}

fn write_atomic(path: &PathBuf, content: &str) -> Result<()> {
    let parent = path.parent().ok_or_else(|| {
        EphorError::Command(format!("No parent directory for {}", path.display()))
    })?;
    fs::create_dir_all(parent)
        .map_err(|err| EphorError::Command(format!("Cannot create {}: {err}", parent.display())))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, content)
        .map_err(|err| EphorError::Command(format!("Cannot write {}: {err}", tmp.display())))?;
    fs::rename(&tmp, path)
        .map_err(|err| EphorError::Command(format!("Cannot rename {}: {err}", tmp.display())))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matter::{Matter, SubjectKey};

    /// A cache no refresh produced is not every source having failed
    /// (§FS-006-project-interface.10). A cache stored under an older model is
    /// dropped on load, leaving a feed with no providers in it — reading that
    /// as "none answered" sends a reader to look at credentials when the
    /// answer is `ephor refresh`.
    #[test]
    fn a_cache_no_refresh_produced_answers_nothing_rather_than_zero() {
        let never = ProjectFeed {
            project: "widget".to_string(),
            ..ProjectFeed::default()
        };
        assert_eq!(never.answering(), None);

        // What a refresh writes: a stamp, and slots that say how they went.
        let refreshed = ProjectFeed {
            project: "widget".to_string(),
            fetched_at: Some(Utc::now()),
            model: MODEL,
            revision: 1,
            providers: BTreeMap::from([
                (
                    "one".to_string(),
                    ProviderSlot {
                        ok: true,
                        ..ProviderSlot::default()
                    },
                ),
                (
                    "two".to_string(),
                    ProviderSlot {
                        ok: false,
                        ..ProviderSlot::default()
                    },
                ),
            ]),
            ..ProjectFeed::default()
        };
        assert_eq!(refreshed.answering(), Some(1));

        // And a refresh where every source failed is `Some(0)` — the other
        // condition entirely, and the one that means the world is away.
        let silent = ProjectFeed {
            providers: refreshed
                .providers
                .iter()
                .map(|(name, slot)| {
                    (
                        name.clone(),
                        ProviderSlot {
                            ok: false,
                            ..slot.clone()
                        },
                    )
                })
                .collect(),
            ..refreshed
        };
        assert_eq!(silent.answering(), Some(0));

        // §FS-021-monitors.17.5: the monitor slot answering counts among
        // the sources answering as it counts among those asked, and never as
        // the world answering; it says the project has monitors.
        let mut monitors = silent;
        assert!(!monitors.has_monitors());
        monitors.providers.insert(
            crate::monitors::watch::SLOT.to_string(),
            ProviderSlot {
                ok: true,
                ..ProviderSlot::default()
            },
        );
        assert_eq!(monitors.answering(), Some(1));
        assert_eq!(monitors.asked(), Some(3));
        assert_eq!(monitors.world_answering(), Some(0));
        assert!(monitors.has_monitors());
        assert_eq!(monitors.monitor_slot_error(), None);

        // §FS-021-monitors.7.2: a failed slot says why, for every monitor's
        // freshness to say it.
        monitors.providers.insert(
            crate::monitors::watch::SLOT.to_string(),
            ProviderSlot {
                ok: false,
                error: Some("the store cannot be read".to_string()),
                ..ProviderSlot::default()
            },
        );
        assert_eq!(
            monitors.monitor_slot_error(),
            Some("the store cannot be read")
        );
    }

    fn matter(key: &str) -> Matter {
        Matter {
            key: SubjectKey::stated(key),
            kind: crate::feed::model::ItemKind::Pr,
            placement: crate::matter::Placement::on("widget"),
            source: "github-prs".to_string(),
            title: "Retry window".to_string(),
            role: None,
            url: None,
            state: None,
            needs_response: false,
            updated_at: "2026-08-01T10:00:00Z".parse().unwrap(),
            links: Vec::new(),
            discussions: Vec::new(),
            events: Vec::new(),
            fingerprint: Default::default(),
            raw: serde_json::Value::Null,
            settles: false,
        }
    }

    fn feed_with(model: u32) -> String {
        let mut feed = ProjectFeed {
            project: "widget".to_string(),
            fetched_at: None,
            model,
            revision: 0,
            providers: BTreeMap::new(),
            ..ProjectFeed::default()
        };
        feed.providers.insert(
            "github-prs".to_string(),
            ProviderSlot {
                ok: true,
                matters: vec![matter("github-prs:acme/widget#42")],
                ..ProviderSlot::default()
            },
        );
        serde_json::to_string_pretty(&feed).unwrap()
    }

    /// The cache is a cache (§AR-006-matters.4): a store written in an older
    /// model is dropped rather than migrated, and the next refresh fills it.
    #[test]
    fn a_store_in_an_older_model_is_rebuilt_not_migrated() {
        let current: ProjectFeed = serde_json::from_str(&feed_with(MODEL)).unwrap();
        assert_eq!(current.matters().len(), 1);

        // What `load_feed` does with an older model, without touching the
        // filesystem: the project is kept, its matters are not.
        let older: ProjectFeed = serde_json::from_str(&feed_with(MODEL - 1)).unwrap();
        assert_ne!(older.model, MODEL);
        let rebuilt = ProjectFeed {
            project: older.project,
            ..ProjectFeed::default()
        };
        assert_eq!(rebuilt.project, "widget");
        assert_eq!(rebuilt.matters().len(), 0);
    }

    /// `seen` is the one part carried across a rebuild, keyed by matter key —
    /// which is why it lives in its own file and is never written by the
    /// feed store (§AR-006-matters.4).
    #[test]
    fn what_the_reader_marked_read_is_keyed_by_the_matter_and_outlives_the_feed() {
        let matter = matter("github-prs:acme/widget#42");
        let mut seen = Seen::new();
        assert!(is_unread(&seen, &matter.as_item()));

        seen.insert(matter.key.as_str().to_string(), Mark::of(&matter));
        assert!(!is_unread(&seen, &matter.as_item()));

        // The matter moves: it resurfaces, whatever the store did meanwhile.
        let mut moved = matter.clone();
        moved.updated_at = "2026-08-02T10:00:00Z".parse().unwrap();
        assert!(is_unread(&seen, &moved.as_item()));
    }

    /// A row that comes back says what moved, and one read before ephor kept
    /// fingerprints comes back as it always did rather than inventing a reason
    /// (§FS-007-matters.5).
    #[test]
    fn a_matter_that_moved_says_what_moved() {
        let mut matter = matter("github-prs:acme/widget#42");
        matter.state = Some("open".to_string());
        matter.fingerprint = matter.print();

        let mut seen = Seen::new();
        seen.insert(matter.key.as_str().to_string(), Mark::of(&matter));
        assert_eq!(resurfacing(&seen, &matter), None, "nothing moved");

        let mut moved = matter.clone();
        moved.state = Some("closed".to_string());
        moved.updated_at = "2026-08-02T10:00:00Z".parse().unwrap();
        moved.fingerprint = moved.print();
        assert_eq!(
            resurfacing(&seen, &moved).as_deref(),
            Some("⟳ the state moved")
        );

        // A store from before fingerprints says nothing rather than guessing.
        let mut older = Seen::new();
        older.insert(matter.key.as_str().to_string(), Mark::At(matter.updated_at));
        assert_eq!(resurfacing(&older, &moved), None);
    }

    /// Files on a message joined the model without a new one
    /// (§AR-006-matters.4): a store written before them is still in this
    /// model, loads whole, and reads as a source that did not report files,
    /// while one written since keeps "none" apart from "not reported"
    /// (§AR-006-matters.1).
    #[test]
    fn a_store_from_before_files_reads_as_not_reported_and_a_new_one_round_trips() {
        let reported = |attachments: Option<serde_json::Value>| {
            let mut message = serde_json::json!({ "author": "dana", "text": "Is this the one?" });
            if let Some(attachments) = attachments {
                message["attachments"] = attachments;
            }
            let item = Item {
                raw: serde_json::json!({ "threads": [{ "messages": [message] }] }),
                ..matter("chatgw:chat/home#garden").as_item()
            };
            let mut feed: serde_json::Value = serde_json::from_str(&feed_with(MODEL)).unwrap();
            feed["providers"]["github-prs"]["matters"] =
                serde_json::json!([Matter::of_item(&item)]);
            let feed: ProjectFeed =
                serde_json::from_str(&serde_json::to_string(&feed).unwrap()).unwrap();
            assert_eq!(feed.model, MODEL);
            feed.matters()[0].discussions[0].messages[0]
                .attachments
                .clone()
        };
        assert_eq!(reported(None), None);
        assert_eq!(reported(Some(serde_json::json!([]))), Some(Vec::new()));
        let files = reported(Some(
            serde_json::json!([{ "name": "IMG_2041.jpg", "id": "att:1" }]),
        ))
        .expect("a reported file survives the store");
        assert_eq!(files[0].name, "IMG_2041.jpg");
        assert_eq!(files[0].id, serde_json::json!("att:1"));
    }

    /// A store always says which model it is in, so the next release can tell.
    #[test]
    fn the_store_stamps_the_model_it_wrote() {
        let written: serde_json::Value = serde_json::from_str(&feed_with(MODEL)).unwrap();
        assert_eq!(written["model"], MODEL);
        assert!(written["providers"]["github-prs"]["matters"][0]["key"]
            .as_str()
            .is_some());
    }

    /// Two refreshes of one project at once, each replacing only what it
    /// asked, do not erase each other's answers: each writes under the lock
    /// over what the other wrote, and every write bumps the revision
    /// (§AR-006-matters.4, §FS-001-forge-interface.7.1).
    #[test]
    fn concurrent_writes_under_the_lock_keep_each_others_answers() {
        // The cache lives where the environment says; the test runs again in a
        // child whose state is its own, never the reader's.
        if std::env::var_os("EPHOR_263_UNIT_CHILD").is_none() {
            let root = tempfile::Builder::new()
                .prefix("ephor-263-unit-")
                .tempdir()
                .unwrap();
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "feed::cache::tests::concurrent_writes_under_the_lock_keep_each_others_answers",
                    "--nocapture",
                ])
                .env("EPHOR_263_UNIT_CHILD", "1")
                .env("HOME", root.path())
                .env("XDG_STATE_HOME", root.path().join("state"))
                .env("XDG_DATA_HOME", root.path().join("data"))
                .current_dir(root.path())
                .output()
                .unwrap();
            assert!(
                output.status.success()
                    && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }
        const WRITERS: u64 = 8;
        std::thread::scope(|scope| {
            for writer in 0..WRITERS {
                scope.spawn(move || {
                    update("demo", |feed| {
                        // Hold the cache across a read and a write, long enough
                        // that an unlocked writer would overwrite a sibling.
                        std::thread::sleep(std::time::Duration::from_millis(20));
                        feed.providers
                            .insert(format!("source-{writer}"), ProviderSlot::default());
                    })
                    .unwrap();
                });
            }
        });
        let feed = load_feed("demo").unwrap().unwrap();
        assert_eq!(feed.providers.len() as u64, WRITERS, "{:?}", feed.providers);
        assert_eq!(feed.revision, WRITERS, "every write bumps the revision");

        // A change that finds nothing to write leaves the file and revision.
        assert_eq!(update_if("demo", |_| None::<()>).unwrap(), None);
        assert_eq!(load_feed("demo").unwrap().unwrap().revision, WRITERS);
    }

    /// A refresh never reads the reader's deadlines, so one store that does
    /// not read stops every reading, names the file, and stops no refresh
    /// (§FS-022-deadlines.5.4).
    #[test]
    fn a_refresh_goes_on_over_deadlines_that_do_not_read() {
        if std::env::var_os("EPHOR_DEADLINES_UNIT_CHILD").is_none() {
            let root = tempfile::Builder::new()
                .prefix("ephor-deadlines-unit-")
                .tempdir()
                .unwrap();
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "feed::cache::tests::a_refresh_goes_on_over_deadlines_that_do_not_read",
                    "--nocapture",
                ])
                .env("EPHOR_DEADLINES_UNIT_CHILD", "1")
                .env("HOME", root.path())
                .env("XDG_STATE_HOME", root.path().join("state"))
                .env("XDG_DATA_HOME", root.path().join("data"))
                .current_dir(root.path())
                .output()
                .unwrap();
            assert!(
                output.status.success()
                    && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("deadlines.json");
        fs::write(&store, "{ not json").unwrap();
        let _store = crate::feed::deadline_store::use_test_store(store.clone());
        let wrote = update_if("demo", |feed| {
            feed.providers
                .insert("one".to_string(), ProviderSlot::default());
            Some(())
        });
        assert_eq!(wrote.unwrap(), Some(()), "the refresh wrote its answer");
        let refused = load_feed("demo").unwrap_err().to_string();
        assert!(
            refused.starts_with(&format!(
                "Cannot read the deadlines kept at {}",
                store.display()
            )),
            "{refused}"
        );
        assert_eq!(fs::read_to_string(&store).unwrap(), "{ not json");
    }

    /// A matter whose source states a hard deadline, `hard` days after
    /// [`clock`]'s moment, annotated as a reading annotates it.
    fn due(hard: i64) -> Matter {
        let mut due = matter("github-prs:acme/widget#42");
        due.state = Some("open".to_string());
        due.raw = serde_json::json!({
            "hard_deadline": (clock(0).now + chrono::TimeDelta::days(hard)).to_rfc3339()
        });
        let mut matters = vec![due];
        crate::deadline::annotate(&mut matters, &crate::deadline::Own::new());
        matters.remove(0)
    }

    /// `days` after 2026-12-04 10:00 UTC, with near three days.
    fn clock(days: i64) -> Clock {
        Clock {
            now: "2026-12-04T10:00:00Z".parse::<DateTime<Utc>>().unwrap()
                + chrono::TimeDelta::days(days),
            near: chrono::TimeDelta::days(3),
        }
    }

    /// What is in force is written at every reading and never stored: a feed
    /// serializes without the reader's deadlines and without the annotation
    /// (§FS-022-deadlines.9, §AR-006-matters.1).
    #[test]
    fn a_reading_annotates_what_the_store_never_keeps() {
        let mut feed: ProjectFeed = serde_json::from_str(&feed_with(MODEL)).unwrap();
        feed.own.insert(
            "github-prs:acme/widget#42".to_string(),
            crate::deadline::Entry {
                project: "widget".to_string(),
                subject: "Pr\u{0}acme/widget#42".to_string(),
                hard: Some(crate::deadline::Word::At(clock(5).now)),
                set_at: clock(0).now,
                ..crate::deadline::Entry::default()
            },
        );
        let matters = feed.matters();
        assert_eq!(
            matters[0].deadlines().hard,
            Some(crate::deadline::Stated {
                at: clock(5).now,
                by: crate::deadline::By::Reader
            })
        );
        let written = serde_json::to_value(&feed).unwrap();
        assert!(written.get("own").is_none(), "{written}");
        assert!(
            written["providers"]["github-prs"]["matters"][0]["raw"]
                .get(crate::deadline::IN_FORCE)
                .is_none(),
            "{written}"
        );
        let read: ProjectFeed = serde_json::from_value(written).unwrap();
        assert!(read.own.is_empty());
        assert_eq!(read.matters()[0].deadlines(), Default::default());
    }

    /// A seen store written before deadlines reads as one that put no crossing
    /// away, and a mark with none writes as it did (§FS-022-deadlines.4.3).
    #[test]
    fn a_seen_store_from_before_deadlines_reads_and_writes_as_it_did() {
        let older: Seen = serde_json::from_value(serde_json::json!({
            "github-prs:acme/widget#42": { "read_at": "2026-08-01T10:00:00Z", "print": {} },
            "github-prs:acme/widget#43": "2026-08-01T10:00:00Z"
        }))
        .unwrap();
        assert_eq!(older["github-prs:acme/widget#42"].acked(), Acked::default());
        assert_eq!(older["github-prs:acme/widget#43"].acked(), Acked::default());
        let quiet = serde_json::to_value(Mark::of(&matter("github-prs:acme/widget#42"))).unwrap();
        assert!(quiet.get("due").is_none(), "{quiet}");
        let put_away = Mark::of_at(&due(-1), clock(0));
        let written = serde_json::to_value(&put_away).unwrap();
        assert_eq!(written["due"], serde_json::json!({ "hard": clock(-1).now }));
        let read: Mark = serde_json::from_value(written).unwrap();
        assert_eq!(read.acked(), put_away.acked());
    }

    /// A crossing brings a read matter back, says why, and is put away by the
    /// next mark until the next one fires; a deadline moved crosses again
    /// (§FS-022-deadlines.4.1, §FS-022-deadlines.4.3).
    #[test]
    fn a_crossing_brings_a_read_matter_back_until_it_is_put_away() {
        let matter = due(5);
        let key = matter.key.as_str().to_string();
        let item = matter.as_item();
        let mut seen = Seen::new();
        assert_eq!(pending(&seen, &item, clock(0)), None, "never read");
        assert!(is_unread_at(&seen, &item, clock(0)), "and unread already");

        seen.insert(key.clone(), Mark::of_at(&matter, clock(0)));
        assert!(!is_unread_at(&seen, &item, clock(0)));
        assert_eq!(back(&seen, &matter, clock(0)), None);

        // Two days on, the hard deadline is near.
        assert_eq!(pending(&seen, &item, clock(2)), Some(Crossing::Near));
        assert!(is_unread_at(&seen, &item, clock(2)));
        assert!(!is_unread(&seen, &item), "the matter itself did not move");
        assert_eq!(
            back(&seen, &matter, clock(2)).as_deref(),
            Some("⟳ the hard deadline is near")
        );
        seen.insert(key.clone(), Mark::of_at(&matter, clock(2)));
        assert!(!is_unread_at(&seen, &item, clock(2)), "put away");

        // Past it, the next crossing brings it back.
        assert_eq!(pending(&seen, &item, clock(6)), Some(Crossing::Hard));
        assert_eq!(
            back(&seen, &matter, clock(6)).as_deref(),
            Some("⟳ the hard deadline passed")
        );

        // The deadline moved a day later: near crosses again at its new time.
        let moved = due(6);
        assert_eq!(
            pending(&seen, &moved.as_item(), clock(3)),
            Some(Crossing::Near)
        );

        // A plain mark puts nothing away, and a finished matter has none.
        seen.insert(key.clone(), Mark::of(&matter));
        assert_eq!(pending(&seen, &item, clock(2)), Some(Crossing::Near));
        let mut finished = matter.clone();
        finished.state = Some("closed".to_string());
        assert_eq!(pending(&seen, &finished.as_item(), clock(6)), None);
        assert_eq!(back(&seen, &finished, clock(6)), None);
        assert_eq!(Mark::of_at(&finished, clock(6)).acked(), Acked::default());
    }

    /// A hard deadline's passing put away under one near stays put away when
    /// the site makes near longer: once it passed, its coming near is over and
    /// is never the reason it is back (§FS-022-deadlines.4.3).
    #[test]
    fn a_passing_put_away_is_not_brought_back_as_near_by_a_longer_near() {
        let matter = due(-3);
        let never_near = Clock {
            near: chrono::TimeDelta::zero(),
            ..clock(0)
        };
        let mut seen = Seen::new();
        seen.insert(
            matter.key.as_str().to_string(),
            Mark::of_at(&matter, never_near),
        );
        assert_eq!(pending(&seen, &matter.as_item(), never_near), None);
        assert_eq!(pending(&seen, &matter.as_item(), clock(0)), None);
        assert_eq!(back(&seen, &matter, clock(0)), None);
    }

    /// Where a read matter both moved and crossed, what moved is the reason
    /// its row gives (§FS-022-deadlines.4.1).
    #[test]
    fn a_matter_that_moved_and_crossed_says_what_moved() {
        let mut matter = due(5);
        matter.fingerprint = matter.print();
        let mut seen = Seen::new();
        seen.insert(
            matter.key.as_str().to_string(),
            Mark::of_at(&matter, clock(0)),
        );
        let mut moved = matter.clone();
        moved.state = Some("draft".to_string());
        moved.updated_at = clock(5).now;
        moved.fingerprint = moved.print();
        assert_eq!(
            pending(&seen, &moved.as_item(), clock(6)),
            Some(Crossing::Hard)
        );
        assert_eq!(
            back(&seen, &moved, clock(6)).as_deref(),
            Some("⟳ the state moved")
        );
    }
}
