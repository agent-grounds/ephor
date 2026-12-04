//! Per-project custom status: a summons on the project, whose answer becomes
//! status items. This is the no-recompile extension point — any script that
//! reports what it knows is a provider (§FS-006-project-interface.3).
//!
//! The command is run by the one executor (§AR-002-summons), so it is told
//! about the project in the same `EPHOR_*` vocabulary every other summons
//! receives and may answer in the published envelope by writing
//! `$EPHOR_ANSWER` (§FS-006-project-interface.4). Reading structure out of
//! standard output is the legacy binding option this provider predates the
//! envelope with, kept and marked as such: a contract that parses stdout would
//! make every honest log line a protocol violation.

use std::cell::RefCell;
use std::path::Path;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Map, Value};

use crate::feed::model::{
    custom_status_raw, Item, ItemKind, CUSTOM_STATUS_ANSWER, SOURCE_METADATA,
};
use crate::feed::provider::{Fetched, Provider, ProviderContext, ProviderError, ProviderResult};
use crate::feed::providers::parse_config;
use crate::monitors::route::Outcome as Samples;
use crate::seams::dossier;
use crate::seams::summons::{self, Mode, Outcome, Place, Site, Summons};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    #[allow(dead_code)]
    provider: String,
    command: String,
    #[serde(default)]
    format: Format,
    /// Working directory; defaults to the project root. `{project_root}` is
    /// substituted.
    #[serde(default)]
    cwd: Option<String>,
}

/// How this binding reports. `Answer` is the envelope every other verb speaks;
/// `Text` and `Json` read standard output, which only this binding does and
/// only because it is older than the envelope.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Format {
    #[default]
    Text,
    Json,
    Answer,
}

pub struct CustomStatus {
    config: Config,
}

impl CustomStatus {
    pub fn from_config(config: &Value) -> Result<Self, ProviderError> {
        Ok(CustomStatus {
            config: parse_config(config)?,
        })
    }

    fn item_from_json(&self, ctx: &ProviderContext, value: &Value, index: usize) -> Item {
        let title = value
            .get("title")
            .or_else(|| value.get("summary"))
            .and_then(Value::as_str)
            .unwrap_or("status")
            .to_string();
        Item {
            id: self.id(ctx, index),
            project: ctx.project_id.clone(),
            source: "custom-status".to_string(),
            kind: ItemKind::Status,
            role: None,
            title,
            url: value.get("url").and_then(Value::as_str).map(String::from),
            state: value
                .get("status")
                .and_then(Value::as_str)
                .map(String::from),
            needs_response: value
                .get("needs_response")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            updated_at: chrono::Utc::now(),
            raw: custom_status_raw(value.clone(), None),
        }
    }

    fn id(&self, ctx: &ProviderContext, index: usize) -> String {
        let suffix = if index == 0 {
            String::new()
        } else {
            format!(":{index}")
        };
        format!("custom-status:{}{suffix}", ctx.project_id)
    }

    /// One status row per matter the answer reported, and one from the
    /// envelope's own `summary` where it reported no matters at all — the
    /// common one-line case (§FS-006-project-interface.4).
    fn items_from_answer(
        &self,
        ctx: &ProviderContext,
        answer: &summons::Answer,
    ) -> Result<Vec<Item>, ProviderError> {
        let Some(normalized) = &answer.answer else {
            return Ok(Vec::new());
        };
        if !normalized.matters.is_empty() {
            return normalized
                .matters
                .iter()
                .enumerate()
                .map(|(index, matter)| {
                    let updated_at = matter
                        .time
                        .as_deref()
                        .map(|time| {
                            chrono::DateTime::parse_from_rfc3339(time)
                                .map(|time| time.with_timezone(&chrono::Utc))
                                .map_err(|err| {
                                    ProviderError(format!(
                                        "invalid activity time for {}: {err}",
                                        matter.key
                                    ))
                                })
                        })
                        .transpose()?
                        .unwrap_or_else(chrono::Utc::now);
                    Ok(Item {
                        id: matter.key.clone(),
                        project: ctx.project_id.clone(),
                        source: "custom-status".to_string(),
                        kind: ItemKind::Status,
                        role: None,
                        title: matter.title.clone().unwrap_or_else(|| matter.key.clone()),
                        url: matter.url.clone(),
                        state: matter.state.clone(),
                        needs_response: normalized.facts.needs_response.unwrap_or(false)
                            && index == 0,
                        updated_at,
                        raw: answer_matter_raw(matter),
                    })
                })
                .collect();
        }
        let Some(summary) = normalized.facts.summary.clone() else {
            return Ok(Vec::new());
        };
        Ok(vec![Item {
            id: self.id(ctx, 0),
            project: ctx.project_id.clone(),
            source: "custom-status".to_string(),
            kind: ItemKind::Status,
            role: None,
            title: summary,
            url: normalized.facts.url.clone(),
            state: None,
            needs_response: normalized.facts.needs_response.unwrap_or(false),
            updated_at: chrono::Utc::now(),
            raw: custom_status_raw(Value::Object(normalized.facts.data.clone()), None),
        }])
    }
}

