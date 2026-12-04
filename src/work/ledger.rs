//! What ephor dispatched, and what the item looked like when it did
//! (§FS-005-dispatch.4, §FS-005-dispatch.5).
//!
//! The ledger answers one question — has this already been handed over? — and
//! holds the fingerprint that answers the next one: has the item moved since.
//! It never holds the state of the work. That belongs to the runtime, is read
//! from the plan, and a cached copy of it here would be ephor reporting on
//! itself instead of on the world.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{EphorError, Result};
use crate::feed::gate::Gate;
use crate::feed::model::Item;
use crate::paths;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Ledger {
    #[serde(default = "version")]
    pub version: u32,
    /// Keyed by feed item id — the same key unread tracking uses, so an item
    /// is the same item to both halves of ephor.
    #[serde(default)]
    pub entries: BTreeMap<String, Entry>,
    /// What starting a run on a work root last came to, keyed by the root
    /// (§FS-005-dispatch.24). Ephor's own record of ephor's own act — never
    /// work state, which stays the plan's (§FS-005-dispatch.4) — and read for
    /// one purpose: a root whose start failed is left alone for a while, so
    /// a runner that refuses cannot turn every sweep into a spawn. An
    /// addition, so a ledger written before this field existed reads
    /// unchanged (§FS-006-project-interface.11).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub starts: BTreeMap<String, Start>,
    /// What the last run ephor judged on a work root came to, keyed by the
    /// root (§FS-005-dispatch.24). A record of its own beside `starts` and
    /// never inside it: one successful launch would otherwise write and clear
    /// the same field, and one interval would be counting two unrelated
    /// things. An addition, so a ledger written before this field existed
    /// reads unchanged (§FS-006-project-interface.11).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub advances: BTreeMap<String, Judged>,
    /// The work roots a sweep found waiting on a person, keyed as `advances`
    /// is (§FS-005-dispatch.24.3.3). A mark and nothing more — no run, no
    /// ticket, no state — that the last run there was already read, so the
    /// first verdict after the gate moves counts no miss against it. An
    /// addition, like `advances` (§FS-006-project-interface.11).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub waited: BTreeSet<String>,
    /// What is known about each provider pool, keyed by the pool
    /// (§FS-005-dispatch.29). The same kind of thing `starts` is — ephor's
    /// record of what it was told and of its own act, never work state
    /// (§FS-005-dispatch.4) — and site data, kept where ephor's other state is
    /// and never written into a project (§REQ-001-boundary.4). An addition, so
    /// a ledger written before this field existed reads unchanged
    /// (§FS-006-project-interface.11).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pools: BTreeMap<String, PoolRecord>,
    /// Matters a person recorded as needing no rhei, keyed by feed id
    /// (§FS-005-dispatch.4, §FS-019-waiting.7.4). A person's decision about
    /// the Waiting screen and nothing else: it holds back no recipe and no
    /// action. An addition (§FS-006-project-interface.11).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dismissed: BTreeMap<String, Dismissal>,
    /// What processing from the Waiting screen asked of each matter, keyed by
    /// feed id (§FS-005-dispatch.4, §FS-019-waiting.7): which entry was
    /// confirmed, and whether the start it asked for still waits for a slot.
    /// Never the state of the work. An addition
    /// (§FS-006-project-interface.11).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub processed: BTreeMap<String, Processed>,
}

/// A person's record that a matter needs no rhei (§FS-019-waiting.7.4). The
/// fingerprint is what lifts it: a matter that moved since is new again, by
/// the comparison that reopens work (§FS-005-dispatch.5).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dismissal {
    pub project: String,
    pub title: String,
    pub reason: String,
    pub at: DateTime<Utc>,
    pub snapshot: Snapshot,
}

impl Dismissal {
    /// Whether the dismissal still stands for the matter as it is now: it
    /// stands until the matter moves (§FS-005-dispatch.5).
    pub fn stands(&self, item: &Item) -> bool {
        self.snapshot.changes(&Snapshot::of(item)).is_empty()
    }
}

/// What processing a matter from the Waiting screen did
/// (§FS-019-waiting.7.2): ephor's record of the reader's act, kept beside the
/// work and never instead of it (§FS-005-dispatch.4).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Processed {
    /// The entry confirmed: a recipe's id, or a workflow entry's.
    pub entry: String,
    /// `recipe` or `workflow`.
    pub kind: String,
    /// The matter's kind, as a feed row labels it: what a repeated
    /// confirmation is counted by (§FS-019-waiting.7.7).
    pub matter: String,
    pub project: String,
    pub title: String,
    pub at: DateTime<Utc>,
    /// The start asked for has not happened: the next sweep reads this
    /// matter's work as work that asked to run itself, and the sweep that
    /// starts it clears this (§FS-005-dispatch.24.5).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub queued: bool,
    /// The work root the matter's work was laid in, and the run the runtime
    /// last reported there when this was written: a root whose last run is
    /// another one has had its start, whoever started it, and the mark is
    /// spent (§FS-005-dispatch.24.5). Absent on marks written before this was
    /// recorded, which only the sweep's own start clears.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// Why it was not started when it was processed, in the admission's own
    /// words (§FS-019-waiting.7.6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub says: Option<String>,
}

/// What one pool has said about itself, from either channel
/// (§FS-005-dispatch.29).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PoolRecord {
    /// The instant an unexpired refusal lifts, read out of the refusal's own
    /// words. Absent where nothing was refused, or where the words carried no
    /// instant ephor could read — in which case nothing about the pool is
    /// claimed at all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused_until: Option<DateTime<Utc>>,
    /// What was refused, in the runner's or the launcher's own words — the
    /// same words `starts` keeps, so a reader is told why in the sentence the
    /// provider used rather than in one ephor invented.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub says: Option<String>,
    /// When the bound verb last answered about this pool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported_at: Option<DateTime<Utc>>,
    /// The windows it reported. Empty is unknown, and `unreadable` says why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<Window>,
    /// Why the last probe told ephor nothing — unbound, non-zero, or
    /// unparseable, each of which degrades to unknown out loud
    /// (§REQ-001-boundary.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unreadable: Option<String>,
    /// How many runs ephor started on this pool. Display only, and never read
    /// into the selection rule (§FS-005-dispatch.29).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub spawns: u64,
}

