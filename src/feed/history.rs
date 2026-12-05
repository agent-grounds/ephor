//! A source's answer kept per **history** (§FS-001-forge-interface.6.1): one
//! history per fetch capability a forge reached out of process declared, or a
//! single one — its whole answer — where a source has nothing finer to ask.
//!
//! The reports are stored once, in the slot's `matters`, in the one order the
//! merge reads them (§AR-008-pipeline.2): by configuration block, then by
//! capability in [`FETCHES`] order. Each history records how many of them are
//! its own from each block, which is what lets a run that asked one capability
//! replace that capability's reports and leave every other one where it was.
//! What a refresh commits is decided here, and nowhere else.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::feed::cache::ProviderSlot;
use crate::forge::FETCHES;
use crate::matter::Matter;

/// The capability a branch history answers (§FS-001-forge-interface.6.1.1).
const PULLS: &str = "pull-requests";

/// One source's answer to one capability (§AR-006-matters.4).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct History {
    /// The fetch subcommand this history answers, or None where it is the
    /// source's whole answer.
    #[serde(default)]
    pub capability: Option<String>,
    /// Retained report ownership, no longer a current declaration requirement
    /// (§FS-001-forge-interface.6.1). Its reports and metadata still survive.
    #[serde(default, skip_serializing_if = "is_false")]
    pub retained_only: bool,
    /// When a refresh last asked it, whether or not the answer was complete.
    /// None is *never asked*: what it would have reported is unknown, not
    /// absent (§FS-001-forge-interface.6.1).
    #[serde(default)]
    pub asked_at: Option<DateTime<Utc>>,
    /// When it last answered completely; its reports are from then.
    #[serde(default)]
    pub answered_at: Option<DateTime<Utc>>,
    /// When the run that gave its last complete answer began asking: what
    /// "newer" compares between a branch history and the declared
    /// `pull-requests` history (§FS-001-forge-interface.6.1.1). None on a
    /// history written before it was kept, which is read as the time that
    /// answer was asked and stamped, `answered_at`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub began_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// It failed at its last asking and what it holds is last-good.
    #[serde(default)]
    pub stale: bool,
    /// Its failure was "could not reach the destination".
    #[serde(default, skip_serializing_if = "is_false")]
    pub unreachable: bool,
    /// Incremental fetch cursor, for a source that reads a stream from where
    /// it last stopped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    /// How many of the slot's reports are this history's, from each
    /// configuration block of the source in configuration order.
    #[serde(default)]
    pub blocks: Vec<usize>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl History {
    fn of(capability: Option<&str>) -> History {
        History {
            capability: capability.map(String::from),
            ..History::default()
        }
    }

    /// Whether a refresh ever asked it (§FS-011-command-line.12).
    pub fn asked(&self) -> bool {
        self.asked_at.is_some()
    }

    /// Whether its last asking answered completely.
    pub fn answered(&self) -> bool {
        self.asked() && self.error.is_none() && self.answered_at.is_some()
    }

    pub fn required(&self) -> bool {
        !self.retained_only
    }

    /// The fixed place of a history among its slot's: the whole answer, then
    /// the capabilities in [`FETCHES`] order (§AR-008-pipeline.2).
    fn rank(&self) -> usize {
        match self.capability.as_deref() {
            None => 0,
            Some(capability) => {
                1 + FETCHES
                    .iter()
                    .position(|fetch| *fetch == capability)
                    .unwrap_or(FETCHES.len())
            }
        }
    }
}

/// Why a source's answer was not complete, as the run reported it.
#[derive(Debug, Clone, Copy)]
pub struct Failure<'a> {
    pub message: &'a str,
    pub unreachable: bool,
}

/// Each history's reports, per configuration block.
pub type Parts = Vec<Vec<Matter>>;

