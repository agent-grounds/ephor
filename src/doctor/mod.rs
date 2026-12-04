//! `ephor doctor` and `ephor capabilities` — is this still working
//! (§FS-010-doctor)?
//!
//! Everything that makes the watch untrue is quiet: a credential that
//! expired, an extension that left `PATH`, a checkout somebody deleted. None
//! of them announces itself; each one makes a section of the feed empty, which
//! is the one thing an empty section must never mean
//! (§FS-001-forge-interface.6). So ephor can be asked.
//!
//! This module composes and never judges (§FS-010-doctor.1). What a project
//! can do is [`CapabilitySet`]'s answer and why a rung is missing is its
//! sentence; what a source did is the refresh's answer with its own
//! unreachable split. A second opinion here would drift from the one the menu
//! refuses with, and a reader holding two answers has none.

mod deadlines;
mod monitors;
mod scratch;

use std::process::ExitCode;

use serde_json::{json, Value};

use crate::capabilities::{Bindings, CapabilitySet, Rung};
use crate::cli::{CapabilitiesArgs, DoctorArgs};
use crate::error::Result;
use crate::feed::cache::ProjectFeed;
use crate::feed::config::{load_config, StatusConfig};
use crate::feed::render::Style;

/// How a run came out, in the vocabulary the exit code speaks
/// (§FS-010-doctor.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Health {
    /// Everything asked answered, and every rung a project needs holds.
    Well,
    /// A rung is missing or a source was lost — the condition a person acts
    /// on.
    Degraded,
    /// Nothing on the site could be reached at all.
    Unreachable,
    /// ephor itself is wrong, which is the one answer waiting does not improve.
    Broken,
}

impl Health {
    pub fn code(self) -> ExitCode {
        match self {
            Health::Well => ExitCode::SUCCESS,
            Health::Broken => ExitCode::from(1),
            Health::Unreachable => ExitCode::from(3),
            Health::Degraded => ExitCode::from(4),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Health::Well => "well",
            Health::Degraded => "degraded",
            Health::Unreachable => "unreachable",
            Health::Broken => "broken",
        }
    }
}

/// The rungs whose absence is a fault rather than a choice
/// (§FS-010-doctor.1). Every other rung is something a project may simply not
/// be, and the ladder says so without anybody having to act.
const FAULTS: [Rung; 2] = [Rung::Observable, Rung::Placed];

/// One project's answer: its ladder, and what its sources did.
struct Diagnosis {
    project: String,
    /// Rungs held, in ladder order.
    held: Vec<Rung>,
    /// Rungs missing, each with the sentence that already says why.
    missing: Vec<(Rung, String)>,
    /// Sources that did not answer: name, what they said, and whether it is a
    /// network to wait out rather than a configuration to fix
    /// (§FS-001-forge-interface.6).
    silent: Vec<(String, String, bool)>,
    /// How many sources answered, and how many were asked. None where no
    /// refresh has produced a cache for this project at all, printed as
    /// `null` rather than zero (§FS-010-doctor.2.1).
    answering: Option<usize>,
    asked: Option<usize>,
    /// How many the configuration names — which is not the same number: a
    /// task store is probed and a shared source is site-level, and both are
    /// sources of this project's matters. The monitor slot counts in all
    /// three (§FS-021-monitors.17.5).
    configured: usize,
    /// How many of the world's sources are configured and how many answered:
    /// the counts above without the monitor slot, which the verdict is
    /// judged on, since the slot never makes a project reachable
    /// (§FS-021-monitors.17.5).
    world: (usize, Option<usize>),
    /// Where this checkout still keeps a piece of tool configuration under the
    /// deprecated `.agents/` name, one sentence per file, in the probe's own
    /// words (§FS-006-project-interface.12). Composed here and judged nowhere
    /// (§FS-010-doctor.1): it is news rather than a fault, so it moves neither
    /// the health below nor the exit code.
    deprecated: Vec<String>,
}