fn is_zero(count: &u64) -> bool {
    *count == 0
}

/// One window of a pool's allowance, exactly as the payload spells it
/// (§FS-005-dispatch.29). `remaining` absent or null is **unknown**, which is
/// the load-bearing distinction of the whole seam: absent is the ordinary case,
/// so a rule that read silence as exhaustion would veto every pool on the
/// machine and stop the loop it exists to keep moving.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Window {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// How much of the window is left, as a fraction. None is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remaining: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<DateTime<Utc>>,
}

fn version() -> u32 {
    1
}

/// One item's work: the plan it lives in, and every dispatch onto it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub project: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The rhei project directory the plan lives in.
    pub root: PathBuf,
    /// The checkout the work is about — where the runtime is run from, so a
    /// multi-repo workspace resolves to the directory holding its
    /// repositories rather than to whatever a git lookup finds
    /// (§FS-005-dispatch.3). Empty on entries written before this was
    /// recorded; the work root's parent stands in.
    #[serde(default)]
    pub checkout: PathBuf,
    /// The branch the work is about, as it was resolved when the ticket was
    /// written. Kept so that a run started without a reader present can check
    /// what dispatch checked — that the working tree is still standing on the
    /// branch the plan is about (§FS-005-dispatch.24, §FS-005-dispatch.3).
    /// Absent on entries written before this was recorded, and on work that
    /// matched no branch at all; a fact nobody recorded refuses nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// The plan this item's work lives in — its id inside the root, which is
    /// also its file stem. Named for the plan, not for the runtime that runs
    /// it; a ledger written before that is migrated on the way in by the
    /// module whose word the old name was
    /// (§AR-007-runtime, §REQ-001-boundary.5).
    pub plan_id: String,
    pub plan: PathBuf,
    pub dispatches: Vec<Dispatch>,
    /// The pool the hand chosen for the last dispatch onto this item buys its
    /// work against (§FS-005-dispatch.29), so that a start which fails on this
    /// item's root can be recorded against the pool that refused it rather
    /// than against the root alone. Absent where nobody was chosen, and on
    /// entries written before this was recorded — a fact nobody recorded
    /// claims nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pool: Option<String>,
    /// Every retirement of this matter's work, oldest first
    /// (§FS-005-dispatch.36.5). Additive: the dispatches keep their original
    /// placements, and an older ephor reads the entry and ignores this.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub retirements: Vec<Retirement>,
}

/// One retirement of a matter's work, as the ledger keeps it
/// (§FS-005-dispatch.36.5): when, the record written beside the archive, the
/// archive itself, and per plan where it came from and where it went.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Retirement {
    pub at: DateTime<Utc>,
    pub record: PathBuf,
    pub archive: PathBuf,
    #[serde(default)]
    pub plans: Vec<RetiredPlan>,
}

/// One placement a retirement took, or found already gone
/// (§FS-005-dispatch.36.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetiredPlan {
    pub from: PathBuf,
    /// Where it went in the archive. Absent where it was already gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub absent: bool,
}

/// How long a root waits after one failed start, and how long it may ever
/// wait: doubling from the first, capped so that a root left alone is always
/// tried again eventually (§FS-005-dispatch.24).
const BACK_OFF: chrono::TimeDelta = chrono::TimeDelta::minutes(5);
const BACK_OFF_CAP: chrono::TimeDelta = chrono::TimeDelta::hours(2);

/// How many runs in a row may advance nothing before the root stops being
/// rested and stops being admitted at all (§FS-005-dispatch.24). A rest that
/// only doubled would hide the stall it was written to expose: past a small
/// number of restarts the infrastructure is the thing that is wrong, and no
/// amount of retrying is going to be the fix (§FS-005-dispatch.11).
const ENOUGH_MISSES: u32 = 3;

/// The interval a root waits after `consecutive` of the same thing going
/// wrong: doubling from the first, capped so that a root left alone is always
/// tried again eventually (§FS-005-dispatch.24). One arithmetic, because a
/// failed start and a run that advanced nothing are rested for the same
/// reason and at the same rate.
fn back_off(consecutive: u32) -> chrono::TimeDelta {
    let doublings = consecutive.saturating_sub(1).min(16);
    BACK_OFF
        .checked_mul(1i32 << doublings)
        .unwrap_or(BACK_OFF_CAP)
        .min(BACK_OFF_CAP)
}

/// What the last run on one work root came to, as the run said it
/// (§FS-005-dispatch.24).
///
/// Ephor's record of its own reading and of nothing else: three facts, none of
/// them about tickets, states or work, which stay the plan's
/// (§FS-005-dispatch.4). It is dropped whole the moment a run there advances,
/// mirroring what a successful start already does to [`Start`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Judged {
    /// The run this verdict was taken on, as it named itself — so one run is
    /// never counted twice, however often the sweep runs over it.
    pub run: String,
    /// How many judged runs in a row advanced nothing. The interval grows
    /// with it, and past [`ENOUGH_MISSES`] there is no interval left.
    #[serde(default = "one")]
    pub misses: u32,
    /// When the last verdict was taken, which is what the rest is dated from.
    pub at: DateTime<Utc>,
}

impl Judged {
    /// When this root may be started again: the interval doubles with each
    /// consecutive miss and stops growing at [`BACK_OFF_CAP`].
    pub fn ready_at(&self) -> DateTime<Utc> {
        self.at + back_off(self.misses)
    }