/// The slot's reports as each history's, per block, borrowed in place: the one
/// reading of the order a slot keeps them in (§AR-008-pipeline.2). None where
/// the counts do not add up to the reports — a slot written by hand rather
/// than by a refresh.
fn columns(slot: &ProviderSlot) -> Option<Vec<Vec<&[Matter]>>> {
    let held: usize = slot
        .histories
        .iter()
        .map(|history| history.blocks.iter().sum::<usize>())
        .sum();
    if held != slot.matters.len() {
        return None;
    }
    let mut columns: Vec<Vec<&[Matter]>> = slot
        .histories
        .iter()
        .map(|history| Vec::with_capacity(history.blocks.len()))
        .collect();
    let blocks = slot
        .histories
        .iter()
        .map(|history| history.blocks.len())
        .max()
        .unwrap_or(0);
    let mut offset = 0;
    for block in 0..blocks {
        for (index, history) in slot.histories.iter().enumerate() {
            if let Some(count) = history.blocks.get(block) {
                columns[index].push(&slot.matters[offset..offset + count]);
                offset += count;
            }
        }
    }
    Some(columns)
}

/// The slot's reports split back into each history's, per block. A slot whose
/// counts do not add up to its reports is read as its first history holding
/// every report.
fn split(slot: &ProviderSlot) -> Vec<Parts> {
    match columns(slot) {
        Some(columns) => columns
            .into_iter()
            .map(|column| column.into_iter().map(<[Matter]>::to_vec).collect())
            .collect(),
        None => {
            let mut parts: Vec<Parts> = slot
                .histories
                .iter()
                .map(|history| vec![Vec::new(); history.blocks.len()])
                .collect();
            if let Some(first) = parts.first_mut() {
                *first = vec![slot.matters.clone()];
            }
            parts
        }
    }
}

/// Whether a stale history contributes a report of this subject, including
/// retained whole reports (§FS-001-forge-interface.6.1). Use report ownership,
/// never the item's kind or the source-wide failure flag. Where a branch
/// history decides a report, its mark follows the report shown
/// (§FS-001-forge-interface.6.1.1).
pub fn is_stale(slot: &ProviderSlot, subject: &str) -> bool {
    if let Some(layout) = lay(slot) {
        return layout
            .shown
            .iter()
            .any(|(matter, stale)| *stale && matter.subject() == subject);
    }
    let Some(columns) = columns(slot) else {
        return (slot.stale || slot.histories.iter().any(|history| history.stale))
            && slot
                .matters
                .iter()
                .any(|matter| matter.subject() == subject);
    };
    slot.histories
        .iter()
        .zip(&columns)
        .any(|(history, column)| {
            history.stale
                && column
                    .iter()
                    .flat_map(|part| part.iter())
                    .any(|matter| matter.subject() == subject)
        })
}

/// Reconcile requirements without confusing them with retained report ownership
/// (§FS-001-forge-interface.6.1). Empty obsolete whole placeholders can go;
/// nonempty whole answers remain opaque, with their original metadata.
fn reconcile(pairs: &mut Vec<(History, Parts)>, declared: &[Option<&str>]) {
    for (history, _) in pairs.iter_mut() {
        history.retained_only = !declared.contains(&history.capability.as_deref());
    }
    pairs.retain(|(history, parts)| {
        history.required() || history.capability.is_some() || parts.iter().any(|p| !p.is_empty())
    });
    for &capability in declared {
        if !pairs
            .iter()
            .any(|(history, _)| history.capability.as_deref() == capability)
        {
            pairs.push((History::of(capability), Vec::new()));
        }
    }
}

/// Lay histories and their reports into one slot: block by block, and within
/// a block history by history in fixed order, whichever run wrote each
/// (§AR-008-pipeline.2). What the slot as a whole reads as follows from its
/// histories.
fn assemble(mut pairs: Vec<(History, Parts)>) -> ProviderSlot {
    pairs.sort_by_key(|(history, _)| history.rank());
    let blocks = pairs
        .iter()
        .map(|(_, parts)| parts.len())
        .max()
        .unwrap_or(0);
    let histories: Vec<History> = pairs
        .iter()
        .map(|(history, parts)| History {
            blocks: parts.iter().map(Vec::len).collect(),
            ..history.clone()
        })
        .collect();
    let mut columns: Vec<_> = pairs
        .into_iter()
        .map(|(_, parts)| parts.into_iter())
        .collect();
    let mut matters = Vec::new();
    for _ in 0..blocks {
        for column in &mut columns {
            if let Some(part) = column.next() {
                matters.extend(part);
            }
        }
    }
    summarize(histories, matters)
}