impl Diagnosis {
    /// A project is well when every source answered and every rung it cannot
    /// have chosen to be without holds.
    ///
    /// Most rungs are choices: a project with no runtime bound, no gate verbs
    /// and no task store is a project somebody watches and does not hand
    /// work to, which is the ladder working as intended
    /// (§FS-006-project-interface.10). Two are not. *observable* failing means
    /// nothing is watching it at all, and *placed* failing means the registry
    /// names a root that is not there — a row nobody updated after a directory
    /// moved, which is exactly the quiet rot a diagnosis exists to find.
    fn health(&self) -> Health {
        let (configured, answering) = self.world;
        if configured > 0 && answering == Some(0) {
            return Health::Unreachable;
        }
        if !self.silent.is_empty() || FAULTS.iter().any(|rung| !self.holds(*rung)) {
            return Health::Degraded;
        }
        Health::Well
    }

    fn holds(&self, rung: Rung) -> bool {
        self.held.contains(&rung)
    }

    /// The missing rungs a reader has to act on, and the ones that are merely
    /// what this project is.
    fn faults(&self) -> (Vec<&(Rung, String)>, Vec<&(Rung, String)>) {
        self.missing
            .iter()
            .partition(|(rung, _)| FAULTS.contains(rung))
    }

    fn to_json(&self) -> Value {
        json!({
            "project": self.project,
            "health": self.health().label(),
            "sources": {
                "configured": self.configured,
                "asked": self.asked,
                "answering": self.answering,
            },
            "held": self.held.iter().map(|rung| rung.name()).collect::<Vec<_>>(),
            "missing": self
                .missing
                .iter()
                .map(|(rung, why)| json!({ "rung": rung.name(), "why": why }))
                .collect::<Vec<_>>(),
            "silent": self
                .silent
                .iter()
                .map(|(name, why, unreachable)| {
                    json!({ "source": name, "why": why, "unreachable": unreachable })
                })
                .collect::<Vec<_>>(),
            // The same sentence a person reads, because a fact only a person
            // at a terminal can see is a fact nothing can act on
            // (§REQ-002-parity.3).
            "deprecated": self.deprecated,
        })
    }
}

/// Resolve one project's ladder from what is on disk and what the last refresh
/// left behind.
///
/// The judgement is [`CapabilitySet::resolve`]'s, once, exactly as the inbox
/// asks it (§FS-010-doctor.1) — this only hands it what it needs.
fn diagnose(
    registry_doc: &Value,
    config: &StatusConfig,
    project: &str,
    feed: Option<&ProjectFeed>,
) -> Diagnosis {
    let placement = crate::branches::Placement::load(registry_doc, project);
    let manifest = placement
        .as_ref()
        .and_then(crate::branches::Placement::manifest);
    let project_config = config.projects.get(project);
    // §FS-021-monitors.17.5: the monitor slot is one configured source, and no more.
    let world = (
        project_config.map(|p| p.providers.len()).unwrap_or(0),
        feed.and_then(ProjectFeed::world_answering),
    );
    let configured = world.0 + usize::from(feed.is_some_and(ProjectFeed::has_monitors));
    let answering = feed.and_then(ProjectFeed::answering);
    let asked = feed.and_then(ProjectFeed::asked);

    let bindings = Bindings {
        sources: world.0,
        answering: world.1,
        checkout: project_config
            .and_then(|p| p.checkout.as_ref())
            .map(|checkout| checkout.command.as_str()),
        // The bound runner, not the shipped word: the workable rung names
        // what this person's work would actually run (§FS-005-dispatch.14).
        runner: Some(crate::work::runtime::runner(&config.work)),
        clean: project_config.and_then(|p| p.clean.as_deref()),
        gate_reported: feed.is_some_and(ProjectFeed::reports_a_gate),
        manifest: manifest.as_ref(),
    };
    let set = CapabilitySet::resolve(project, placement.as_ref(), &bindings);

    let mut missing = Vec::new();
    for rung in Rung::all() {
        if let Some(why) = set.reason(rung) {
            missing.push((rung, why.to_string()));
        }
    }
    Diagnosis {
        project: project.to_string(),
        held: set.held(),
        missing,
        silent: feed
            .map(|feed| {
                feed.silent()
                    .into_iter()
                    .map(|(name, why, unreachable)| {
                        (name.to_string(), why.to_string(), unreachable)
                    })
                    .collect()
            })
            .unwrap_or_default(),
        answering,
        asked,
        configured,
        world,
        // Asked of the project's checkout, never of the registry row's root:
        // for a branch-addressable project that root is the container the
        // workspaces sit in, and the files are one level down inside each of
        // them (§FS-006-project-interface.12). One checkout answers for the
        // project, the main branch's by preference. A project with nothing on
        // disk has no checkout to read, which the missing *placed* rung says.
        deprecated: placement
            .as_ref()
            .and_then(crate::branches::Placement::project_checkout)
            .map(|checkout| deprecated_layout(&checkout))
            .unwrap_or_default(),
    }
}

