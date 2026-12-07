//! `ephor status | feed | refresh | mark-read` command implementations.

use std::collections::BTreeSet;
use std::process::ExitCode;

use chrono::Utc;
use serde_json::Value;

use crate::cli::{FailuresArgs, FeedArgs, MarkReadArgs, RefreshArgs, StatusArgs};
use crate::error::{registry_error, EphorError, Result};
use crate::feed::age;
use crate::feed::cache::{self, ProjectFeed};
use crate::feed::config::{load_config, StatusConfig};
use crate::feed::model::ItemKind;
use crate::feed::narrow::{Binding, Narrowing};
use crate::feed::refresh::{refresh_project, site_source_names, Ask};
use crate::feed::render::{self, Style};
use crate::registry;
use crate::scope::Projects;

/// What the registry says, read once per run and remembered for as long as
/// the file has not moved under us.
///
/// Several things want it in one invocation — the session's placements
/// (§AR-004-forest.3) and the dispatcher's own copy among them — and each read
/// is a file, a parse and a whole-document schema validation. Reading it four
/// times to answer one question is four chances to answer from four different
/// registries, which is the drift §AR-009-surfaces.2 puts one session below
/// both surfaces to stop.
///
/// Keyed on where the file is and on *what it says*, never on the path alone
/// and never on when the filesystem thinks it last said it: a command that
/// rewrites the registry and reads it back in the same process gets what it
/// wrote.
///
/// The stamp used to be `(path, mtime, len)`, which cannot keep that promise.
/// A modification time is the filesystem's opinion at whatever resolution it
/// keeps, and two writes of the same length inside one tick share it: measured
/// here, 152 of 200 immediate same-length rewrites came back with an identical
/// `st_mtime_ns`. Nothing in the tree rewrites the registry in-process today,
/// so nothing was wrong — but a guard that states an invariant it does not hold
/// is worse than one that states a weaker one, because the next caller reads
/// the comment rather than the key. The bytes are hashed instead, and parsed
/// from the same read, so the key and the document can never come from two
/// different registries.
pub(crate) fn load_registry_doc() -> Result<Value> {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    use std::sync::Mutex;

    type Stamp = (std::path::PathBuf, u64);
    static SEEN: Mutex<Option<(Stamp, Value)>> = Mutex::new(None);

    let registry_path = crate::paths::default_registry_path();
    // Unreadable is not a cache key: the error below says why, in its own
    // words, every time it is asked.
    let text = std::fs::read_to_string(&registry_path)
        .map_err(|err| registry_error(format!("Cannot read {}: {err}", registry_path.display())))?;
    let stamp: Stamp = {
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        (registry_path.clone(), hasher.finish())
    };
    // A poisoned lock is a panic in another thread while it held nothing but
    // a cache; the answer is still to read the registry.
    if let Ok(seen) = SEEN.lock() {
        if let Some((was, document)) = seen.as_ref() {
            if was == &stamp {
                return Ok(document.clone());
            }
        }
    }
    let schema: Value = serde_json::from_str(registry::EMBEDDED_SCHEMA)
        .map_err(|err| registry_error(format!("Invalid embedded schema: {err}")))?;
    let document = registry::parse_registry(&text, &registry_path, &schema)?;
    if let Ok(mut seen) = SEEN.lock() {
        *seen = Some((stamp, document.clone()));
    }
    Ok(document)
}

pub(crate) fn known_project<'a>(
    config: &'a StatusConfig,
    project: &str,
) -> Result<&'a crate::feed::config::ProjectFeedConfig> {
    config.projects.get(project).ok_or_else(|| {
        registry_error(format!(
            "Project '{project}' has no feed configuration in {} (configured: {}).",
            crate::feed::config::config_path().display(),
            config
                .projects
                .keys()
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ))
    })
}