/// What a slot reads as from its histories: failed where any history's last
/// asking failed, with every distinct diagnosis; stale where any holds
/// last-good reports; last answered when its oldest history did.
fn summarize(histories: Vec<History>, matters: Vec<Matter>) -> ProviderSlot {
    let mut errors: Vec<&str> = Vec::new();
    for error in histories
        .iter()
        .filter_map(|history| history.error.as_deref())
    {
        if !errors.contains(&error) {
            errors.push(error);
        }
    }
    let fetched_at = match histories
        .iter()
        .filter(|history| history.required())
        .all(|history| history.answered_at.is_some())
    {
        true => histories
            .iter()
            .filter(|history| history.required())
            .filter_map(|history| history.answered_at)
            .min(),
        false => None,
    };
    ProviderSlot {
        fetched_at,
        ok: errors.is_empty(),
        error: (!errors.is_empty()).then(|| errors.join("; ")),
        stale: histories.iter().any(|history| history.stale),
        unreachable: !errors.is_empty()
            && histories
                .iter()
                .filter(|history| history.error.is_some())
                .all(|history| history.unreachable),
        matters,
        histories,
        ..ProviderSlot::default()
    }
}

/// A history asked now that did not answer completely: it keeps its last-good
/// reports and time, is marked failed, and is stale where it holds anything.
fn failed(history: History, parts: &Parts, now: DateTime<Utc>, failure: Failure) -> History {
    History {
        asked_at: Some(now),
        error: Some(failure.message.to_string()),
        unreachable: failure.unreachable,
        stale: parts.iter().any(|part| !part.is_empty()),
        ..history
    }
}

/// Commit a source asked whole: by a plain refresh, or by one narrowed to the
/// source (§FS-001-forge-interface.6.1). A complete answer replaces every
/// history, empty ones included, with the histories the source answered now.
/// Where any contribution failed, every history keeps its last-good answer, is
/// marked stale and failed, and is still stamped asked; a source with no
/// history yet gets one per capability `declared` names, holding nothing.
///
/// `asking` is when the run began asking and when it stamps; a bare instant is
/// a run that began when it stamped. The source's branch histories are carried
/// over, but a complete answer drops each one that began before it did
/// (§FS-001-forge-interface.6.1.1).
pub fn commit_whole(
    previous: Option<&ProviderSlot>,
    asking: impl Into<Asking>,
    answer: Result<Vec<(Option<&str>, Parts)>, Failure>,
    declared: &[Option<&str>],
) -> ProviderSlot {
    let Asking { began, now } = asking.into();
    let failure = match answer {
        Ok(histories) => {
            let mut slot = assemble(
                histories
                    .into_iter()
                    .map(|(capability, parts)| {
                        let cursor = previous
                            .and_then(|slot| slot.history(capability))
                            .and_then(|history| history.cursor.clone());
                        let history = History {
                            asked_at: Some(now),
                            answered_at: Some(now),
                            began_at: Some(began),
                            cursor,
                            ..History::of(capability)
                        };
                        (history, parts)
                    })
                    .collect(),
            );
            let answered = slot.history(Some(PULLS)).map(|_| began);
            slot.heads = carried(previous, answered);
            return slot;
        }
        Err(failure) => failure,
    };
    let mut kept: Vec<(History, Parts)> = match previous.filter(|slot| !slot.histories.is_empty()) {
        Some(slot) => slot.histories.iter().cloned().zip(split(slot)).collect(),
        None if declared.is_empty() => vec![(History::of(None), Vec::new())],
        None => declared
            .iter()
            .map(|capability| (History::of(*capability), Vec::new()))
            .collect(),
    };
    reconcile(&mut kept, declared);
    let mut slot = assemble(
        kept.into_iter()
            .map(|(history, parts)| (failed(history, &parts, now, failure), parts))
            .collect(),
    );
    slot.heads = carried(previous, None);
    slot
}