/// What the probe has to say about where this checkout keeps the toolchain's
/// own files (§FS-006-project-interface.12): one sentence per file still under
/// the deprecated name, in the probe's words and not in `doctor`'s.
///
/// This is the same composition [`render_roster`] makes of the runtime
/// module's judgement — the question has an owner, and every surface with
/// something to say about the layout says that owner's sentence
/// (§FS-010-doctor.1).
fn deprecated_layout(checkout: &std::path::Path) -> Vec<String> {
    crate::grounds::in_a_checkout()
        .iter()
        .filter_map(|kept| kept.find(checkout)?.note)
        .collect()
}

/// The projects to look at: the one named, or everything configured.
fn selected(config: &StatusConfig, project: Option<&str>) -> Result<Vec<String>> {
    match project {
        Some(project) => {
            if !config.projects.contains_key(project) {
                return Err(crate::error::registry_error(format!(
                    "Project '{project}' has no feed configuration in {} (configured: {}).",
                    crate::feed::config::config_path().display(),
                    config
                        .projects
                        .keys()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                )));
            }
            Ok(vec![project.to_string()])
        }
        None => Ok(config.projects.keys().cloned().collect()),
    }
}

/// `ephor capabilities` — one project's ladder, or every project's
/// (§FS-010-doctor.2). Reads what is on disk and the last refresh; asks
/// nothing of any forge, so it costs a few stat calls.
pub fn capabilities(args: &CapabilitiesArgs) -> Result<ExitCode> {
    let config = load_config()?;
    let registry_doc = crate::feed::commands::load_registry_doc()?;
    let style = Style::detect();

    let mut rows = Vec::new();
    for project in selected(&config, args.project.as_deref())? {
        let feed = crate::feed::cache::load_feed(&project)?;
        rows.push(diagnose(&registry_doc, &config, &project, feed.as_ref()));
    }
    let roster = crate::work::runtime::roster::roster(&config.work, None);
    // What the providers behind that roster have left, as they were last
    // reported (§FS-005-dispatch.29). Read from the record a refresh left, so
    // this stays a reading that asks nothing of any forge or any vendor.
    let pools = pools(&config);

    if args.json {
        let out = json!({
            "projects": rows.iter().map(Diagnosis::to_json).collect::<Vec<_>>(),
            "roster": roster_json(&roster, &config),
            "pools": pools,
        });
        println!("{}", serde_json::to_string_pretty(&out).unwrap());
        return Ok(ExitCode::SUCCESS);
    }
    for (index, row) in rows.iter().enumerate() {
        if index > 0 {
            println!();
        }
        render_ladder(row, &style);
    }
    println!();
    render_roster(&roster, &config, &style);
    render_pools(&pools, &style);
    Ok(ExitCode::SUCCESS)
}

/// What every pool the roster reaches says about itself. Empty where there is
/// no roster to have pools behind it.
fn pools(config: &StatusConfig) -> Vec<crate::work::headroom::Standing> {
    match crate::work::Dispatcher::load(config) {
        Ok(mut dispatcher) => dispatcher.pools(None),
        // A ledger that will not load says nothing about any pool, and a
        // reading of what a project can do is not the place to fail on it.
        Err(_) => Vec::new(),
    }
}

/// The pool line each surface grows (§FS-005-dispatch.29): the pool, its
/// effective remaining or *unknown* with the reason it is unknown, and any
/// unexpired refusal with the instant it lifts. Public because `status` prints
/// the same line, and one fact should not read two ways depending on which
/// command printed it.
pub fn render_pools(pools: &[crate::work::headroom::Standing], style: &Style) {
    if pools.is_empty() {
        return;
    }
    println!();
    println!("{}", style.bold("what their providers have left"));
    for pool in pools {
        println!("  {}", pool_line(pool, style));
    }
}