/// Refresh the selected projects — every source of each, or under `narrow`
/// the one source or capability it names (§FS-011-command-line.9.2).
///
/// `narrow` is the source and the capability as given; it is resolved here,
/// against the selected projects, and every refusal is decided before any
/// data call.
fn refresh_projects(
    config: &StatusConfig,
    projects: &[String],
    quiet: bool,
    narrow: Option<(&str, Option<&'static str>)>,
    branch: Option<Branch<'_>>,
    when: crate::monitors::watch::When,
) -> Result<RefreshTally> {
    let registry_doc = load_registry_doc()?;
    let selected: Vec<&String> = if projects.is_empty() {
        config.projects.keys().collect()
    } else {
        projects.iter().collect()
    };
    let selected = selected
        .into_iter()
        .map(|project| {
            known_project(config, project).map(|project_config| (project, project_config))
        })
        .collect::<Result<Vec<_>>>()?;
    let narrowing = match (narrow, branch) {
        // One branch's pull requests, resolved and refused here, before any
        // data call (§FS-011-command-line.9.2.1).
        (narrow, Some(branch)) => Some(crate::feed::narrow::branch(
            config,
            &selected,
            branch.all,
            narrow.map(|(source, _)| source),
            branch.head,
        )?),
        (Some((source, only)), None) => Some(crate::feed::narrow::resolve(
            config, &selected, source, only,
        )?),
        (None, None) => None,
    };

    // Shared sources are fetched once for the whole site and placed by the
    // engine (§AR-008-pipeline.1). Where one is still declared under a
    // project it keeps working, and says where it belongs now.
    for (project, source) in config.misplaced_shared_sources() {
        eprintln!(
            "note: '{source}' is declared under project '{project}'. It asks nothing about one \
             project, so it belongs in the top-level \"sources\" where ephor places what it \
             finds; the per-project form still works for now."
        );
    }
    // A row's fallback claim that can place nothing is said, never shrugged:
    // news rather than a fault, so it counts towards no exit code
    // (§FS-008-attribution.4).
    let notes = crate::registry::fallback_claims_over_nothing(&registry_doc, config);
    for note in &notes {
        eprintln!("note: {note}");
    }
    let site_sources = site_source_names(config);
    let mut total_failures = 0usize;
    let mut degraded = 0usize;
    let mut refreshed = 0usize;
    // Idle project housekeeping supplies no answer that could mask a failed
    // shared fetch (§FS-001-forge-interface.6.1).
    let mut contributions = crate::feed::refresh::ContributionTally::default();
    let mut per_project: Vec<serde_json::Value> = Vec::new();
    // The projects this run asks, own or through the site: the ones whose
    // cache it stamps (§FS-011-command-line.12).
    let mut asked: Vec<String> = Vec::new();
    for (project, project_config) in selected {
        let ask = match &narrowing {
            None => Ask::Everything,
            Some(narrowing) => match narrowing.binding(project) {
                Binding::Unbound => {
                    // Named, not silently dropped (§FS-011-command-line.9.2).
                    eprintln!(
                        "note: {project}: neither it nor the site binds a source named '{}'; \
                         skipped",
                        narrowing.source
                    );
                    continue;
                }
                // The site's binding is asked once, below, for every project.
                Binding::Site => {
                    asked.push(project.clone());
                    continue;
                }
                Binding::Own => narrowing
                    .ask(project)
                    .expect("a project that binds the source is asked it"),
            },
        };
        let outcome = crate::feed::refresh::refresh_project_when(
            &registry_doc,
            (project, project_config),
            &site_sources,
            &config.defaults,
            &ask,
            when,
        )?;
        if narrowing.is_some() && outcome.asked.is_empty() {
            // None of its blocks declares the capability: nothing was asked.
            continue;
        }
        let mut notes = outcome.notes.clone();
        // Each forge it binds that did not declare filtering by head is
        // named, never asked in its place (§FS-011-command-line.9.2.1).
        if let Some(
            narrowing @ Narrowing {
                head: Some(head), ..
            },
        ) = &narrowing
        {
            notes.extend(narrowing.unasked.iter().map(|source| {
                format!(
                    "'{source}' has not declared `pull_requests_by_head`, so it was not asked \
                     for {head}'s pull requests, their threads and gate"
                )
            }));
        }
        asked.push(project.clone());
        refreshed += 1;
        contributions.add(outcome.contributions);
        // A provider that did not deliver is an error, not a warning: its
        // section of the feed is last-good data or nothing at all, and either
        // reads exactly like "you have no work here".
        for failure in &outcome.failures {
            eprintln!("error: {project}: {}", failure.describe());
        }
        // A source that answered but could not be carried whole is not an
        // error and is not silent either: which matter, which key, and enough
        // of the reason to go and fix the plan (§FS-005-dispatch.8).
        for note in &notes {
            eprintln!("note: {project}: {note}");
        }
        if outcome.contributions.total_failure() {
            total_failures += 1;
        } else if !outcome.failures.is_empty() {
            degraded += 1;
        }
        let mut reading = serde_json::json!({
            "project": project,
            "items": outcome.item_count,
            "lost": outcome.contributions.total_failure(),
            "failures": outcome
                .failures
                .iter()
                .map(|failure| failure.describe())
                .collect::<Vec<_>>(),
            // What a human surface says, `--json` says too
            // (§REQ-002-parity.3).
            "notes": notes,
        });
        // Which histories a narrowed run asked; a plain run prints exactly
        // the fields it printed before (§FS-011-command-line.7).
        if narrowing.is_some() {
            reading["answers"] = serde_json::json!(outcome.asked);
        }
        per_project.push(reading);
        if quiet {
            continue;
        }
        match narrowing
            .as_ref()
            .and_then(|narrowing| narrowing.head.as_ref())
        {
            // Per source asked, what it asked in words, and how many pull
            // requests the branch now holds there (§FS-011-command-line.9.2.1).
            Some(head) => {
                for answer in outcome.asked.iter().filter(|answer| answer.ok) {
                    println!(
                        "{project}: asked {} for {head}'s pull requests, their threads and gate: \
                         {} pull request{}",
                        answer.source,
                        answer.pulls,
                        if answer.pulls == 1 { "" } else { "s" }
                    );
                }
            }
            None => println!("{project}: {} items", outcome.item_count),
        }
    }

    // Probing is fetching, so it happens here, beneath the reading and on the
    // same discipline as every other source (§FS-005-dispatch.29) — never in
    // front of a dispatch, which would put a network call between a reader and
    // a ticket. It asks about the site rather than about a project, so it is
    // asked once for the whole sweep and it cannot fail the refresh: an
    // unbound pool, a verb that exits non-zero, and output that will not parse
    // are all *unknown* with the reason kept beside the pool
    // (§REQ-001-boundary.1).
    // A narrowed run asks only what it names, and no pool
    // (§FS-005-dispatch.29, §FS-011-command-line.9.2).
    if narrowing.is_none() {
        probe_headroom(config, None);
    }

    // After the projects, not before: a per-project refresh writes its whole
    // feed, so a shared source's slot has to be folded in once the file it
    // lands in has been rewritten (§AR-008-pipeline.1). A narrowed run asks
    // the site only where a selected project resolved to its binding, and then
    // only that source.
    let site = match &narrowing {
        None => !config.sources.is_empty(),
        Some(narrowing) => narrowing.asks_the_site(),
    };
    if site {
        let only = narrowing
            .as_ref()
            .map(|narrowing| narrowing.source.as_str());
        let shared = crate::feed::refresh::refresh_shared(&registry_doc, config, only, &asked)?;
        contributions.add(shared.contributions);
        for failure in &shared.failures {
            eprintln!("error: sources: {}", failure.describe());
        }
        // Keep the public project/source-unit summary; the exit
        // independently counts actual contributions
        // (§FS-001-forge-interface.6.1).
        refreshed += 1;
        if shared.contributions.total_failure() {
            total_failures += 1;
        } else if !shared.failures.is_empty() {
            degraded += 1;
        }
        let mut reading = serde_json::json!({
            "project": "sources",
            "items": shared.item_count,
            "lost": shared.contributions.total_failure(),
            "failures": shared
                .failures
                .iter()
                .map(|failure| failure.describe())
                .collect::<Vec<_>>(),
        });
        if narrowing.is_some() {
            reading["answers"] = serde_json::json!(shared.asked);
        }
        per_project.push(reading);
        if !quiet && shared.item_count > 0 {
            println!("sources: {} items placed", shared.item_count);
        }
    }

    Ok(RefreshTally {
        refreshed,
        total_failures,
        degraded,
        contributions,
        projects: per_project,
        notes,
        skipped: narrowing
            .map(|narrowing| narrowing.skipped().into_iter().map(String::from).collect()),
    })
}

/// A refresh narrowed to one branch's pull requests: the head, and whether
/// the run named no project and so selected every configured one
/// (§FS-011-command-line.9.2.1).
#[derive(Clone, Copy)]
struct Branch<'a> {
    head: &'a str,
    all: bool,
}