    /// Whether the rest is over: past [`ENOUGH_MISSES`] the root is not
    /// rested at all but [`Judged::held`], which no interval ends. A run kept
    /// with no misses — the last one before a root waited on a person — rests
    /// nothing (§FS-005-dispatch.24.3.3).
    pub fn resting(&self, now: DateTime<Utc>) -> bool {
        self.misses > 0 && !self.held() && now < self.ready_at()
    }

    /// Whether the sweep has stopped starting runs here altogether, until one
    /// advances or somebody starts one by hand (§FS-005-dispatch.24).
    pub fn held(&self) -> bool {
        self.misses >= ENOUGH_MISSES
    }
}

/// What the last attempt to start a run on one work root came to.
///
/// Only failure is worth remembering. A start that worked leaves a run, and
/// the run leaves a lock — which is what every later sweep reads, and it is
/// the world rather than a memory (§FS-005-dispatch.15).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Start {
    /// When the failed attempt was made.
    pub at: DateTime<Utc>,
    /// How many times in a row starting here has failed. The interval grows
    /// with it, so a root that is broken rather than busy costs less each
    /// time it is passed over.
    #[serde(default = "one")]
    pub failures: u32,
    /// What went wrong, in the runner's or the launcher's own words — kept
    /// so a reader who never pressed anything can still be told why the
    /// thing they did not press did not happen.
    #[serde(default)]
    pub says: String,
}

fn one() -> u32 {
    1
}

impl Start {
    /// When this root may be tried again: the interval doubles with each
    /// consecutive failure and stops growing at [`BACK_OFF_CAP`].
    pub fn ready_at(&self) -> DateTime<Utc> {
        self.at + back_off(self.failures)
    }

    /// Whether a sweep should pass this root over for now.
    pub fn resting(&self, now: DateTime<Utc>) -> bool {
        now < self.ready_at()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dispatch {
    /// Each hand-off owns its provenance and output (§FS-005-dispatch.4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_binding: Option<crate::replies::Binding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_path: Option<PathBuf>,
    /// The ticket id inside the plan. Empty for a dispatch that laid down a
    /// plan of its own instead of a ticket inside one.
    pub ticket: String,
    pub recipe: String,
    pub at: DateTime<Utc>,
    /// The plan this dispatch made, where it made one of its own rather than
    /// appending to the item's — a workflow lays down its own
    /// (§FS-005-dispatch.19). An addition, so a ledger written before this
    /// field existed reads unchanged (§FS-006-project-interface.11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    /// The work root this dispatch committed. Older workflow records already
    /// carry this field; older recipe records fall back to their entry's
    /// item-level root (§FS-005-dispatch.4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<PathBuf>,
    /// The checkout the runtime uses for this dispatch. Every new dispatch
    /// records it, including branchless work. Its presence distinguishes
    /// complete provenance from legacy records (§FS-005-dispatch.4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkout: Option<PathBuf>,
    /// The branch resolved for this dispatch. Additive and absent on legacy
    /// records or work about no branch (§FS-005-dispatch.4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Every pool this dispatch's plan needs at the same time, where it needs
    /// more than one (§FS-005-dispatch.33). What the unattended sweep reads to
    /// decide about a plan root, since it never sees the entry that laid it.
    /// An addition, so a record written before ephor knew to write this reads
    /// unchanged and starts as it always did
    /// (§FS-006-project-interface.11).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pools: Vec<String>,
    /// The item as it was when this was asked for.
    pub snapshot: Snapshot,
    /// When this dispatch's placement was retired (§FS-005-dispatch.36.5).
    /// Its root, plan and branch stay as written, so the original placement
    /// is still the record of where the work was committed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_at: Option<DateTime<Utc>>,
}

impl Dispatch {
    /// A new dispatch may deliberately record no branch. Only legacy records
    /// without a checkout inherit the item's branch (§FS-005-dispatch.4).
    pub fn branch<'a>(&'a self, entry: &'a Entry) -> Option<&'a str> {
        match self.checkout.is_some() {
            true => self.branch.as_deref(),
            false => self.branch.as_deref().or(entry.branch.as_deref()),
        }
    }

    /// Whether this dispatch laid down a plan of its own
    /// (§FS-005-dispatch.19).
    pub fn is_workflow(&self) -> bool {
        self.plan.is_some()
    }
}

/// The fingerprint of an item: enough of it that a change worth reopening work
/// for shows up as a difference (§FS-005-dispatch.5).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub updated_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default)]
    pub passed: u64,
    #[serde(default)]
    pub failed: u64,
    #[serde(default)]
    pub running: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blocked: bool,
    /// First-class issue prerequisites still open at this reading. Kept apart
    /// from a pull request gate's merge refusal: closing the final issue is
    /// movement even when the dependent issue's own timestamp does not move
    /// (§FS-005-dispatch.5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blockers: Vec<String>,
    /// How much conversation there was.
    #[serde(default)]
    pub messages: usize,
    /// A monitor's matter's movement, and nothing else it reads: the worst
    /// level, the condition in words, when it was last still down after its
    /// work ended (§FS-005-dispatch.5, §FS-021-monitors.13.1). Absent on every other
    /// matter and in ledgers written before it, which read as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<crate::monitors::matters::Moves>,
}

impl Snapshot {
    pub fn of(item: &Item) -> Snapshot {
        let gate = Gate::of(item).unwrap_or_default();
        Snapshot {
            updated_at: item.updated_at,
            state: item.state.clone(),
            passed: gate.passed(),
            failed: gate.failed(),
            running: gate.running(),
            blocked: gate.blocked,
            blockers: item.open_blockers(),
            messages: message_count(item),
            health: crate::monitors::matters::stated(&item.source, &item.raw)
                .map(|stated| stated.moves),
        }
    }

    /// What changed between the item this was taken from and the item now, in
    /// the words the reopened ticket will use. Empty means the work still
    /// answers the item it was asked about.
    pub fn changes(&self, now: &Snapshot) -> Vec<String> {
        self.changed(now, true)
    }