/// One pool, in one line: what it has left or that nobody said, then when
/// anything about it lifts, then the reason — composed here rather than found
/// already written into the reason's own words.
fn pool_line(pool: &crate::work::headroom::Standing, style: &Style) -> String {
    let left = match pool.remaining {
        Some(remaining) => format!("{remaining} of its window left"),
        None => "unknown".to_string(),
    };
    let refused = match pool.refused_until {
        Some(until) => format!(", refused until {}", crate::work::headroom::instant(&until)),
        None => match pool.resets_at {
            Some(at) if pool.remaining.is_some() => {
                format!(", resetting at {}", crate::work::headroom::instant(&at))
            }
            _ => String::new(),
        },
    };
    let why = match &pool.why {
        Some(why) => format!(" — {why}"),
        None => String::new(),
    };
    format!(
        "{:<18} {}",
        pool.pool,
        style.dim(&format!("{left}{refused}{why}"))
    )
}

/// The roster (§FS-005-dispatch.14): each hand, what it resolves to, and why
/// an unavailable one is unavailable — shown with its reason, never hidden.
/// The judgement is the runtime module's; this only renders it
/// (§FS-010-doctor.1).
fn render_roster(
    roster: &crate::work::runtime::roster::Roster,
    config: &StatusConfig,
    style: &Style,
) {
    println!(
        "{}",
        style.bold(&format!(
            "who can be asked ({})",
            crate::work::runtime::runner(&config.work)
        ))
    );
    if let Some(why) = &roster.refusal {
        println!("  {}", style.dim(&format!("nobody — {why}")));
        return;
    }
    for hand in &roster.hands {
        let efforts = if hand.efforts.is_empty() {
            String::new()
        } else {
            format!(" · efforts: {}", hand.efforts.join(", "))
        };
        match &hand.available {
            None => println!(
                "  ✓ {:<18} {}",
                hand.id,
                style.dim(&format!("{}{efforts}", hand.resolves_to()))
            ),
            Some(why) => println!(
                "  {} {:<18} {}",
                style.red("✗"),
                hand.id,
                style.dim(&format!("{}{efforts} — {why}", hand.resolves_to()))
            ),
        }
    }
    if !roster.hands.is_empty() && !roster.has_model_carrying_hand() {
        println!(
            "  {}",
            style.dim(&format!(
                "no model-carrying hands are configured; {}",
                crate::work::runtime::roster::model_profile_help(None)
            ))
        );
    }
}

fn roster_json(roster: &crate::work::runtime::roster::Roster, config: &StatusConfig) -> Value {
    json!({
        "runner": crate::work::runtime::runner(&config.work),
        "refusal": roster.refusal,
        "hands": roster.hands.iter().map(|hand| json!({
            "id": hand.id,
            "agent": hand.agent,
            "model": hand.model,
            "provider": hand.provider,
            "efforts": hand.efforts,
            "available": hand.available.is_none(),
            "why": hand.available,
        })).collect::<Vec<_>>(),
    })
}

/// One project's rungs, held first and then what is missing with its reason.
fn render_ladder(row: &Diagnosis, style: &Style) {
    println!("{}", style.bold(&row.project));
    let held: Vec<&str> = row.held.iter().map(|rung| rung.name()).collect();
    if held.is_empty() {
        println!("  {}", style.dim("holds nothing"));
    } else {
        println!("  ✓ {}", held.join(", "));
    }
    for (rung, why) in &row.missing {
        println!("  ✗ {:<18} {}", rung.name(), style.dim(why));
    }
    render_deprecated(row, "  ", style);
}

/// Where the checkout still keeps tool configuration under the deprecated
/// name, printed exactly as the probe wrote it (§FS-006-project-interface.12).
/// Both readings print it, because one fact should not read two ways depending
/// on which command printed it.
fn render_deprecated(row: &Diagnosis, indent: &str, style: &Style) {
    for note in &row.deprecated {
        println!("{indent}{} {}", style.dim("·"), style.dim(note));
    }
}

/// Narrating a run: what is being done, as it is done (§FS-010-doctor.3).
///
/// On the error stream, so it narrates without becoming part of the answer —
/// what a program reads is the report on stdout, and a progress line reaching
/// a parser would be ephor writing to its own contract. Silent under `--json`
/// for the same reason, twice over.
struct Narrator {
    quiet: bool,
    style: Style,
}