/// Ask every bound pool what it has left, and keep what it said beside ephor's
/// other state (§FS-005-dispatch.29).
///
/// Nothing here may stop a refresh. A ledger that cannot be read or written is
/// a warning on the error stream and no more: headroom is evidence over a
/// choice somebody else already made, and a machine that refused to fetch a
/// feed because it could not ask about a quota would have the priority exactly
/// backwards.
fn probe_headroom(config: &StatusConfig, fresh_within: Option<chrono::TimeDelta>) {
    if config.work.headroom.is_empty() {
        return;
    }
    let mut ledger = match crate::work::ledger::load() {
        Ok(ledger) => ledger,
        Err(err) => {
            eprintln!("warning: {}: {err}", crate::work::headroom::VERB);
            return;
        }
    };
    let now = Utc::now();
    crate::work::headroom::probe(&config.work, &mut ledger, now, fresh_within);
    // The pools were asked without the lock, because asking is slow and
    // records nothing; what they answered is written into the ledger as it is
    // on disk under the site's ledger lock, so nothing another writer recorded
    // meanwhile is saved over (§FS-005-dispatch.4.1).
    let saved = crate::work::ledger_lock().and_then(|_hold| {
        let mut fresh = crate::work::ledger::load()?;
        for (pool, record) in ledger.pools {
            if record.reported_at == Some(now) {
                fresh.pools.insert(pool, record);
            }
        }
        crate::work::ledger::store(&fresh)
    });
    if let Err(err) = saved {
        eprintln!("warning: {}: {err}", crate::work::headroom::VERB);
    }
}

/// How a whole refresh went, across every selected project.
struct RefreshTally {
    refreshed: usize,
    /// Projects where every provider failed.
    total_failures: usize,
    /// Projects that lost some providers but not all.
    degraded: usize,
    /// Contributions determine exits independently of public project totals
    /// (§FS-001-forge-interface.6.1).
    contributions: crate::feed::refresh::ContributionTally,
    /// Per project: what came back, and what did not. A provider that did not
    /// deliver is reported rather than counted away — its section of the feed
    /// is last-good data or nothing at all, and either reads exactly like "you
    /// have no work here" (§FS-001-forge-interface.6).
    projects: Vec<serde_json::Value>,
    /// What the site's configuration says that no one project's refresh
    /// does: a row's fallback claim that can place nothing
    /// (§FS-008-attribution.4).
    notes: Vec<String>,
    /// Under a narrowed run, the selected projects that bind no source of
    /// that name, where the site binds none either (§FS-011-command-line.9.2).
    skipped: Option<Vec<String>>,
}

/// Refresh when the cache is missing or older than the TTL (unless --cached).
fn ensure_fresh(config: &StatusConfig, project: &str, args: &StatusArgs) -> Result<ProjectFeed> {
    let ttl = args.max_age.unwrap_or(config.defaults.ttl_seconds);
    let bound = age::bound(known_project(config, project)?);
    let cached = cache::load_feed(project)?;

    if args.cached || (age::younger_than(cached.as_ref(), &bound, ttl) && !args.refresh) {
        return cached.ok_or_else(|| {
            EphorError::Command(format!(
                "No cached feed for '{project}'; run `ephor refresh {project}`."
            ))
        });
    }
    refetch(config, project, ttl)
}

/// The same freshening a status reading makes, for a caller with no flags to
/// read: the cached feed where the project's age is younger than `ttl`, and
/// one refresh of this project where it is not (§FS-004-quick-actions.6.1,
/// §FS-011-command-line.12).
///
/// Here rather than at the caller so that the rebase sweep's reading of what a
/// branch is under review by ages on the same terms `ephor status` does — one
/// call per project per sweep, and never one per branch.
pub fn freshened(config: &StatusConfig, project: &str, ttl: u64) -> Result<ProjectFeed> {
    let bound = age::bound(known_project(config, project)?);
    let cached = cache::load_feed(project)?;
    if age::younger_than(cached.as_ref(), &bound, ttl) {
        return cached
            .ok_or_else(|| EphorError::Command(format!("No cached feed for '{project}'.")));
    }
    refetch(config, project, ttl)
}

fn refetch(config: &StatusConfig, project: &str, ttl: u64) -> Result<ProjectFeed> {
    let registry_doc = load_registry_doc()?;
    let project_config = known_project(config, project)?;
    let outcome = refresh_project(
        &registry_doc,
        project,
        project_config,
        &site_source_names(config),
        &config.defaults,
        &Ask::Everything,
    )?;
    for failure in &outcome.failures {
        eprintln!("error: {project}: {}", failure.describe());
    }
    // A reading that refetched because its cache had aged asks the pools on
    // the same terms — the ones that have aged, and no others
    // (§FS-005-dispatch.29). Site-wide rather than per project, which is why
    // the second project of a sweep finds them all still fresh.
    probe_headroom(config, chrono::TimeDelta::try_seconds(ttl as i64));
    cache::load_feed(project)?
        .ok_or_else(|| EphorError::Command(format!("Refresh produced no cache for '{project}'.")))
}