/// Preserve the envelope's typed matter fields beside its free passthrough,
/// with the typed vocabulary taking precedence. The reader has already
/// overlaid explicitly empty lists while their presence was still available.
/// Provenance is authored only after escaping colliding input, and never
/// replaces a non-object passthrough value (§FS-006-project-interface.4).
fn answer_matter_raw(matter: &crate::seams::answer::Matter) -> Value {
    let mut raw = matter.data.clone();
    raw.insert("key".to_string(), Value::String(matter.key.clone()));
    insert_optional(&mut raw, "kind", matter.kind.as_deref());
    insert_optional(&mut raw, "title", matter.title.as_deref());
    insert_optional(&mut raw, "state", matter.state.as_deref());
    if let Some(terminal) = matter.terminal {
        raw.insert("terminal".to_string(), Value::Bool(terminal));
    }
    insert_optional(&mut raw, "url", matter.url.as_deref());
    insert_optional(&mut raw, "repo", matter.repo.as_deref());
    insert_optional(&mut raw, "number", matter.number.as_deref());
    insert_optional(&mut raw, "branch", matter.branch.as_deref());
    insert_optional(&mut raw, "time", matter.time.as_deref());
    if !matter.refs.is_empty() {
        raw.insert("refs".to_string(), strings(&matter.refs));
    }
    if !matter.reasons.is_empty() {
        raw.insert("reasons".to_string(), strings(&matter.reasons));
    }
    let mut provenance = Map::new();
    provenance.insert(
        "time_supplied".to_string(),
        Value::Bool(matter.time.is_some()),
    );
    provenance.insert(
        "terminal".to_string(),
        matter.terminal.map(Value::Bool).unwrap_or(Value::Null),
    );
    let source = raw
        .entry(SOURCE_METADATA.to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if let Some(source) = source.as_object_mut() {
        source.insert(
            CUSTOM_STATUS_ANSWER.to_string(),
            Value::Object(provenance.clone()),
        );
    }
    custom_status_raw(Value::Object(raw), Some(Value::Object(provenance)))
}

fn insert_optional(raw: &mut Map<String, Value>, key: &str, value: Option<&str>) {
    if let Some(value) = value {
        raw.insert(key.to_string(), Value::String(value.to_string()));
    }
}

fn strings(values: &[String]) -> Value {
    Value::Array(values.iter().cloned().map(Value::String).collect())
}

/// Only this adapter overlays typed lists into passthrough. Do it while the
/// validated input still distinguishes omission from an explicit empty list,
/// leaving the shared reader and its publicly constructible types unchanged
/// for every other answer consumer (§FS-006-project-interface.4).
fn read_answer(
    text: &str,
    verb: &str,
    place: &Path,
) -> crate::error::Result<crate::seams::answer::Normalized> {
    let mut normalized = crate::seams::answer::parse(text, verb, place)?;
    let input: Value = serde_json::from_str(text).expect("the shared reader validated this JSON");
    if let Some(matters) = input.get("matters").and_then(Value::as_array) {
        for (matter, input) in normalized.matters.iter_mut().zip(matters) {
            for field in ["refs", "reasons"] {
                if let Some(value) = input.get(field) {
                    matter.data.insert(field.to_string(), value.clone());
                }
            }
        }
    }
    Ok(normalized)
}

impl Provider for CustomStatus {
    fn name(&self) -> &'static str {
        "custom-status"
    }

    fn fetch(&self, ctx: &ProviderContext) -> ProviderResult {
        self.answer(ctx).0
    }

    /// The feed's answer, and beside it what the envelope carried in its
    /// `monitors`, handed to the monitor machinery on a plain refresh
    /// (§FS-021-monitors.8.3).
    fn fetch_histories(&self, ctx: &ProviderContext) -> Fetched {
        let (answer, samples) = self.answer(ctx);
        Fetched {
            samples,
            ..Fetched::whole(answer.map_err(|err| err.0))
        }
    }
}