impl Narrator {
    /// A step being started. It ends without a newline where an answer will
    /// follow on the same line, so a reader watching sees the question before
    /// the answer rather than after it.
    fn starting(&self, what: &str) {
        if self.quiet {
            return;
        }
        eprint!("{} {what} … ", self.style.dim("·"));
        // The line is half-written, and a slow forge is exactly when it has to
        // already be on screen.
        let _ = std::io::Write::flush(&mut std::io::stderr());
    }

    /// How the step just started came out.
    fn done(&self, answer: &str) {
        if self.quiet {
            return;
        }
        eprintln!("{answer}");
    }

    /// A heading between passes.
    fn pass(&self, what: &str) {
        if self.quiet {
            return;
        }
        eprintln!("{}", self.style.dim(what));
    }
}

/// `ephor doctor` — the whole site, then ephor itself (§FS-010-doctor.3).
pub fn doctor(args: &DoctorArgs) -> Result<ExitCode> {
    let style = Style::detect();
    let say = Narrator {
        quiet: args.json,
        style: Style::detect(),
    };
    let mut worst = Health::Well;
    // One document, assembled from both passes and printed once at the end.
    // Each pass used to print its own under `--json`, so `ephor doctor --json`
    // put two JSON objects on standard output and every parser in the world
    // failed on the second one — a machine form nothing can read is not a
    // machine form (§REQ-002-parity.3).
    let mut document = serde_json::Map::new();

    if !args.self_only {
        let (health, half) = site(args, &style, &say)?;
        worst = worst.max(health);
        if let Some(Value::Object(half)) = half {
            document.extend(half);
        }
    }
    if !args.skip_self {
        if !args.self_only && !args.json {
            println!();
        }
        if !args.json {
            println!("{}", style.bold("ephor itself"));
        }
        // The self pass narrates by *being* incremental rather than by
        // describing itself twice: each check prints its own line as it
        // finishes, so the report and the progress are one thing
        // (§FS-010-doctor.3).
        let report = scratch::run(|check| {
            if args.json {
                return;
            }
            match &check.failure {
                None => println!("  ✓ {}", check.name),
                Some(why) => println!("  {} {} — {why}", style.red("✗"), check.name),
            }
        });
        if args.json {
            // Under its own key, because "did ephor's own scratch site pass"
            // and "is this site well" are two questions, and a flat merge would
            // have put a second `passed` beside the site's projects.
            document.insert("self".to_string(), report.to_json());
        }
        if !report.passed() {
            worst = Health::Broken;
        }
    }

    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&Value::Object(document))
                .unwrap_or_else(|_| "null".to_string())
        );
    } else {
        println!();
        println!("{}", summary(worst, &style));
    }
    Ok(worst.code())
}