fn check_exit(
    feeds: &[ProjectFeed],
    seen: &cache::Seen,
    check: bool,
    recent_days: u64,
) -> ExitCode {
    if !check {
        return ExitCode::SUCCESS;
    }
    let now = Utc::now();
    // Work that aged out of Recent no longer awaits anyone.
    let pending = feeds.iter().any(|feed| {
        feed.items().any(|item| {
            item.needs_response
                && cache::is_unread(seen, &item)
                && item.is_visible(now, recent_days)
        })
    });
    if pending {
        ExitCode::from(4)
    } else {
        ExitCode::SUCCESS
    }
}

/// `ephor status` — one project's feed, or a row per watched project.
///
/// `scope` is what `--workspace`, `--tag` and `--org` selected: the summary
/// walks the projects it holds rather than every configured one, and a project
/// named beside a selector that excludes it is refused by name
/// (§FS-011-command-line.9).
pub fn status(args: &StatusArgs, scope: &Projects) -> Result<ExitCode> {
    let config = load_config()?;
    let seen = cache::load_seen()?;
    let style = Style::detect();

    let feeds: Vec<ProjectFeed> = match &args.project {
        Some(project) => {
            scope.admit(project)?;
            known_project(&config, project)?;
            vec![ensure_fresh(&config, project, args)?]
        }
        None => {
            let mut feeds = Vec::new();
            for project in scope.over(config.projects.keys())? {
                feeds.push(ensure_fresh(&config, project, args)?);
            }
            feeds
        }
    };

    let recent_days = config.defaults.recent_days;
    // A ceiling that is currently binding is said on the habitual command,
    // because otherwise a paused loop and an idle loop look identical
    // (§FS-015-spend-ceiling.10). Nothing at all when nothing binds, so the
    // answer's presence is the signal — and `--cached` does not suppress it:
    // reading the store is a local file read rather than a fetch.
    let projects: Vec<String> = feeds.iter().map(|feed| feed.project.clone()).collect();
    let paused = crate::work::spend::paused(&config, &projects);
    if args.json {
        let mut reading = serde_json::to_value(&feeds).unwrap_or(Value::Null);
        for row in reading.as_array_mut().into_iter().flatten() {
            let Some(pause) = row
                .get("project")
                .and_then(Value::as_str)
                .and_then(|project| paused.get(project))
            else {
                continue;
            };
            if let (Some(row), Ok(pause)) = (row.as_object_mut(), serde_json::to_value(pause)) {
                row.insert("autorun_paused".to_string(), pause);
            }
        }
        println!("{}", serde_json::to_string_pretty(&reading).unwrap());
        return Ok(check_exit(&feeds, &seen, args.check, recent_days));
    }

    if args.project.is_some() {
        let bound = age::bound(known_project(&config, &feeds[0].project)?);
        let age = age::age(Some(&feeds[0]), &bound);
        render::render_project(&feeds[0], age, &seen, &style, recent_days);
    } else {
        // Summary table across all configured projects.
        let now = Utc::now();
        println!(
            "{:<30}  {:>6}  {:>6}  {:>7}  {:>7}",
            "Project", "Items", "Unread", "Respond", "Failing"
        );
        for feed in &feeds {
            let (project, unread, needs, failing) =
                render::render_summary_row(feed, &seen, recent_days);
            let items = feed
                .items()
                .filter(|item| item.is_visible(now, recent_days))
                .count();
            println!("{project:<30}  {items:>6}  {unread:>6}  {needs:>7}  {failing:>7}");
        }
        // What the providers behind the roster have left, beneath the summary
        // that says what there is to hand to them (§FS-005-dispatch.29).
        //
        // Shown whole or not at all. A site that binds a headroom verb, or one
        // whose own spawn has been refused, is a site with something to report
        // about its pools, and every one of them is then listed — including the
        // unknown ones, with the reason, which is what the degrade rule is for
        // (§REQ-001-boundary.1). A site with neither has had nothing reported
        // about any pool, and this reading is the same reading it always was:
        // the interface grows by addition, and a block of *unknown* under every
        // `status` would be growth nobody asked for
        // (§FS-006-project-interface.11).
        let pools: Vec<crate::work::headroom::Standing> =
            match crate::work::Dispatcher::load(&config) {
                Ok(mut dispatcher) => dispatcher.pools(None),
                Err(_) => Vec::new(),
            };
        let reported = !config.work.headroom.is_empty()
            || pools
                .iter()
                .any(|pool| pool.remaining.is_some() || pool.refused_until.is_some());
        if reported {
            crate::doctor::render_pools(&pools, &style);
        }
    }
    // The pause itself, and nothing beside it: the totals and the coverage
    // stay in `burn`, which is the spend reading (§FS-015-spend-ceiling.10).
    for line in crate::work::spend::lines(&paused) {
        println!("{line}");
    }
    Ok(check_exit(&feeds, &seen, args.check, recent_days))
}