impl CustomStatus {
    fn answer(&self, ctx: &ProviderContext) -> (ProviderResult, Option<Samples>) {
        let cwd = match &self.config.cwd {
            Some(cwd) => cwd.replace("{project_root}", &ctx.project_root.to_string_lossy()),
            None => ctx.project_root.to_string_lossy().into_owned(),
        };
        let (answer, carried) = match run(&self.config.command, ctx, Path::new(&cwd), ctx.timeout) {
            Ok(ran) => ran,
            Err(err) => {
                let samples = Samples::Failed(err.0.clone());
                return (Err(err), Some(samples));
            }
        };
        // Parked is a source saying "nothing to report just now", which is a
        // status of none rather than a failure (§FS-006-project-interface.3).
        match answer.outcome {
            Outcome::Done => {}
            Outcome::Parked => return (Ok(Vec::new()), Some(Samples::Parked)),
            Outcome::Failed => {
                let why = format!(
                    "custom-status command {}",
                    match answer.exit_code {
                        Some(code) => format!("failed ({code})"),
                        None => "was killed".to_string(),
                    }
                );
                return (Err(ProviderError(why.clone())), Some(Samples::Failed(why)));
            }
        }
        let samples = match carried {
            Some(carried) => Some(Samples::Answered(carried)),
            None if self.config.format == Format::Answer => Some(Samples::Answered(Vec::new())),
            None => None,
        };
        (self.items(ctx, &answer), samples)
    }

    fn items(&self, ctx: &ProviderContext, answer: &summons::Answer) -> ProviderResult {
        // An envelope answers whatever the binding's format says: a command
        // that wrote one meant it.
        if answer.answer.is_some() || self.config.format == Format::Answer {
            return self.items_from_answer(ctx, answer);
        }

        let stdout = answer.output.clone().unwrap_or_default();
        match self.config.format {
            // Configured for the envelope and silent: nothing to report.
            Format::Answer => Ok(Vec::new()),
            Format::Text => {
                let text = stdout.trim();
                if text.is_empty() {
                    return Ok(Vec::new());
                }
                Ok(vec![Item {
                    id: self.id(ctx, 0),
                    project: ctx.project_id.clone(),
                    source: "custom-status".to_string(),
                    kind: ItemKind::Status,
                    role: None,
                    title: text.lines().next().unwrap_or("").to_string(),
                    url: None,
                    state: None,
                    needs_response: false,
                    updated_at: chrono::Utc::now(),
                    raw: Value::Null,
                }])
            }
            Format::Json => {
                let value: Value = serde_json::from_str(stdout.trim())
                    .map_err(|err| ProviderError(format!("invalid status JSON: {err}")))?;
                match value {
                    Value::Array(entries) => Ok(entries
                        .iter()
                        .enumerate()
                        .map(|(index, entry)| self.item_from_json(ctx, entry, index))
                        .collect()),
                    other => Ok(vec![self.item_from_json(ctx, &other, 0)]),
                }
            }
        }
    }
}