    /// [`Snapshot::changes`], with or without what the message count and the
    /// clock say: a conversation whose review names its movement says it in
    /// those terms instead (§FS-005-dispatch.13.2).
    fn changed(&self, now: &Snapshot, counted: bool) -> Vec<String> {
        let mut changes = Vec::new();
        if counted && now.messages > self.messages {
            let new = now.messages - self.messages;
            changes.push(format!(
                "{new} new message{}",
                if new == 1 { "" } else { "s" }
            ));
        }
        if now.state != self.state {
            if let Some(state) = &now.state {
                changes.push(format!(
                    "the state is now {state}{}",
                    match &self.state {
                        Some(was) => format!(" (was {was})"),
                        None => String::new(),
                    }
                ));
            }
        }
        match (self.blockers.is_empty(), now.blockers.is_empty()) {
            (true, false) => changes.push(format!("now blocked by {}", now.blockers.join(", "))),
            (false, true) => changes.push(format!(
                "prerequisites closed — was blocked by {}",
                self.blockers.join(", ")
            )),
            (false, false) if self.blockers != now.blockers => changes.push(format!(
                "blocking prerequisites changed — now {}, was {}",
                now.blockers.join(", "),
                self.blockers.join(", ")
            )),
            _ => {}
        }
        // A gate is red for two independent reasons — jobs that failed, and a
        // forge that refuses — and they move independently. Reporting the two
        // as one number produces "still red — ✗0 where it was ✗2", which is
        // not a sentence about anything.
        let was_red = self.failed > 0 || self.blocked;
        let is_red = now.failed > 0 || now.blocked;
        match (was_red, is_red) {
            (false, true) if now.failed > 0 => {
                changes.push(format!("the gate turned red — ✗{}", now.failed))
            }
            (false, true) => changes.push("the forge now refuses the merge".to_string()),
            (true, false) => changes.push("the gate is green now".to_string()),
            (true, true) => {
                match (self.failed, now.failed) {
                    (0, now_failed) if now_failed > 0 => {
                        changes.push(format!("the gate is failing now — ✗{now_failed}"))
                    }
                    (was, 0) if was > 0 => changes.push(
                        "the jobs pass now, but the forge still refuses the merge".to_string(),
                    ),
                    (was, now_failed) if was != now_failed => changes.push(format!(
                        "the gate is still red — ✗{now_failed} where it was ✗{was}"
                    )),
                    _ => {}
                }
                if self.blocked && !now.blocked {
                    changes.push("the forge no longer refuses the merge".to_string());
                }
            }
            _ => {}
        }
        // A monitor's matter says why it moved in its own sentences
        // (§FS-021-monitors.13.2).
        if let (Some(was), Some(health)) = (&self.health, &now.health) {
            changes.extend(health.since(was));
        }
        if now.running != self.running && self.running > 0 && now.running == 0 {
            changes.push("the gate finished running".to_string());
        }
        if counted && changes.is_empty() && now.updated_at > self.updated_at {
            changes.push("there is new activity".to_string());
        }
        changes
    }
}

/// How many messages an item's conversation holds, across every thread.
fn message_count(item: &Item) -> usize {
    item.raw
        .get("threads")
        .and_then(Value::as_array)
        .map(|threads| {
            threads
                .iter()
                .filter_map(|thread| thread.get("messages").and_then(Value::as_array))
                .map(Vec::len)
                .sum()
        })
        .unwrap_or(0)
}

impl Entry {
    /// Freeze the legacy placement before another hand-off replaces the
    /// item-level fields. This mutation belongs to the hand-off's journalled
    /// ledger snapshot, so a failed save also undoes it (§FS-005-dispatch.4).
    pub fn retain_dispatch_placements(&mut self) {
        let checkout = self.checkout();
        for dispatch in &mut self.dispatches {
            if dispatch.checkout.is_none() {
                dispatch.branch = dispatch.branch.clone().or_else(|| self.branch.clone());
                dispatch.checkout = Some(checkout.clone());
            }
            dispatch.root.get_or_insert_with(|| self.root.clone());
        }
    }

    /// Where the runtime runs. The recorded checkout, or — for an entry from
    /// before it was recorded — the directory the work root sits in, which is
    /// what the default `{workspace}/panta` root makes it.
    pub fn checkout(&self) -> PathBuf {
        if self.checkout.as_os_str().is_empty() {
            return self
                .root
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| self.root.clone());
        }
        self.checkout.clone()
    }

    pub fn last(&self) -> Option<&Dispatch> {
        self.dispatches.last()
    }

    /// What changed since the last dispatch onto this item. Whether anything
    /// did is the snapshot's to say. Where the last request was bound to a
    /// conversation, what moved in it is named in the terms of its review —
    /// who edited or wrote which message — and quotes nobody's words, which
    /// stay inside the dossier's fences (§FS-005-dispatch.5,
    /// §FS-005-dispatch.13.2).
    pub fn changes_since(&self, item: &Item) -> Vec<String> {
        let Some(dispatch) = self.last() else {
            return Vec::new();
        };
        let now = Snapshot::of(item);
        let changes = dispatch.snapshot.changes(&now);
        let Some(binding) = dispatch
            .reply_binding
            .as_ref()
            .filter(|_| !changes.is_empty())
        else {
            return changes;
        };
        let record = crate::replies::Store::inspect(&item.id)
            .ok()
            .flatten()
            .unwrap_or_else(|| crate::replies::Record::new(item));
        let review = binding.review(item, &record);
        if review.is_empty() {
            return changes;
        }
        review
            .iter()
            .map(crate::replies::Since::named)
            .chain(dispatch.snapshot.changed(&now, false))
            .collect()
    }
}

pub fn ledger_path() -> PathBuf {
    #[cfg(test)]
    if let Some(path) = TEST_LEDGER_PATH.with(|slot| slot.borrow().clone()) {
        return path;
    }
    paths::state_dir().join("work.json")
}