/// `ephor feed` — the flat stream across the watched projects
/// (§FS-011-command-line.9 for what `scope` narrows it to).
pub fn feed(args: &FeedArgs, scope: &Projects) -> Result<ExitCode> {
    // Passive corruption is named without dropping other recovery rows
    // (§FS-005-dispatch.13, §FS-011-command-line.4).
    for diagnostic in crate::replies::Store::recovery().diagnostics {
        eprintln!("error: {diagnostic}");
    }
    let config = load_config()?;
    let seen = cache::load_seen()?;
    let style = Style::detect();
    let kind_filter = match &args.kind {
        Some(kind) => Some(ItemKind::parse(kind).ok_or_else(|| {
            registry_error(format!(
                "Unknown kind '{kind}' (pr|ci|issue|task|message|status)."
            ))
        })?),
        None => None,
    };

    let mut feeds = Vec::new();
    let mut past_ttl = Vec::new();
    if args.unattributed {
        // The bucket is part of the store rather than a log line
        // (§AR-008-pipeline.2): what nothing claimed is still something
        // somebody is waiting on.
        if let Some(feed) = cache::load_feed(crate::feed::refresh::UNATTRIBUTED)? {
            feeds.push(feed);
        }
    } else {
        let selected: Vec<&String> = if args.project.is_empty() {
            scope.over(config.projects.keys())?
        } else {
            for project in &args.project {
                scope.admit(project)?;
            }
            args.project.iter().collect()
        };
        let ttl = config.defaults.ttl_seconds;
        for project in selected {
            let bound = age::bound(known_project(&config, project)?);
            let cached = cache::load_feed(project)?;
            // The cache `status` would refetch is named, by status's own rule (§FS-011-command-line.12).
            if !age::younger_than(cached.as_ref(), &bound, ttl) {
                past_ttl.push(past_its_ttl(
                    project,
                    age::age(cached.as_ref(), &bound),
                    ttl,
                ));
            }
            if let Some(feed) = cached {
                feeds.push(feed);
            }
        }
    }

    let now = Utc::now();
    let recent_days = config.defaults.recent_days;
    let mut lines: Vec<(chrono::DateTime<Utc>, String, Value)> = Vec::new();
    for feed in &feeds {
        for item in feed.items() {
            if let Some(kind) = kind_filter {
                if item.kind != kind {
                    continue;
                }
            }
            if args.unread && !cache::is_unread(&seen, &item) {
                continue;
            }
            if !item.is_visible(now, recent_days) {
                continue;
            }
            lines.push((
                item.updated_at,
                render::render_item_line(&item, feed, &seen, &style, true, now),
                serde_json::to_value(&item).unwrap(),
            ));
        }
    }
    // Saved sends are addressable even when their source omitted the row;
    // they are local recovery facts, not synthetic provider reports
    // (§FS-005-dispatch.13, §FS-011-command-line.4).
    for row in crate::replies::Store::recovery().rows {
        let selected = if args.unattributed {
            row.project.is_empty()
        } else {
            !row.project.is_empty()
                && scope.admit(&row.project).is_ok()
                && (args.project.is_empty() || args.project.contains(&row.project))
        };
        if selected
            && kind_filter.is_none_or(|kind| kind == row.kind)
            && !feeds
                .iter()
                .flat_map(ProjectFeed::items)
                .any(|item| item.id == row.id)
        {
            lines.push((
                row.updated_at,
                format!("{} {} [saved reply]", row.id, row.title),
                serde_json::to_value(&row).unwrap(),
            ));
        }
    }
    lines.sort_by(|a, b| b.0.cmp(&a.0));

    if args.json {
        let items: Vec<&Value> = lines.iter().map(|(_, _, value)| value).collect();
        println!("{}", serde_json::to_string_pretty(&items).unwrap());
    } else if lines.is_empty() {
        println!("No feed items. Run `ephor refresh` or adjust filters.");
    } else {
        for (_, line, _) in &lines {
            println!("{line}");
        }
    }
    // After the rows, so a long feed does not scroll them away, and never on
    // standard output, so neither form changes (§FS-011-command-line.12).
    for notice in &past_ttl {
        eprintln!("note: {notice}");
    }
    // A branch history whose last asking failed says so on its source's
    // error line until it answers again or is dropped; it does not make the
    // source read failed (§FS-001-forge-interface.6.1.1).
    for feed in &feeds {
        for (name, slot) in &feed.providers {
            if slot.heads.iter().any(|head| head.history.error.is_some()) {
                if let Some(line) = slot.error_line() {
                    eprintln!("error: {}: {name}: {line}", feed.project);
                }
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// What `feed` says of a project whose cache `status` would refetch: how long
/// ago it was fetched — its age, the oldest asking of its own histories — and
/// the TTL it is past, or that it was never fetched, and the command that
/// cures either (§FS-011-command-line.12).
fn past_its_ttl(project: &str, age: Option<chrono::DateTime<Utc>>, ttl: u64) -> String {
    let Some(fetched) = age else {
        return format!("{project} never fetched; run `ephor refresh {project}`");
    };
    // The age as `status` heads the same cache; "just now" is reachable only
    // under a TTL shorter than a minute.
    let ago = match render::age(Utc::now(), fetched).as_str() {
        "now" => "just now".to_string(),
        age => format!("{age} ago"),
    };
    format!(
        "{project} fetched {ago}, past its {} TTL; run `ephor refresh {project}`",
        render::span(ttl as i64)
    )
}

/// Exit codes: 3 when nothing could be fetched at all, 4 when some providers
/// were lost and others survived. A partial refresh had been reported as
/// success, which is how a forge stayed uninstalled without anyone noticing —
/// the timer that runs this saw exit 0 every time.
pub fn refresh(args: &RefreshArgs, scope: &Projects) -> Result<ExitCode> {
    let config = load_config()?;
    // The compatible positional spelling and the repeatable named spelling
    // are one direct-project set. Keep positional inputs first and preserve
    // each spelling's order, so existing callers keep their output order while
    // a repeated name never runs its providers twice (§FS-011-command-line.9).
    let mut seen = BTreeSet::new();
    let mut projects = Vec::with_capacity(args.projects.len() + args.project.len());
    for project in args.projects.iter().chain(&args.project) {
        if seen.insert(project.as_str()) {
            projects.push(project.clone());
        }
    }
    // The selectors narrow which projects are fetched and nothing else: the
    // shared sources are fetched once for the whole site and placed by the
    // engine (§AR-008-pipeline.1), so the configuration they are placed
    // against stays the whole one — a scoped fetch must not file another
    // project's conversation under what nothing claimed
    // (§FS-011-command-line.9).
    let selected = scope.narrow(&projects, config.projects.keys())?;
    // Below the projects, one source or one of its capabilities; the flags
    // on their own are refused before anything is read
    // (§FS-011-command-line.9.2).
    crate::feed::narrow::branch_flags(
        args.branch.as_deref(),
        args.only.as_deref(),
        args.monitors_now,
    )?;
    let only = crate::feed::narrow::only(args.source.as_deref(), args.only.as_deref())?;
    // Refusal 7: a narrowed run reads no monitor, so none to read now.
    if args.monitors_now && args.source.is_some() {
        return Err(crate::error::registry_error(
            "`--monitors-now` reads every monitor of a plain refresh, and a refresh narrowed by \
             `--source` or `--only` reads none; drop one or the other."
                .to_string(),
        ));
    }
    let when = match args.monitors_now {
        true => crate::monitors::watch::When::Now,
        false => crate::monitors::watch::When::Due,
    };
    let narrow = args.source.as_deref().map(|source| (source, only));
    // Under `--json` the per-project lines would land on standard output
    // beside the reading (§FS-011-command-line.7), so they are withheld and
    // the whole tally is printed at the end instead.
    let branch = args.branch.as_deref().map(|head| Branch {
        head,
        all: selected.is_empty(),
    });
    let tally = refresh_projects(
        &config,
        &selected,
        args.quiet || args.json,
        narrow,
        branch,
        when,
    )?;
    if args.json {
        let mut reading = serde_json::json!({
            "refreshed": tally.refreshed,
            "degraded": tally.degraded,
            "lost": tally.total_failures,
            "projects": tally.projects,
            // What the prose says on the error stream, said here too
            // (§REQ-002-parity.3).
            "notes": tally.notes,
        });
        if let Some(skipped) = &tally.skipped {
            reading["skipped"] = serde_json::json!(skipped);
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&reading).unwrap_or_else(|_| "null".to_string())
        );
    }
    // Even an empty answer counts; an idle project or retained last-good
    // slot does not (§FS-001-forge-interface.6.1).
    if tally.contributions.total_failure() {
        return Ok(ExitCode::from(3));
    }
    if tally.contributions.failed > 0 {
        return Ok(ExitCode::from(4));
    }
    Ok(ExitCode::SUCCESS)
}

/// `ephor failures` — what went wrong under one red gate, a pull request's or
/// a watched branch's (§FS-004-quick-actions.4, §FS-011-command-line.6).
///
/// The pull request is looked up in the cached feed rather than rebuilt from
/// the arguments: the cached item is the one carrying the gate the reader is
/// asking about, and answering for a pull request that is not in their feed
/// would be answering a different question than the one the row asked.
/// The provider that reported one pull request, the matter itself, and the
/// context to ask in. Both questions a reader asks of a gate — what failed
/// (§FS-004-quick-actions.4) and run it again (§FS-004-quick-actions.9) — take
/// the same four coordinates and resolve them the same way, so they resolve
/// them here: the source that produced the item is the one asked, wherever it
/// is bound (§FS-001-forge-interface.9), the matter comes out of ephor's own
/// cache rather than a fresh fetch, and the source's own timeout is the
/// ceiling, because both of these are its slow calls.
/// The fourth coordinate of a gate (§FS-011-command-line.6): a pull request's
/// number, or a watched branch, which has none.
enum Fourth<'a> {
    Number(&'a str),
    Branch(&'a str),
}

fn about_the_gate(
    config: &StatusConfig,
    project: &str,
    source: &str,
    repo: &str,
    fourth: Fourth,
) -> Result<(
    Box<dyn crate::feed::provider::Provider>,
    crate::feed::model::Item,
    crate::feed::provider::ProviderContext,
)> {
    // The bucket binds no source of its own, and a matter in it names no
    // project, so a menu entry run on one passes an empty `$EPHOR_PROJECT`.
    // Its own name means it too, unless the site configures a project of that
    // name. Any other home is a project the site configures, whose own entries
    // come before the site's (§FS-001-forge-interface.9).
    let bucket = match project {
        "" => true,
        crate::feed::refresh::UNATTRIBUTED => !config.projects.contains_key(project),
        _ => false,
    };
    let (project, own) = if bucket {
        (crate::feed::refresh::UNATTRIBUTED, Vec::new())
    } else {
        (project, known_project(config, project)?.providers.clone())
    };
    let sources = crate::feed::providers::Sources {
        project: project.to_string(),
        own,
        site: config.sources.clone(),
    };
    let (block, told) = sources.find(source).ok_or_else(|| {
        registry_error(format!(
            "Neither '{project}' nor the site has a source named '{source}'."
        ))
    })?;

    let feed = cache::load_feed(project)?.ok_or_else(|| {
        registry_error(format!(
            "No cached feed for '{project}' — run `ephor refresh {project}` first."
        ))
    })?;
    let item = feed
        .items()
        .find(|item| {
            item.source == source
                && item.repo().as_deref() == Some(repo)
                && match fourth {
                    Fourth::Number(number) => item.number().as_deref() == Some(number),
                    Fourth::Branch(branch) => item.watched_branch().as_deref() == Some(branch),
                }
        })
        .ok_or_else(|| {
            let named = match fourth {
                Fourth::Number(number) => format!("{repo}#{number}"),
                Fourth::Branch(branch) => format!("{repo}@{branch}"),
            };
            registry_error(format!(
                "{named} is not in {project}'s cached feed from '{source}'."
            ))
        })?;

    let provider = crate::feed::providers::build_provider(block)
        .map_err(|err| EphorError::Command(err.to_string()))?;
    // A site source is told no project here, as it is on a fetch.
    let mut ctx = match told {
        "" => crate::feed::refresh::site_context(&config.defaults),
        _ => {
            let registry_doc = load_registry_doc()?;
            crate::feed::refresh::build_context(&registry_doc, project, &config.defaults)?
        }
    };
    // The source's own ceiling, not the refresh default: the block that set a
    // longer timeout for its fetches meant it for these too.
    if let Some(timeout) = crate::feed::refresh::provider_timeout(block) {
        ctx.timeout = timeout;
    }
    Ok((provider, item, ctx))
}

/// A feed id whose row names neither a pull request nor a watched branch.
fn unnamed(id: &str) -> EphorError {
    registry_error(format!(
        "'{id}' does not name a repository and a number or a branch, so its gate cannot be asked about."
    ))
}

/// The four coordinates a quick action passes, or the feed id a reader has
/// (§FS-011-command-line.6). One resolution for both, so the two spellings
/// cannot answer about different pull requests.
fn named_gate(
    config: &StatusConfig,
    item: &Option<String>,
    project: &Option<String>,
    source: &Option<String>,
    repo: &Option<String>,
    number: &Option<String>,
    branch: &Option<String>,
) -> Result<(
    Box<dyn crate::feed::provider::Provider>,
    crate::feed::model::Item,
    crate::feed::provider::ProviderContext,
)> {
    if let Some(id) = item {
        // The bucket is searched too: a site source's matter nothing claimed
        // is still that source's to answer (§FS-001-forge-interface.9).
        let (project, found) = config
            .projects
            .keys()
            .map(String::as_str)
            .chain(std::iter::once(crate::feed::refresh::UNATTRIBUTED))
            .filter_map(|project| {
                let feed = cache::load_feed(project).ok()??;
                let item = feed.items().find(|item| &item.id == id)?;
                Some((project.to_string(), item))
            })
            .next()
            .ok_or_else(|| {
                registry_error(format!(
                    "'{id}' is not in any cached feed — `ephor feed --kind pr` lists what is."
                ))
            })?;
        let Some(repo) = found.repo() else {
            return Err(unnamed(id));
        };
        // A watched branch is named by its mark, never by digits its name
        // happens to end in (§FS-007-matters.1).
        let (branch, number) = (found.watched_branch(), found.number());
        let fourth = match (&branch, &number) {
            (Some(branch), _) => Fourth::Branch(branch),
            (None, Some(number)) => Fourth::Number(number),
            (None, None) => return Err(unnamed(id)),
        };
        return about_the_gate(config, &project, &found.source, &repo, fourth);
    }
    let missing = || {
        registry_error(
            "Name the gate: --item ID, or --project, --source, --repo and --number \
             (or --branch for a watched branch)."
                .to_string(),
        )
    };
    let fourth = match (number, branch) {
        (Some(number), _) => Fourth::Number(number),
        (None, Some(branch)) => Fourth::Branch(branch),
        (None, None) => return Err(missing()),
    };
    about_the_gate(
        config,
        project.as_deref().ok_or_else(missing)?,
        source.as_deref().ok_or_else(missing)?,
        repo.as_deref().ok_or_else(missing)?,
        fourth,
    )
}

pub fn failures(args: &FailuresArgs) -> Result<ExitCode> {
    let config = load_config()?;
    let (provider, item, ctx) = named_gate(
        &config,
        &args.item,
        &args.project,
        &args.source,
        &args.repo,
        &args.number,
        &args.branch,
    )?;
    let gate = crate::feed::gate::Gate::of(&item);
    let found = provider
        .failures(&ctx, &item)
        .map_err(|err| EphorError::Command(err.to_string()))?;
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "item": item.id,
                "title": item.title,
                "url": item.url,
                "gate": gate,
                "failures": found,
            }))
            .unwrap_or_else(|_| "null".to_string())
        );
        return Ok(ExitCode::SUCCESS);
    }
    let style = Style::detect();
    println!("{}\n", style.bold(&item.title));
    if let Some(gate) = &gate {
        render::render_gate_blockers(gate, &style);
    }
    render::render_failures(found, gate.as_ref(), &style);
    Ok(ExitCode::SUCCESS)
}