/// Commit one capability of a source, asked alone
/// (§FS-001-forge-interface.6.1, §FS-011-command-line.9.2). A complete answer
/// replaces that history, an empty one included; a failed or partial one keeps
/// its last-good answer and marks it. Every other history is left exactly as
/// it was, and a capability `declared` names that the slot has no history for
/// yet is recorded as never asked rather than as an empty answer. A nonempty
/// whole answer retains its opaque reports and metadata beside the declaration.
/// The source's branch histories are carried over, and a complete
/// `pull-requests` answer drops each one that began before it did
/// (§FS-001-forge-interface.6.1.1).
pub fn commit_one(
    previous: Option<&ProviderSlot>,
    asking: impl Into<Asking>,
    capability: &str,
    declared: &[Option<&str>],
    answer: Result<Parts, Failure>,
) -> ProviderSlot {
    let Asking { began, now } = asking.into();
    let answered = (answer.is_ok() && capability == PULLS).then_some(began);
    let mut pairs: Vec<(History, Parts)> = match previous {
        Some(slot) => slot.histories.iter().cloned().zip(split(slot)).collect(),
        None => Vec::new(),
    };
    reconcile(&mut pairs, declared);
    if !pairs
        .iter()
        .any(|(history, _)| history.capability.as_deref() == Some(capability))
    {
        pairs.push((History::of(Some(capability)), Vec::new()));
    }
    if let Some((history, parts)) = pairs
        .iter_mut()
        .find(|(history, _)| history.capability.as_deref() == Some(capability))
    {
        match answer {
            Ok(answered) => {
                *history = History {
                    asked_at: Some(now),
                    answered_at: Some(now),
                    began_at: Some(began),
                    cursor: history.cursor.take(),
                    ..History::of(Some(capability))
                };
                *parts = answered;
            }
            Err(failure) => *history = failed(history.clone(), parts, now, failure),
        }
        // An attempted capability is not a successful declaration. Where a
        // probe failed, the last successful declarations still govern.
        history.retained_only = !declared.contains(&Some(capability));
    }
    let mut slot = assemble(pairs);
    slot.heads = carried(previous, answered);
    slot
}

/// When a run began asking and when it stamps what it was answered. "Newer"
/// between two answers compares when each run began, because a refresh stamps
/// only once its whole fetch is over (§FS-001-forge-interface.6.1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asking {
    pub began: DateTime<Utc>,
    pub now: DateTime<Utc>,
}

/// A run stamped at one instant that began asking then too.
impl From<DateTime<Utc>> for Asking {
    fn from(now: DateTime<Utc>) -> Asking {
        Asking { began: now, now }
    }
}

/// When the run that gave a history's last complete answer began asking; None
/// where it never answered, which counts as the earliest. A history written
/// before the start was kept began when that answer was asked, which is when it
/// was stamped answered (§FS-001-forge-interface.6.1.1).
fn began(history: &History) -> Option<DateTime<Utc>> {
    history
        .answered_at
        .map(|answered| history.began_at.unwrap_or(answered))
}

/// One head's pull requests, kept as a history of its own beside the source's
/// declared histories and never among them (§FS-001-forge-interface.6.1.1).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HeadHistory {
    /// The head branch whose pull requests were asked.
    pub head: String,
    /// Its completeness and times; `capability` is `pull-requests`.
    #[serde(default)]
    pub history: History,
    /// What its last complete answer reported, block by block as
    /// `history.blocks` counts them.
    #[serde(default)]
    pub matters: Vec<Matter>,
}

impl HeadHistory {
    /// Its reports per block, as its counts say, or all in its first block
    /// where they do not add up.
    fn parts(&self) -> Vec<&[Matter]> {
        let counts = &self.history.blocks;
        if counts.iter().sum::<usize>() != self.matters.len() {
            return vec![&self.matters[..]];
        }
        let mut offset = 0;
        counts
            .iter()
            .map(|count| {
                let part = &self.matters[offset..offset + count];
                offset += count;
                part
            })
            .collect()
    }