#[cfg(test)]
thread_local! {
    static TEST_LEDGER_PATH: std::cell::RefCell<Option<PathBuf>> = const {
        std::cell::RefCell::new(None)
    };
}

/// Point this thread's unit-test ledger at an isolated file. Production and
/// integration builds do not contain this hook; it lets a unit test force the
/// real atomic store failure without racing process-global state.
#[cfg(test)]
pub(crate) fn use_test_path(path: PathBuf) -> TestLedgerPath {
    TEST_LEDGER_PATH.with(|slot| {
        assert!(
            slot.borrow().is_none(),
            "a test ledger path is already active"
        );
        *slot.borrow_mut() = Some(path);
    });
    TestLedgerPath
}

#[cfg(test)]
pub(crate) struct TestLedgerPath;

#[cfg(test)]
impl Drop for TestLedgerPath {
    fn drop(&mut self) {
        TEST_LEDGER_PATH.with(|slot| *slot.borrow_mut() = None);
    }
}

pub fn load() -> Result<Ledger> {
    let path = ledger_path();
    if !path.exists() {
        return Ok(Ledger {
            version: version(),
            entries: BTreeMap::new(),
            starts: BTreeMap::new(),
            advances: BTreeMap::new(),
            waited: Default::default(),
            pools: BTreeMap::new(),
            dismissed: BTreeMap::new(),
            processed: BTreeMap::new(),
        });
    }
    let text = fs::read_to_string(&path)
        .map_err(|err| EphorError::Command(format!("Cannot read {}: {err}", path.display())))?;
    let corrupt = |err: serde_json::Error| {
        EphorError::Command(format!("Corrupt work ledger {}: {err}", path.display()))
    };
    let mut document: serde_json::Value = serde_json::from_str(&text).map_err(corrupt)?;
    // A ledger a newer ephor wrote is refused rather than read forward. Reading
    // forward was safe while an unknown field was simply absent; it stopped
    // being safe when a recorded plan name became something ephor rewrites in
    // place (§FS-005-dispatch.3.1), because this binary would recompute a stem
    // the newer one has already moved past and open a second plan about a matter
    // that has one (§FS-005-dispatch.3). The remedy is to upgrade and nothing in
    // the file says so, so both versions are named.
    let found = document
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or_else(|| u64::from(version()));
    if found > u64::from(version()) {
        return Err(EphorError::Command(format!(
            "The work ledger {} is at version {found}, and this ephor reads version {}. \
             A newer ephor wrote it, and reading it here would name plans the way this \
             version does and open a second plan about work that already has one. \
             Upgrade ephor, or move that file aside.",
            path.display(),
            version()
        )));
    }
    crate::work::runtime::migrate_ledger(&mut document);
    serde_json::from_value(document).map_err(corrupt)
}