/// `ephor restart` (§FS-004-quick-actions.9): ask one pull request's or watched
/// branch's gate to run again, at the scope stated (§FS-011-command-line.6).
///
/// The same shape `failures` has, and for the same reason: the coordinates
/// come from ephor's own cached feed, the source that reported the item is the
/// one asked, and the provider decides how its forge re-runs a gate. What it
/// answers is printed rather than summarised away — a gate is minutes from
/// saying anything itself, so "asked 12 runs" and "asked nothing" are the
/// difference between a restart that happened and one that did not.
pub fn restart(args: &crate::cli::RestartArgs) -> Result<ExitCode> {
    let scope = crate::feed::gate::Scope::parse(&args.scope).ok_or_else(|| {
        registry_error(format!(
            "Unknown scope '{}': expected 'failed' or 'all'.",
            args.scope
        ))
    })?;
    let config = load_config()?;
    let (provider, item, ctx) = named_gate(
        &config,
        &args.item,
        &args.project,
        &args.source,
        &args.repo,
        &args.number,
        &args.branch,
    )?;
    // Neutral about how much that is: on a forge with per-job reruns it is the
    // failed jobs, and on one that starts its gate as a whole it is everything
    // downstream of them (§FS-006-project-interface.6). The row in the
    // interface says which; this says what was asked for.
    let asked = match scope {
        crate::feed::gate::Scope::Failed => "what is not green",
        crate::feed::gate::Scope::All => "the whole gate",
    };
    let style = Style::detect();
    if !args.json {
        println!("{}\n", style.bold(&item.title));
        println!("restarting {asked} on {}", item.id);
    }
    let restarted = provider
        .restart(&ctx, &item, scope)
        .map_err(|err| EphorError::Command(err.to_string()))?;
    // What it answered, printed rather than summarised away — a gate is
    // minutes from saying anything itself, so "asked 12 runs" and "asked
    // nothing" are the difference between a restart that happened and one
    // that did not.
    if args.json {
        let mut reading = serde_json::json!({
            "item": item.id,
            "title": item.title,
            "scope": scope.name(),
            // The fact a loop reads: whether anything at all was asked to run
            // again. A forge that counted zero asked nothing; one that counted
            // any asked; and one that took the whole-gate start without
            // counting *did* ask, which is why `None` is not zero here
            // (§FS-001-forge-interface.1). The prose phrase this used to carry
            // said what `scope` already says and did not match the published
            // shape, so a program validating the reading rejected every
            // restart ephor has ever printed.
            "asked": restarted.asked != Some(0),
            "says": restarted.says(),
            "skipped": restarted.skipped,
        });
        if let Some(reading) = reading.as_object_mut() {
            // Absent rather than null where the forge does not count: reporting
            // it as a number would read as a restart that found nothing to do,
            // which is the one thing this answer may not be confused with.
            if let Some(count) = restarted.asked {
                reading.insert("asked_count".to_string(), serde_json::json!(count));
            }
            if let Some(note) = &restarted.note {
                reading.insert("note".to_string(), serde_json::json!(note));
            }
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&reading).unwrap_or_else(|_| "null".to_string())
        );
        return Ok(ExitCode::SUCCESS);
    }
    println!("\n{}", restarted.says());
    for skipped in &restarted.skipped {
        println!("· {skipped}");
    }
    Ok(ExitCode::SUCCESS)
}