/// The site pass: refresh every configured source, then read each project's
/// ladder (§FS-010-doctor.3). Refreshed rather than cached, because a cached
/// answer cannot say whether a source still answers.
/// Returns the health it found and, under `--json`, its half of the one
/// document `doctor` prints — never printed here, because two documents on one
/// stream is not JSON at all (§FS-011-command-line.7).
fn site(args: &DoctorArgs, style: &Style, say: &Narrator) -> Result<(Health, Option<Value>)> {
    let config = load_config()?;
    let registry_doc = crate::feed::commands::load_registry_doc()?;
    let projects = selected(&config, args.project.as_deref())?;

    // Ask the world before reading the table: the *observable* rung is about
    // sources answering, and the answer has to be this run's. This is the slow
    // half — it takes as long as the slowest forge — so every project is
    // announced before it is asked and answered when it comes back
    // (§FS-010-doctor.3).
    // §FS-021-monitors.20.2: what was overdue is read before this run's refresh reads it.
    let overdue = monitors::overdue(&registry_doc, &config, &projects);
    say.pass(&format!(
        "asking {} project(s) — every source, this run rather than the cache …",
        projects.len()
    ));
    for project in &projects {
        let Some(project_config) = config.projects.get(project) else {
            continue;
        };
        let slot = monitors::has_slot(&registry_doc, &project_config.monitors, project);
        say.starting(&format!(
            "{project} ({} source(s))",
            project_config.providers.len() + usize::from(slot)
        ));
        // A refresh that could not run at all is the registry being wrong,
        // which the ladder reports per project rather than ending the run.
        let outcome = crate::feed::refresh::refresh_project(
            &registry_doc,
            project,
            project_config,
            &crate::feed::refresh::site_source_names(&config),
            &config.defaults,
            &crate::feed::refresh::Ask::Everything,
        );
        say.done(&match &outcome {
            Ok(outcome) if outcome.failures.is_empty() => {
                format!("{} item(s)", outcome.item_count)
            }
            Ok(outcome) => format!(
                "{} item(s), {} source(s) lost",
                outcome.item_count,
                outcome.failures.len()
            ),
            Err(err) => format!("could not be asked — {err}"),
        });
    }
    let mut shared_refusals = Vec::new();
    if args.project.is_none() && !config.sources.is_empty() {
        say.starting(&format!("the shared sources ({})", config.sources.len()));
        let shared = crate::feed::refresh::refresh_shared(&registry_doc, &config, None, &projects);
        say.done(&match &shared {
            Ok(outcome) if outcome.failures.is_empty() => {
                format!("{} item(s) placed", outcome.item_count)
            }
            Ok(outcome) => format!("{} source(s) lost", outcome.failures.len()),
            Err(err) => format!("could not be asked — {err}"),
        });
        // Retain constructor refusals at site scope even without cached matters
        // (§FS-001-forge-interface.2, §FS-001-forge-interface.6); source counts and
        // project diagnoses continue to describe only their actual slots.
        if let Ok(outcome) = shared {
            shared_refusals = outcome
                .failures
                .into_iter()
                .filter(|failure| {
                    config.sources.iter().any(|source| {
                        source.get("provider").and_then(Value::as_str)
                            == Some(failure.provider.as_str())
                            && crate::feed::providers::command_refusal(source)
                                .is_some_and(|error| error.0 == failure.message)
                    })
                })
                .collect();
        }
    }
    // A work block written over an organization no registry row places a
    // project inside reaches nothing, and is named here in the same words an
    // unknown project id is named in — a binding that reaches nobody is not a
    // shrug. It is named for reaching nobody rather than for bounding nobody,
    // because what is written there may be a ceiling, a root, a list of
    // recipes, or any two of the three. The membership asked is the one the
    // block itself binds through, so an id the registry declares but no project
    // has joined is named too (§FS-005-dispatch.24).
    for organization in
        crate::registry::organizations_over_nobody(&registry_doc, config.organizations.keys())
    {
        say.starting(&format!("{organization} (an organization work block)"));
        say.done(&format!(
            "reaches nobody — Feed config references organization '{organization}' \
             (no registry row places a project in it)."
        ));
    }
    // A source the site lists as private that no shared source and no
    // project's providers name keeps nothing private, because no matter
    // arrives through it — most likely a name spelled unlike the provider's,
    // which leaves the source the person meant as theirs climbing the
    // organization's ladder. Said in the same breath as a block over nobody,
    // and like it the exit code is untouched (§FS-018-private-sources.1).
    for source in unbound_private_sources(&config) {
        say.starting(&format!("work.private.sources: {source}"));
        say.done(
            "binds nothing — no shared source and no project's providers name it, so no \
             matter arrives through it to be kept private.",
        );
    }
    // A row's fallback claim that can place nothing, in the sentence `refresh`
    // prints. News rather than a fault: it moves neither a project's health
    // nor the exit code (§FS-008-attribution.4).
    let mut notes = crate::registry::fallback_claims_over_nothing(&registry_doc, &config);
    notes.extend(overdue);
    notes.extend(monitors::store_note());
    // How many deadlines the reader keeps and where, or the store's own
    // refusal, which stops every reading but not this one (§FS-010-doctor.3).
    notes.push(deadlines::store_note());
    say.pass("reading each project's ladder …");

    let mut rows = Vec::new();
    for project in projects {
        // The cache as the refresh left it, without the reader's deadlines: a
        // ladder needs none of them, and a store that does not read is said
        // above rather than ending the run (§FS-022-deadlines.5.4).
        let feed = crate::feed::cache::read_feed(&project)?;
        rows.push(diagnose(&registry_doc, &config, &project, feed.as_ref()));
    }
    let roster = crate::work::runtime::roster::roster(&config.work, None);

    let mut worst = rows
        .iter()
        .map(Diagnosis::health)
        .max()
        .unwrap_or(Health::Well);
    if !shared_refusals.is_empty() {
        worst = worst.max(Health::Degraded);
    }

    if args.json {
        let mut report = json!({
            "projects": rows.iter().map(Diagnosis::to_json).collect::<Vec<_>>(),
            "roster": roster_json(&roster, &config),
            "notes": notes,
        });
        if !shared_refusals.is_empty() {
            report["shared_sources"] = json!({
                "health": Health::Degraded.label(),
                "silent": shared_refusals.iter().map(|failure| json!({
                    "source": failure.provider,
                    "why": failure.message,
                    "unreachable": failure.unreachable,
                })).collect::<Vec<_>>(),
            });
        }
        return Ok((worst, Some(report)));
    }

    println!("{}", style.bold("The site"));
    if rows.is_empty() {
        println!(
            "  {}",
            style.dim("no project is configured — nothing to watch")
        );
    }
    for row in &rows {
        render_project(row, style);
    }
    if !shared_refusals.is_empty() {
        println!("  {}", style.bold("the shared sources"));
        for failure in &shared_refusals {
            println!(
                "      {} {}: failed — {}",
                style.red("✗"),
                failure.provider,
                failure.message
            );
        }
    }
    for note in &notes {
        println!("  {} {}", style.dim("·"), style.dim(note));
    }
    // Who could be asked to work any of it (§FS-005-dispatch.14). An empty
    // roster is a choice, not a fault: it never moves the exit code, exactly
    // as the workable rung it speaks for does not.
    println!();
    render_roster(&roster, &config, style);
    Ok((worst, None))
}