pub fn store(ledger: &Ledger) -> Result<()> {
    let path = ledger_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| {
            EphorError::Command(format!("Cannot create {}: {err}", parent.display()))
        })?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(ledger).unwrap())
        .map_err(|err| EphorError::Command(format!("Cannot write {}: {err}", tmp.display())))?;
    fs::rename(&tmp, &path)
        .map_err(|err| EphorError::Command(format!("Cannot rename {}: {err}", tmp.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feed::gate::RepoGate;
    use crate::feed::model::ItemKind;
    use serde_json::json;

    fn item(raw: Value, state: &str, minutes_ago: i64) -> Item {
        Item {
            id: "github-prs:acme/widget#42".to_string(),
            project: "widget".to_string(),
            source: "github-prs".to_string(),
            kind: ItemKind::Pr,
            role: None,
            title: "Retry window".to_string(),
            url: None,
            state: Some(state.to_string()),
            needs_response: false,
            updated_at: Utc::now() - chrono::Duration::minutes(minutes_ago),
            raw,
        }
    }

    /// The retirement fields are additive (§FS-005-dispatch.36.5): they
    /// round-trip, are not written where nothing was retired, and a reader
    /// that meets a field it does not know ignores it, as an older ephor
    /// ignores these.
    #[test]
    fn retirement_fields_round_trip_and_unknown_fields_are_ignored() {
        let at = Utc::now();
        let plain = json!({
            "project": "widget", "title": "t", "root": "/w/panta", "plan_id": "p",
            "plan": "/w/panta/p.rhei.md",
            "dispatches": [{ "ticket": "answer-1", "recipe": "answer", "at": at,
                             "snapshot": { "updated_at": at } }]
        });
        let entry: Entry = serde_json::from_value(plain.clone()).unwrap();
        assert!(entry.retirements.is_empty());
        assert!(entry.dispatches[0].retired_at.is_none());
        let written = serde_json::to_value(&entry).unwrap();
        assert!(written.get("retirements").is_none());
        assert!(written["dispatches"][0].get("retired_at").is_none());

        let mut retired = entry.clone();
        retired.dispatches[0].retired_at = Some(at);
        retired.retirements.push(Retirement {
            at,
            record: PathBuf::from("/d/archive/widget/x/s/retirement.json"),
            archive: PathBuf::from("/d/archive/widget/x/s"),
            plans: vec![
                RetiredPlan {
                    from: PathBuf::from("/w/panta/p.rhei.md"),
                    to: Some(PathBuf::from("/d/archive/widget/x/s/1-panta/p.rhei.md")),
                    absent: false,
                },
                RetiredPlan {
                    from: PathBuf::from("/gone/panta/laid"),
                    to: None,
                    absent: true,
                },
            ],
        });
        let text = serde_json::to_string(&retired).unwrap();
        let back: Entry = serde_json::from_str(&text).unwrap();
        assert_eq!(back.retirements, retired.retirements);
        assert_eq!(back.dispatches[0].retired_at, Some(at));
        let value: Value = serde_json::from_str(&text).unwrap();
        assert!(value["retirements"][0]["plans"][0].get("absent").is_none());
        assert_eq!(value["retirements"][0]["plans"][1]["absent"], true);

        // Something a later ephor adds is read past, on the entry, on a
        // dispatch and on a retirement.
        let mut later = value.clone();
        later["future"] = json!({ "any": 1 });
        later["dispatches"][0]["future"] = json!(true);
        later["retirements"][0]["future"] = json!("x");
        let read: Entry = serde_json::from_value(later).unwrap();
        assert_eq!(read.retirements, retired.retirements);
    }

    /// The two records processing keeps are additive (§FS-005-dispatch.4): a
    /// ledger without them reads as one with none, one with them writes them
    /// back, and a dismissal stands only until the matter moves
    /// (§FS-019-waiting.7.4).
    #[test]
    fn dismissals_and_processing_marks_round_trip_and_a_dismissal_lifts_on_a_move() {
        let older: Ledger = serde_json::from_value(json!({ "version": 1 })).unwrap();
        assert!(older.dismissed.is_empty() && older.processed.is_empty());
        let written = serde_json::to_value(&older).unwrap();
        assert!(written.get("dismissed").is_none(), "{written}");
        assert!(written.get("processed").is_none(), "{written}");

        let matter = item(gate(1, false), "open", 10);
        let mut ledger = older;
        ledger.dismissed.insert(
            matter.id.clone(),
            Dismissal {
                project: "widget".to_string(),
                title: matter.title.clone(),
                reason: "a duplicate of #41".to_string(),
                at: Utc::now(),
                snapshot: Snapshot::of(&matter),
            },
        );
        ledger.processed.insert(
            "github-prs:acme/widget#43".to_string(),
            Processed {
                entry: "fix-gate".to_string(),
                kind: "agent".to_string(),
                matter: "pr".to_string(),
                project: "widget".to_string(),
                title: "Another".to_string(),
                at: Utc::now(),
                queued: true,
                says: Some("global work.max_active 0 is full".to_string()),
                root: Some(PathBuf::from("/w/widget/panta")),
                run: Some("a1b2c3".to_string()),
            },
        );
        let text = serde_json::to_string(&ledger).unwrap();
        let back: Ledger = serde_json::from_str(&text).unwrap();
        assert_eq!(back.dismissed.len(), 1);
        let mark = &back.processed["github-prs:acme/widget#43"];
        assert!(mark.queued);
        assert_eq!(
            mark.says.as_deref(),
            Some("global work.max_active 0 is full")
        );
        assert_eq!(mark.run.as_deref(), Some("a1b2c3"));

        let dismissal = &back.dismissed[&matter.id];
        assert!(dismissal.stands(&matter));
        // The gate went green: the matter moved, and the dismissal is lifted
        // with nothing written.
        let moved = item(gate(0, false), "open", 10);
        assert!(!dismissal.stands(&moved));
    }

    fn gate(failed: u64, blocked: bool) -> Value {
        json!({ "gate": Gate {
            repos: vec![RepoGate { repo: "widget".to_string(), passed: 10, failed, running: 0 }],
            blocked,
            blockers: Vec::new(),
        }.to_value() })
    }

    fn messages(count: usize) -> Value {
        let messages: Vec<Value> = (0..count)
            .map(|i| json!({ "text": format!("{i}") }))
            .collect();
        json!({ "threads": [{ "messages": messages }] })
    }

    #[test]
    fn an_unchanged_item_has_nothing_to_reopen() {
        let before = item(gate(0, false), "open", 10);
        assert!(Snapshot::of(&before)
            .changes(&Snapshot::of(&before))
            .is_empty());
    }

    #[test]
    fn the_changes_worth_reopening_for_are_named_in_the_words_the_ticket_will_use() {
        let before = Snapshot::of(&item(gate(0, false), "open", 10));

        let red = Snapshot::of(&item(gate(2, false), "open", 0));
        assert_eq!(before.changes(&red), ["the gate turned red — ✗2"]);

        let worse = red.changes(&Snapshot::of(&item(gate(5, false), "open", 0)));
        assert_eq!(worse, ["the gate is still red — ✗5 where it was ✗2"]);

        let blocked = Snapshot::of(&item(gate(0, true), "open", 0));
        assert_eq!(
            before.changes(&blocked),
            ["the forge now refuses the merge"]
        );

        // Jobs and verdict move independently: a gate whose failures were
        // fixed while the forge still refuses is neither "green now" nor
        // "still red — ✗0".
        let failing_and_blocked = Snapshot::of(&item(gate(2, true), "open", 10));
        let fixed_but_blocked = Snapshot::of(&item(gate(0, true), "open", 0));
        assert_eq!(
            failing_and_blocked.changes(&fixed_but_blocked),
            ["the jobs pass now, but the forge still refuses the merge"]
        );
        let failing_unblocked = Snapshot::of(&item(gate(2, false), "open", 0));
        assert_eq!(
            failing_and_blocked.changes(&failing_unblocked),
            ["the forge no longer refuses the merge"]
        );

        let closed = Snapshot::of(&item(gate(0, false), "merged", 0));
        assert_eq!(
            before.changes(&closed),
            ["the state is now merged (was open)"]
        );

        // Conversation, counted across threads.
        let talked_before = Snapshot::of(&item(messages(2), "open", 10));
        let talked_now = Snapshot::of(&item(messages(5), "open", 0));
        assert_eq!(talked_before.changes(&talked_now), ["3 new messages"]);

        // Activity nothing else explains is still activity.
        let later = Snapshot::of(&item(gate(0, false), "open", 0));
        assert_eq!(before.changes(&later), ["there is new activity"]);
    }

    /// A blocker's state can move without touching the dependent issue's own
    /// timestamp. The relationship is therefore part of the fingerprint
    /// (§FS-005-dispatch.5), and its closure is enough to wake sync.
    #[test]
    fn closing_the_last_prerequisite_is_item_movement() {
        let observed_at = Utc::now();
        let mut blocked = item(Value::Null, "open", 0);
        blocked.updated_at = observed_at;
        blocked.raw = json!({
            "blocked_by": [{ "key": "acme/widget#9", "status": "open" }]
        });
        let before = Snapshot::of(&blocked);

        blocked.raw["blocked_by"][0]["status"] = json!("closed");
        let after = Snapshot::of(&blocked);
        assert_eq!(
            before.changes(&after),
            ["prerequisites closed — was blocked by acme/widget#9"]
        );
    }

    /// A deadline is not part of the fingerprint: a matter whose deadline was
    /// stated, moved or crossed since its work was laid has the same snapshot,
    /// so sync reopens nothing and a dismissal still stands
    /// (§FS-022-deadlines.4.4).
    #[test]
    fn a_deadline_and_its_crossing_are_not_movement() {
        let quiet = item(gate(1, false), "open", 10);
        let mut due = quiet.clone();
        due.raw[crate::deadline::HARD] = json!("2026-12-01");
        due.raw[crate::deadline::IN_FORCE] = json!({
            "hard": { "at": "2026-12-01T23:59:59Z", "by": "source" },
            "soft": { "at": "2026-11-28T09:00:00Z", "by": "reader" }
        });
        assert_eq!(Snapshot::of(&quiet), Snapshot::of(&due));
        assert!(serde_json::to_value(Snapshot::of(&due))
            .unwrap()
            .as_object()
            .unwrap()
            .keys()
            .all(|key| !key.contains("deadline")));

        let entry: Entry = serde_json::from_value(json!({
            "project": "widget", "title": "t", "root": "/w/panta", "plan_id": "p",
            "plan": "/w/panta/p.rhei.md",
            "dispatches": [{ "ticket": "fix-1", "recipe": "fix", "at": Utc::now(),
                             "snapshot": Snapshot::of(&quiet) }]
        }))
        .unwrap();
        assert!(entry.changes_since(&due).is_empty());
        let dismissal = Dismissal {
            project: "widget".to_string(),
            title: quiet.title.clone(),
            reason: "not ours".to_string(),
            at: Utc::now(),
            snapshot: Snapshot::of(&quiet),
        };
        assert!(dismissal.stands(&due));
    }
}

#[cfg(test)]
mod compat_tests {
    use super::*;

    /// Placement provenance is retained on each dispatch and is additive in
    /// the ledger machine form (§FS-005-dispatch.4).
    #[test]
    fn issue_43_dispatch_round_trips_its_root_checkout_and_branch() {
        let dispatch: Dispatch = serde_json::from_value(serde_json::json!({
            "ticket": "fix-1",
            "recipe": "fix",
            "at": "2026-09-16T12:00:00Z",
            "root": "/work/checkout/panta",
            "checkout": "/work/checkout",
            "branch": "fix/issue-43",
            "snapshot": {
                "updated_at": "2026-09-16T11:00:00Z"
            }
        }))
        .expect("the additive placement fields read");

        let written = serde_json::to_value(dispatch).expect("the dispatch writes back");
        assert_eq!(written["root"], "/work/checkout/panta");
        assert_eq!(written["checkout"], "/work/checkout");
        assert_eq!(written["branch"], "fix/issue-43");
    }

    /// A ledger a newer ephor wrote is refused, and refused by name.
    ///
    /// Reading forward has always been safe here: an unknown field is absent
    /// and the record is otherwise itself. Carrying a plan named before the
    /// digest over is the first change that makes it unsafe, because it rewrites
    /// a recorded name in place (§FS-005-dispatch.3.1) — so an older binary does
    /// not merely miss a field, it recomputes a stem the newer one has already
    /// moved past and opens a second plan about a matter that has one, which is
    /// the very thing §FS-005-dispatch.3 forbids. The remedy is to upgrade, and
    /// nothing in the file says so, so the refusal names the file and both
    /// versions.
    ///
    /// It is a ceiling and not a wall: the version this binary writes still
    /// reads, which is the first half of the test.
    #[test]
    fn a_ledger_from_a_newer_ephor_is_refused_by_name() {
        let tmp = tempfile::tempdir().unwrap();
        let entries = serde_json::json!({
            "github-prs:acme/widget#42": {
                "project": "widget",
                "title": "Retry window",
                "root": "/w/panta",
                "checkout": "/w",
                "plan_id": "github-prs-acme-widget-42-922ddbdc",
                "plan": "/w/panta/github-prs-acme-widget-42-922ddbdc.rhei.md",
                "dispatches": []
            }
        });

        // What this binary writes, it reads.
        {
            let path = tmp.path().join("current.json");
            fs::write(
                &path,
                serde_json::to_string_pretty(&serde_json::json!({
                    "version": version(),
                    "entries": entries,
                }))
                .unwrap(),
            )
            .unwrap();
            let _ledger_path = use_test_path(path);
            let ledger = load().expect("the version this binary writes still reads");
            assert_eq!(ledger.version, version());
            assert_eq!(ledger.entries.len(), 1);
        }

        // One written by a newer ephor, it refuses.
        let newer = version() + 1;
        let path = tmp.path().join("newer.json");
        fs::write(
            &path,
            serde_json::to_string_pretty(&serde_json::json!({
                "version": newer,
                "entries": entries,
            }))
            .unwrap(),
        )
        .unwrap();
        let _ledger_path = use_test_path(path.clone());
        let err = load().expect_err("a ledger from a newer ephor is refused");

        // The path's own characters are no evidence about the message, so they
        // are taken out before the rest of it is read.
        let says = err.to_string();
        let shown = path.display().to_string();
        assert!(
            says.contains(&shown),
            "the refusal must name the file: {says}"
        );
        let rest = says.replace(&shown, "<the ledger>");
        assert!(
            rest.to_lowercase().contains("version"),
            "the refusal must say what it is about: {says}"
        );
        assert!(
            rest.contains(&newer.to_string()),
            "the refusal must name the version it found: {says}"
        );
        assert!(
            rest.contains(&version().to_string()),
            "the refusal must name the version it understands: {says}"
        );
    }

    /// A ledger written before the runtime was carved out still reads: the
    /// field was named for the runtime and is named for the plan now, and the
    /// migration is what keeps an upgrade from losing the record of what was
    /// dispatched (§AR-007-runtime).
    #[test]
    fn a_ledger_from_before_the_carve_still_reads() {
        let mut older = serde_json::json!({
            "entries": {
                "github-prs:acme/widget#42": {
                    "project": "widget",
                    "title": "Retry window",
                    "root": "/w/panta",
                    "checkout": "/w",
                    "rhei": "github-prs-acme-widget-42",
                    "plan": "/w/panta/github-prs-acme-widget-42.rhei.md",
                    "dispatches": []
                }
            }
        });
        crate::work::runtime::migrate_ledger(&mut older);
        let ledger: Ledger = serde_json::from_value(older).expect("the migration reads it");
        let entry = &ledger.entries["github-prs:acme/widget#42"];
        assert_eq!(entry.plan_id, "github-prs-acme-widget-42");
        assert_eq!(entry.project, "widget");
    }

    /// A ledger written before the pool seam existed — no `pools` map, no
    /// entry `pool` field — still reads: the entry and its start come back
    /// exactly as written, and `pools` is added beside them as empty rather
    /// than refusing the file (§FS-005-dispatch.29,
    /// §FS-006-project-interface.11).
    #[test]
    fn a_ledger_from_before_pools_reads_with_its_entry_and_start_unchanged_and_pools_added() {
        let older = serde_json::json!({
            "entries": {
                "github-prs:acme/widget#42": {
                    "project": "widget",
                    "title": "Retry window",
                    "root": "/w/panta",
                    "checkout": "/w",
                    "plan_id": "github-prs-acme-widget-42",
                    "plan": "/w/panta/github-prs-acme-widget-42.rhei.md",
                    "dispatches": []
                }
            },
            "starts": {
                "/w": {
                    "at": "2026-09-01T00:00:00Z",
                    "failures": 2,
                    "says": "rate limit reached"
                }
            }
        });
        let before = older.clone();
        let ledger: Ledger = serde_json::from_value(older).expect("an old ledger still reads");

        let entry = &ledger.entries["github-prs:acme/widget#42"];
        assert_eq!(entry.project, "widget");
        assert_eq!(entry.plan_id, "github-prs-acme-widget-42");
        assert_eq!(entry.pool, None);

        let start = &ledger.starts["/w"];
        assert_eq!(start.failures, 2);
        assert_eq!(start.says, "rate limit reached");

        assert!(ledger.pools.is_empty());

        // The parts that existed before are untouched by reading them into a
        // struct that now knows about pools: serializing back reproduces the
        // same document, with no `pools` key added since there is nothing to
        // report (`skip_serializing_if`).
        let after = serde_json::to_value(&ledger).expect("it serializes back");
        assert_eq!(after["entries"], before["entries"]);
        assert_eq!(after["starts"], before["starts"]);
        assert!(after.get("pools").is_none());
    }

    /// A ledger written before the no-advance rest existed — no `advances`
    /// map — still reads, and serializing it back adds no key, because there
    /// is nothing to report (§FS-005-dispatch.24,
    /// §FS-006-project-interface.11).
    #[test]
    fn a_ledger_from_before_the_no_advance_rest_reads_unchanged() {
        let older = serde_json::json!({
            "entries": {},
            "starts": {
                "/w": { "at": "2026-09-01T00:00:00Z", "failures": 2, "says": "the runner refused" }
            }
        });
        let before = older.clone();
        let ledger: Ledger = serde_json::from_value(older).expect("an old ledger still reads");
        assert!(ledger.advances.is_empty());
        assert_eq!(ledger.starts["/w"].failures, 2);

        let after = serde_json::to_value(&ledger).expect("it serializes back");
        assert_eq!(after["starts"], before["starts"]);
        assert!(after.get("advances").is_none());
    }

    /// The rest's own arithmetic, and where it ends. Five minutes doubling to
    /// the two-hour cap, exactly as a failed start rests — and past three
    /// consecutive misses the root is held rather than rested, which no
    /// interval lifts (§FS-005-dispatch.24).
    #[test]
    fn the_no_advance_rest_doubles_is_capped_and_then_gives_up() {
        let at = Utc::now();
        let judged = |misses| Judged {
            run: "3f9a2c".to_string(),
            misses,
            at,
        };

        assert_eq!(judged(1).ready_at() - at, chrono::Duration::minutes(5));
        assert_eq!(judged(2).ready_at() - at, chrono::Duration::minutes(10));
        // The same arithmetic the failed-start rest uses, so the two cannot
        // drift apart.
        assert_eq!(
            judged(9).ready_at() - at,
            Start {
                at,
                failures: 9,
                says: String::new()
            }
            .ready_at()
                - at
        );
        assert_eq!(judged(99).ready_at() - at, chrono::Duration::hours(2));

        // One miss rests and is tried again once the interval is out.
        assert!(judged(1).resting(at));
        assert!(!judged(1).resting(at + chrono::Duration::minutes(6)));
        assert!(!judged(1).held());

        // The third is not a longer rest: it is the end of resting. However
        // long anyone waits, the sweep starts nothing there.
        assert!(judged(3).held());
        assert!(!judged(3).resting(at + chrono::Duration::days(7)));
        assert!(judged(4).held());
    }

    /// A malformed ledger degrades to a `Result::Err` rather than a panic —
    /// which is what lets a caller (`probe_headroom` in
    /// `src/feed/commands.rs`) turn it into a warning on stderr and carry on
    /// with the refresh instead of failing it (§FS-005-dispatch.29).
    #[test]
    fn a_malformed_ledger_is_an_error_not_a_panic() {
        let malformed = serde_json::json!({
            // `entries` is a map keyed by item id; a bare string here cannot
            // deserialize as one.
            "entries": "not a map",
        });
        assert!(serde_json::from_value::<Ledger>(malformed).is_err());
    }
}