    /// What the source's error line says of it while its last asking failed
    /// (§FS-001-forge-interface.6.1.1): its error, named by its head.
    pub fn failure(&self) -> Option<String> {
        self.history
            .error
            .as_ref()
            .map(|error| format!("{}'s pull requests: {error}", self.head))
    }
}

/// The branch histories a commit of the source keeps: every one, except — when
/// a complete `pull-requests` answer is committed, which began at `answered` —
/// each one that began before it did, since it can never win again
/// (§FS-001-forge-interface.6.1.1). One that never answered is judged by when
/// it was asked.
fn carried(previous: Option<&ProviderSlot>, answered: Option<DateTime<Utc>>) -> Vec<HeadHistory> {
    let Some(slot) = previous else {
        return Vec::new();
    };
    slot.heads
        .iter()
        .filter(|head| {
            answered.is_none_or(|whole| {
                began(&head.history)
                    .or(head.history.asked_at)
                    .is_some_and(|branch| branch >= whole)
            })
        })
        .cloned()
        .collect()
}

/// Commit one head's pull requests, asked by a refresh narrowed to one branch
/// (§FS-001-forge-interface.6.1.1, §FS-011-command-line.9.2.1). `began` is
/// when the run began asking and `now` when it stamps.
///
/// A complete answer replaces that head's branch history, an empty one
/// included; a failed or partial one keeps its last-good answer and marks it
/// stale and failed; either way it is stamped asked. Nothing else of the slot
/// moves: no declared history is stamped, replaced or completed, and no other
/// head is touched, so neither the source's age nor whether it reads failed
/// changes.
pub fn commit_head(
    previous: Option<&ProviderSlot>,
    head: &str,
    began: DateTime<Utc>,
    now: DateTime<Utc>,
    answer: Result<Parts, Failure>,
) -> ProviderSlot {
    let mut slot = previous.cloned().unwrap_or_default();
    let kept = match slot.heads.iter().position(|kept| kept.head == head) {
        Some(index) => slot.heads.remove(index),
        None => HeadHistory {
            head: head.to_string(),
            history: History::of(Some(PULLS)),
            matters: Vec::new(),
        },
    };
    let next = match answer {
        Ok(parts) => HeadHistory {
            history: History {
                asked_at: Some(now),
                answered_at: Some(now),
                began_at: Some(began),
                blocks: parts.iter().map(Vec::len).collect(),
                ..History::of(Some(PULLS))
            },
            matters: parts.into_iter().flatten().collect(),
            ..kept
        },
        Err(failure) => HeadHistory {
            history: History {
                asked_at: Some(now),
                error: Some(failure.message.to_string()),
                unreachable: failure.unreachable,
                stale: !kept.matters.is_empty(),
                ..kept.history
            },
            ..kept
        },
    };
    slot.heads.push(next);
    slot.heads.sort_by(|a, b| a.head.cmp(&b.head));
    slot
}

/// A source the cache holds no declared history of, with one per capability
/// `declared` names, each never asked rather than answered empty
/// (§FS-001-forge-interface.6.1), and its branch histories kept.
pub fn unasked(previous: Option<&ProviderSlot>, declared: &[Option<&str>]) -> ProviderSlot {
    let mut slot = assemble(
        declared
            .iter()
            .map(|capability| (History::of(*capability), Vec::new()))
            .collect(),
    );
    slot.heads = carried(previous, None);
    slot
}

/// A slot's reports as the merge reads them, where a branch history decides
/// any: each shown report with the stale mark of the history it is shown from,
/// and the declared `pull-requests` reports the branch histories hide.
struct Layout<'a> {
    shown: Vec<(&'a Matter, bool)>,
    hidden: Vec<&'a Matter>,
}