/// The summons this provider is: the project's own command, in the project's
/// place, captured because nobody is watching a refresh.
fn run(
    command: &str,
    ctx: &ProviderContext,
    cwd: &Path,
    timeout: Duration,
) -> Result<(summons::Answer, Option<Vec<Value>>), ProviderError> {
    let site = Site::root(cwd);
    // The organization the registry places the project in travels with the
    // context, so this command is told it the way a menu action and a ticket
    // are (§FS-005-dispatch.8).
    let dossier = dossier::of_project(
        &ctx.project_id,
        &ctx.project_root,
        cwd,
        ctx.organization.as_ref(),
        None,
    );
    let summons = Summons::new("custom-status", command)
        .at(Place::Workspace)
        .carrying(dossier);
    // The samples ride beside the envelope rather than in it, so the public
    // answer types stay as every other consumer reads them.
    let carried: RefCell<Option<Vec<Value>>> = RefCell::new(None);
    let reader = |text: &str, verb: &str, place: &Path| {
        let normalized = read_answer(text, verb, place)?;
        *carried.borrow_mut() = Some(crate::monitors::reader::samples(text));
        Ok(normalized)
    };
    summons::run_with_answer_reader(&summons, &site, Mode::Captured(timeout), &reader)
        .map(|answer| (answer, carried.take()))
        .map_err(|err| ProviderError(err.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feed::provider::ProviderContext;
    use serde_json::json;
    use std::path::{Path, PathBuf};

    fn items(answer: Value) -> Vec<Item> {
        let answer = summons::Answer {
            outcome: Outcome::Done,
            exit_code: Some(0),
            answer: Some(
                read_answer(&answer.to_string(), "custom-status", Path::new("/fixture")).unwrap(),
            ),
            output: Some(String::new()),
            errors: Some(String::new()),
            place: PathBuf::from("/fixture"),
        };
        let provider = CustomStatus::from_config(&json!({
            "provider": "custom-status",
            "command": "true",
            "format": "answer"
        }))
        .unwrap();
        provider
            .items_from_answer(
                &ProviderContext {
                    project_id: "demo".to_string(),
                    project_root: PathBuf::from("/fixture"),
                    organization: None,
                    main_branch: "main".to_string(),
                    tickets: Vec::new(),
                    github_user: None,
                    timeout: Duration::from_secs(1),
                    secrets_dir: PathBuf::from("/secrets"),
                },
                &answer,
            )
            .unwrap()
    }

    /// The adapter carries source activity and typed metadata into its item,
    /// with typed fields taking precedence over passthrough
    /// (§FS-006-project-interface.4).
    #[test]
    fn custom_status_answer_unit_mapping_keeps_activity_and_typed_metadata() {
        let rows = items(json!({
            "v": 1,
            "matters": [{
                "key": "poll:fixed",
                "state": "waiting",
                "terminal": false,
                "time": "2026-09-01T00:00:00Z",
                "refs": [],
                "data": {
                    "terminal": "pretender",
                    "refs": ["passthrough-ref"],
                    "episode": "fixed",
                    "_ephor": {
                        "keep": "unrelated-passthrough",
                        "custom_status_answer": {
                            "time_supplied": false,
                            "terminal": "pretender"
                        }
                    }
                }
            }, {
                "key": "poll:omitted",
                "data": { "refs": ["passthrough-ref"] }
            }]
        }));
        assert_eq!(rows[0].updated_at.to_rfc3339(), "2026-09-01T00:00:00+00:00");
        assert_eq!(rows[0].raw["terminal"], false);
        assert_eq!(rows[0].raw["refs"], json!([]));
        assert_eq!(rows[0].raw["episode"], "fixed");
        assert_eq!(rows[0].raw["_ephor"]["keep"], "unrelated-passthrough");
        assert_eq!(
            rows[0].raw["_ephor"]["custom_status_answer"]["time_supplied"],
            true
        );
        assert_eq!(
            rows[0].raw["_ephor"]["custom_status_answer"]["terminal"],
            false
        );
        assert_eq!(rows[1].raw["refs"], json!(["passthrough-ref"]));
    }

    /// A custom-status matter states its deadlines in its own free passthrough,
    /// under the two names every source uses, and they reach the top of the
    /// item's `raw` as the script wrote them, whichever format it answered in
    /// (§FS-022-deadlines.2.1, §FS-006-project-interface.4). Nothing in the
    /// adapter reads them; they survive because passthrough does.
    #[test]
    fn a_matters_own_deadlines_survive_into_its_raw() {
        let rows = items(json!({
            "v": 1,
            "matters": [{
                "key": "release:notes",
                "data": {
                    "soft_deadline": "2026-12-08",
                    "hard_deadline": "2026-12-10T17:00:00+01:00"
                }
            }]
        }));
        assert_eq!(rows[0].raw["soft_deadline"], "2026-12-08");
        assert_eq!(rows[0].raw["hard_deadline"], "2026-12-10T17:00:00+01:00");
        let said = crate::deadline::said(&rows[0].raw);
        assert_eq!(
            said.hard.map(|at| at.to_rfc3339()).as_deref(),
            Some("2026-12-10T16:00:00+00:00")
        );

        // The legacy JSON object carries them at its top level the same way.
        let legacy = CustomStatus::from_config(&json!({
            "provider": "custom-status",
            "command": "true",
            "format": "json"
        }))
        .unwrap()
        .item_from_json(
            &ProviderContext {
                project_id: "demo".to_string(),
                project_root: PathBuf::from("/fixture"),
                organization: None,
                main_branch: "main".to_string(),
                tickets: Vec::new(),
                github_user: None,
                timeout: Duration::from_secs(1),
                secrets_dir: PathBuf::from("/secrets"),
            },
            &json!({ "title": "release", "hard_deadline": "2026-12-10" }),
            0,
        );
        assert_eq!(legacy.raw["hard_deadline"], "2026-12-10");
        assert!(legacy.raw.get("soft_deadline").is_none());
    }

    /// Explicit source finality governs both the adapter item and the matter
    /// made from it before state-name inference (§FS-003-feed-categories.2).
    #[test]
    fn custom_status_answer_unit_explicit_finality_precedes_state_spelling() {
        for (terminal, state, expected) in [(true, "waiting", true), (false, "done", false)] {
            let row = items(json!({
                "v": 1,
                "matters": [{
                    "key": "poll:fixed",
                    "state": state,
                    "terminal": terminal
                }]
            }))
            .remove(0);
            let matter = crate::matter::Matter::of_item(&row);
            assert_eq!(
                (row.is_finished(), matter.is_finished()),
                (expected, expected),
                "terminal {terminal} with state {state}"
            );
        }
    }
}