/// One project's line, and the detail only a reader with a problem wants: a
/// project that is entirely well says so in one line (§FS-010-doctor.3).
/// Each source `work.private.sources` lists that nothing binds: no shared
/// source and no project's providers name it (§FS-018-private-sources.1).
/// The names are provider names, which is what a matter id is keyed by, so a
/// binding is a `provider` that spells it.
fn unbound_private_sources(config: &StatusConfig) -> Vec<&str> {
    let Some(private) = &config.work.private else {
        return Vec::new();
    };
    let bound: std::collections::BTreeSet<&str> = config
        .sources
        .iter()
        .chain(
            config
                .projects
                .values()
                .flat_map(|project| &project.providers),
        )
        .filter_map(|source| source.get("provider").and_then(Value::as_str))
        .collect();
    private
        .sources
        .iter()
        .map(String::as_str)
        .filter(|source| !bound.contains(source))
        .collect()
}

fn render_project(row: &Diagnosis, style: &Style) {
    let health = row.health();
    let mark = match health {
        Health::Well => "✓",
        _ => "✗",
    };
    println!(
        "  {mark} {:<24} {}",
        row.project,
        style.dim(&format!(
            "{}/{} source(s) answering · {}",
            row.answering
                .map(|count| count.to_string())
                .unwrap_or_else(|| "?".to_string()),
            // Nothing was asked yet, so the configuration is the only number
            // there is to show.
            row.asked
                .map(|count| count.to_string())
                .unwrap_or_else(|| row.configured.to_string()),
            row.held
                .iter()
                .map(|rung| rung.name())
                .collect::<Vec<_>>()
                .join(", ")
        ))
    );
    // What did not answer, and whether it is a network to wait out or a
    // configuration to go and fix (§FS-001-forge-interface.6).
    for (name, why, unreachable) in &row.silent {
        let kind = if *unreachable {
            "unreachable"
        } else {
            "failed"
        };
        println!("      {} {name}: {kind} — {why}", style.red("✗"));
    }
    let (faults, choices) = row.faults();
    // What has to be acted on leads, in its own mark.
    for (rung, why) in faults {
        println!("      {} {:<18} {why}", style.red("✗"), rung.name());
    }
    // And what the project simply is not, shown only where something is
    // already wrong — on a well project it is noise, and on a degraded one it
    // is the context for what went wrong.
    if health != Health::Well {
        for (rung, why) in choices {
            println!(
                "      {} {:<18} {}",
                style.dim("·"),
                rung.name(),
                style.dim(why)
            );
        }
    }
    // A deprecated layout is shown however the project reads: it is not a
    // fault, so it is not context for one, and a well project is exactly the
    // one whose reader would otherwise never hear it.
    render_deprecated(row, "      ", style);
}