/// Decide which answer is shown (§FS-001-forge-interface.6.1.1). None where no
/// branch history wins, or the slot's counts do not add up, and the slot's own
/// reports are read as they are.
///
/// A branch history wins when its last complete answer began after the
/// declared `pull-requests` history's did; one that never answered is the
/// earliest, and a tie goes to the declared history. Over the winners, a pull
/// request one of them reports is shown from the newest that reports it; one
/// they cover — reported on their head by the declared history, judged by the
/// head the forge reported (§FS-008-attribution.2.1), or reported by any of
/// them — and none reports is gone; the declared report of either is hidden.
/// A shown branch report takes the `pull-requests` place within its block
/// (§AR-008-pipeline.2).
fn lay<'a>(slot: &'a ProviderSlot) -> Option<Layout<'a>> {
    if slot.heads.is_empty() {
        return None;
    }
    let pulls = slot
        .histories
        .iter()
        .position(|history| history.capability.as_deref() == Some(PULLS));
    let declared = pulls.and_then(|index| began(&slot.histories[index]));
    let mut winners: Vec<(&'a HeadHistory, DateTime<Utc>)> = slot
        .heads
        .iter()
        .filter_map(|head| {
            began(&head.history)
                .filter(|branch| declared.is_none_or(|whole| *branch > whole))
                .map(|branch| (head, branch))
        })
        .collect();
    if winners.is_empty() {
        return None;
    }
    let columns = columns(slot)?;
    // Newest first, so the first winner to report a pull request is the one
    // it is shown from, whatever order the heads were asked in.
    winners.sort_by(|(a, began_a), (b, began_b)| {
        began_b.cmp(began_a).then_with(|| a.head.cmp(&b.head))
    });
    let mut owner: HashMap<&str, usize> = HashMap::new();
    for (index, (head, _)) in winners.iter().enumerate() {
        for matter in &head.matters {
            owner.entry(matter.key.as_str()).or_insert(index);
        }
    }
    let covered = |matter: &Matter| {
        owner.contains_key(matter.key.as_str())
            || matter
                .raw
                .get("branch")
                .and_then(Value::as_str)
                .is_some_and(|on| winners.iter().any(|(head, _)| head.head == on))
    };
    let branch_parts: Vec<Vec<&'a [Matter]>> =
        winners.iter().map(|(head, _)| head.parts()).collect();
    let blocks = columns
        .iter()
        .chain(&branch_parts)
        .map(Vec::len)
        .max()
        .unwrap_or(0);
    let place = |block: usize, shown: &mut Vec<(&'a Matter, bool)>| {
        for (index, (head, _)) in winners.iter().enumerate() {
            let part = branch_parts[index].get(block).copied().unwrap_or_default();
            for matter in part {
                if owner.get(matter.key.as_str()) == Some(&index) {
                    shown.push((matter, head.history.stale));
                }
            }
        }
    };
    let rank = History::of(Some(PULLS)).rank();
    let mut shown = Vec::new();
    let mut hidden = Vec::new();
    for block in 0..blocks {
        let mut placed = false;
        for (index, history) in slot.histories.iter().enumerate() {
            if !placed && history.rank() > rank {
                place(block, &mut shown);
                placed = true;
            }
            let part = columns[index].get(block).copied().unwrap_or_default();
            if Some(index) != pulls {
                shown.extend(part.iter().map(|matter| (matter, history.stale)));
                continue;
            }
            for matter in part {
                match covered(matter) {
                    true => hidden.push(matter),
                    false => shown.push((matter, history.stale)),
                }
            }
            place(block, &mut shown);
            placed = true;
        }
        if !placed {
            place(block, &mut shown);
        }
    }
    Some(Layout { shown, hidden })
}

/// The reports of a slot as the merge reads them: the declared histories'
/// reports, with those a winning branch history covers decided by it
/// (§FS-001-forge-interface.6.1.1, §AR-008-pipeline.2).
pub fn shown(slot: &ProviderSlot) -> Vec<&Matter> {
    match lay(slot) {
        None => slot.matters.iter().collect(),
        Some(layout) => layout.shown.into_iter().map(|(matter, _)| matter).collect(),
    }
}

/// The reports a winning branch history hides that the declared histories
/// still report, which pruning read marks counts as live: only a whole reading
/// deletes a mark (§FS-001-forge-interface.6.1.1, §AR-006-matters.4).
pub fn hidden(slot: &ProviderSlot) -> Vec<Matter> {
    lay(slot)
        .map(|layout| layout.hidden.into_iter().cloned().collect())
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