/// `ephor mark-read` — what has been read, per version rather than per item
/// (§FS-007-matters.5).
///
/// The sweep across every watched project is `mark-read`'s own `--all`, after
/// the verb, rather than the global one it used to read: that flag says which
/// *branch entries* a managed-workspace verb walks, and one flag meaning two
/// things is exactly what a caller cannot tell from the output
/// (§FS-011-command-line.9). The project selectors narrow the sweep like
/// every other project selection.
pub fn mark_read(args: &MarkReadArgs, scope: &Projects) -> Result<ExitCode> {
    let config = load_config()?;
    let mut seen = cache::load_seen()?;
    let kind_filter = match &args.kind {
        Some(kind) => Some(ItemKind::parse(kind).ok_or_else(|| {
            registry_error(format!(
                "Unknown kind '{kind}' (pr|ci|issue|task|message|status)."
            ))
        })?),
        None => None,
    };

    let selected: Vec<String> = match (&args.project, args.all) {
        (Some(project), _) => {
            scope.admit(project)?;
            vec![project.clone()]
        }
        (None, true) => scope
            .over(config.projects.keys())?
            .into_iter()
            .cloned()
            .collect(),
        (None, false) if args.id.is_some() => scope
            .over(config.projects.keys())?
            .into_iter()
            .cloned()
            .collect(),
        (None, false) => {
            return Err(registry_error(
                "mark-read needs a project, --all, or --id.".to_string(),
            ))
        }
    };

    let mut marked = 0usize;
    let mut live_ids: std::collections::HashSet<String> = std::collections::HashSet::new();
    // A missing matter needs a complete reading before its mark can go
    // (§AR-006-matters.4), judged from bindings by the age's shared reading.
    let mut unknown = false;
    for project in &selected {
        let bound = age::bound(known_project(&config, project)?);
        let cached = cache::load_feed(project)?;
        unknown |= age::own(cached.as_ref(), &bound)
            .iter()
            .any(|history| !history.answered());
        let Some(feed) = cached else {
            continue;
        };
        let prints: std::collections::HashMap<String, cache::Mark> = feed
            .matters()
            .iter()
            .map(|matter| (matter.key.as_str().to_string(), cache::Mark::of(matter)))
            .collect();
        // A report a branch history hides is not gone: the declared history
        // still reports it, so only a whole reading deletes its mark
        // (§FS-001-forge-interface.6.1.1).
        live_ids.extend(
            feed.hidden()
                .iter()
                .map(|matter| matter.key.as_str().to_string()),
        );
        for item in feed.items() {
            live_ids.insert(item.id.clone());
            if let Some(id) = &args.id {
                if &item.id != id {
                    continue;
                }
            }
            if let Some(kind) = kind_filter {
                if item.kind != kind {
                    continue;
                }
            }
            // What the matter looked like when it was read, so that when it
            // comes back the row can say what moved (§FS-007-matters.5).
            seen.insert(
                item.id.clone(),
                prints
                    .get(&item.id)
                    .cloned()
                    .unwrap_or_else(|| cache::Mark::at(item.updated_at)),
            );
            marked += 1;
        }
    }

    // Prune seen entries for items that no longer exist in any cached feed.
    // Only where the sweep really covered every watched project: a run
    // narrowed by `--org` read some of the feeds, and pruning from those
    // would forget that another organization's items were ever read
    // (§FS-011-command-line.9). And only where every one of their own
    // histories answered completely: a newly declared unanswered history
    // cannot establish absence (§AR-006-matters.4).
    if args.id.is_none()
        && kind_filter.is_none()
        && config.projects.len() == selected.len()
        && !unknown
    {
        seen.retain(|id, _| live_ids.contains(id));
    }

    cache::store_seen(&seen)?;
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "marked": marked,
                "projects": selected,
            }))
            .unwrap_or_else(|_| "null".to_string())
        );
        return Ok(ExitCode::SUCCESS);
    }
    println!("Marked {marked} items as read.");
    Ok(ExitCode::SUCCESS)
}