fn summary(health: Health, style: &Style) -> String {
    match health {
        Health::Well => style.bold("well — everything asked answered"),
        Health::Degraded => style.bold("degraded — see the lines marked ✗ above"),
        Health::Unreachable => style.bold("unreachable — no source could be reached at all"),
        Health::Broken => style.bold("broken — ephor itself failed its own checks"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diagnosis(configured: usize, answering: Option<usize>, missing: Vec<Rung>) -> Diagnosis {
        let asked = answering.map(|_| configured);
        Diagnosis {
            project: "widget".to_string(),
            held: Rung::all()
                .into_iter()
                .filter(|rung| !missing.contains(rung))
                .collect(),
            missing: missing
                .into_iter()
                .map(|rung| (rung, "because".to_string()))
                .collect(),
            silent: Vec::new(),
            answering,
            asked,
            configured,
            world: (configured, answering),
            deprecated: Vec::new(),
        }
    }

    /// Most rungs are choices: a project nobody bound a runtime to is not
    /// broken, it is watched and not worked (§FS-006-project-interface.10).
    #[test]
    fn a_rung_a_project_may_simply_not_have_is_not_a_fault() {
        assert_eq!(diagnosis(2, Some(2), vec![]).health(), Health::Well);
        assert_eq!(
            diagnosis(
                2,
                Some(2),
                vec![
                    Rung::Workable,
                    Rung::Gated,
                    Rung::Tasks,
                    Rung::Checkable,
                    Rung::BranchAddressable,
                    Rung::CheckoutAble,
                ]
            )
            .health(),
            Health::Well
        );
    }

    /// Two are not choices. Nothing watching it, and a registry row naming a
    /// root that is not there — a row nobody updated after a directory moved
    /// is exactly the quiet rot a diagnosis exists to find (§FS-010-doctor).
    #[test]
    fn nothing_watching_it_and_a_root_that_is_gone_are_faults() {
        assert_eq!(
            diagnosis(2, Some(2), vec![Rung::Observable]).health(),
            Health::Degraded
        );
        assert_eq!(
            diagnosis(2, Some(2), vec![Rung::Placed]).health(),
            Health::Degraded
        );
        // And they are the ones a reader is shown first.
        let row = diagnosis(2, Some(2), vec![Rung::Placed, Rung::Workable]);
        let (faults, choices) = row.faults();
        assert_eq!(faults.len(), 1);
        assert_eq!(faults[0].0, Rung::Placed);
        assert_eq!(choices.len(), 1);
        assert_eq!(choices[0].0, Rung::Workable);
    }

    /// Every source silent is its own condition, not a worse degrade: it is
    /// the answer that says "the network, not your configuration"
    /// (§FS-001-forge-interface.6).
    #[test]
    fn nothing_answering_is_unreachable_rather_than_degraded() {
        assert_eq!(diagnosis(2, Some(0), vec![]).health(), Health::Unreachable);
        assert_eq!(diagnosis(2, Some(1), vec![]).health(), Health::Well);
        // A project with no source configured is not unreachable; it simply
        // is not watched, which the ladder says in its own words.
        assert_eq!(
            diagnosis(0, None, vec![Rung::Observable]).health(),
            Health::Degraded
        );
        // §FS-021-monitors.17.5: nor is one whose only source is its monitor
        // slot, answering or not, and the slot answering never spares a
        // project whose every other source is silent.
        let mut monitors_only = diagnosis(1, Some(1), vec![Rung::Observable]);
        monitors_only.world = (0, Some(0));
        assert_eq!(monitors_only.health(), Health::Degraded);
        let mut slot_alone = diagnosis(2, Some(1), vec![]);
        slot_alone.world = (1, Some(0));
        assert_eq!(slot_alone.health(), Health::Unreachable);
    }

    /// A source that failed makes the project degraded even where every rung
    /// holds: the rung speaks for the last refresh and this one just failed.
    #[test]
    fn a_lost_source_is_degraded_however_the_ladder_reads() {
        let mut row = diagnosis(2, Some(1), vec![]);
        row.silent = vec![("mail".to_string(), "no credential".to_string(), false)];
        assert_eq!(row.health(), Health::Degraded);
    }

    /// The codes are the manual's, and the worst one wins
    /// (§FS-010-doctor.5).
    #[test]
    fn the_exit_code_is_the_worst_thing_found() {
        assert!(Health::Broken > Health::Unreachable);
        assert!(Health::Unreachable > Health::Degraded);
        assert!(Health::Degraded > Health::Well);
    }
}
