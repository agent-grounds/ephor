//! The selector's `deadline` field (§FS-005-dispatch.31.3): how close the
//! matter's deadline in force must be for a recipe to hold. Kept apart from
//! the selector it belongs to, which is long enough without it.
//!
//! It is the one field a selector asks against the clock, so it is asked at a
//! moment the caller hands in: a sweep that judges every matter at the moment
//! it began gives each of them the same answer.

use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};

use crate::deadline::Which;
use crate::feed::model::Item;
use crate::interval::Unit;

use super::Refusal;

/// `{"soft": "<length>", "hard": "<length>"}`: each deadline written must be
/// in force and at most that far ahead, passed included, so `"0h"` asks for
/// one that has passed (§FS-005-dispatch.31.3). Every key written must hold.
/// The lengths are kept as written, so a recipe read and written back keeps
/// its spelling, and are read where the recipe is: `{}` and a length that
/// does not read are refused there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Written")]
pub struct DeadlineAsk {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soft: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hard: Option<String>,
}

/// The map as written, before it is held to the rule.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    #[serde(default)]
    soft: Option<String>,
    #[serde(default)]
    hard: Option<String>,
}

impl TryFrom<Written> for DeadlineAsk {
    type Error = String;

    fn try_from(written: Written) -> Result<DeadlineAsk, String> {
        let ask = DeadlineAsk {
            soft: written.soft,
            hard: written.hard,
        };
        if ask.soft.is_none() && ask.hard.is_none() {
            return Err("a deadline selector names soft, hard or both".to_string());
        }
        for (which, text) in ask.asked() {
            within(which, text)?;
        }
        Ok(ask)
    }
}

/// A length a deadline may be asked within: a whole number and `m`, `h`, `d`
/// or `w`, read as every length in ephor is ([`crate::interval::read`]).
fn within(which: Which, text: &str) -> Result<TimeDelta, String> {
    crate::interval::read(
        text.trim(),
        &[Unit::Minute, Unit::Hour, Unit::Day, Unit::Week],
    )
    .map_err(|_| {
        format!(
            "deadline.{} '{text}' is not a length ephor reads: write a whole number and m, h, d \
             or w, such as 3d; 0h asks for one that has passed",
            which.label()
        )
    })
}

impl DeadlineAsk {
    /// The deadlines written, soft first, each with its length as written.
    fn asked(&self) -> impl Iterator<Item = (Which, &str)> {
        [(Which::Soft, &self.soft), (Which::Hard, &self.hard)]
            .into_iter()
            .filter_map(|(which, text)| Some((which, text.as_deref()?)))
    }

    /// Why the matter is refused at `now`, naming every deadline written that
    /// did not hold; `None` where all of them did. A matter with no such
    /// deadline in force is refused, by §FS-005-dispatch.31's silence rule, and
    /// so is a finished one, which has no deadline (§FS-022-deadlines.1).
    pub(super) fn refusal(&self, item: &Item, now: DateTime<Utc>) -> Option<Refusal> {
        if item.is_finished() {
            return Some(Refusal::new(
                "deadline",
                "the matter is finished, and a finished matter has no deadline",
            ));
        }
        let deadlines = item.deadlines();
        let refused: Vec<String> = self
            .asked()
            .filter_map(|(which, written)| {
                let length = match within(which, written) {
                    Ok(length) => length,
                    Err(unread) => return Some(unread),
                };
                let asks = if length == TimeDelta::zero() {
                    "one that has passed".to_string()
                } else {
                    format!("one within {}", written.trim())
                };
                let label = which.label();
                let Some(stated) = deadlines.get(which) else {
                    return Some(format!(
                        "the matter has no {label} deadline; the selector asks for {asks}"
                    ));
                };
                if stated.at.signed_duration_since(now) <= length {
                    return None;
                }
                // Still ahead, so said rounded up: never nearer than it is
                // (§FS-022-deadlines.6.1).
                let left = crate::deadline::left(now, stated.at);
                let ahead = left.trim_start_matches("in ");
                Some(format!(
                    "the {label} deadline is {ahead} ahead; the selector asks for {asks}"
                ))
            })
            .collect();
        (!refused.is_empty()).then(|| Refusal::new("deadline", refused.join(", ")))
    }
}

#[cfg(test)]
#[path = "deadline_ask_tests.rs"]
mod tests;
