//! `ephor work` — hand items to the runtime, and see what came of it
//! (§FS-005-dispatch).
//!
//! The interactive path dispatches one item the reader is looking at. This is
//! the other one: every item in a project at once, and the sweep that reopens
//! work whose item has moved (§FS-005-dispatch.5) — which is what a timer
//! runs.

use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

use chrono::{DateTime, Utc};

use crate::cli::{WorkArgs, WorkCommand};
use crate::error::{registry_error, EphorError, Result};
use crate::feed::cache;
use crate::feed::config::{load_config, StatusConfig};
use crate::feed::model::{Item, ItemKind};
use crate::feed::render::Style;
use crate::scope::Projects;
use crate::seams::summons::{self, Outcome as SummonsOutcome};
use crate::work::hold::Hold;
use crate::work::ledger::Entry;
use crate::work::runtime;

use crate::work::{Dispatcher, Outcome};

mod human_gate;

/// `scope` is what the project selectors left (§FS-011-command-line.9). The
/// four verbs that read a set of projects take it as the `--project`
/// restriction they already knew how to apply, so the scope is felt where each
/// one picks its projects rather than in a helper beside them; the rest were
/// refused before this was called and are handed the whole site.
///
/// `act` is the other axis (§FS-011-command-line.10). The gate is decided here
/// rather than inside each verb because this is the one place that knows both
/// halves of the width: the projects the selectors and `--project` left, and
/// the watch list an empty answer still means.
pub fn work(args: &WorkArgs, scope: &Projects, act: crate::scope::Act) -> Result<ExitCode> {
    let config = load_config()?;
    let watched = || config.projects.keys();
    match args
        .command
        .as_ref()
        .unwrap_or(&WorkCommand::List(crate::cli::WorkListArgs::default()))
    {
        WorkCommand::List(list) => {
            let projects = scope.narrow(&list.project, watched())?;
            list_work(&config, list, &projects)
        }
        WorkCommand::Offers(offers) => work_offers(&config, offers),
        WorkCommand::Review(review) => human_gate::review(&config, review),
        WorkCommand::Transition(transition) => human_gate::transition(&config, transition),
        WorkCommand::Gate(gate) => match &gate.command {
            crate::cli::WorkGateCommand::Answer(answer) => human_gate::answer(&config, answer),
        },
        WorkCommand::Dispatch(dispatch) => {
            let projects = scope.narrow(&dispatch.project, watched())?;
            let gate = gate(
                &config,
                "work dispatch",
                &projects,
                dispatch.item.is_some(),
                act,
            );
            dispatch_work(&config, dispatch, &projects, &gate)
        }
        WorkCommand::Ask(ask) => ask_work(&config, ask),
        WorkCommand::Sync(sync) => {
            let projects = scope.narrow(&sync.project, watched())?;
            let gate = gate(&config, "work sync", &projects, false, act);
            sync_work(&config, sync, &projects, &gate)
        }
        WorkCommand::Cancel(cancel) => cancel_work(&config, cancel),
        WorkCommand::Retire(retire) => super::retire::command(&config, retire),
        WorkCommand::Run(run) => {
            let projects = scope.narrow(&run.project, watched())?;
            // `--item` narrows to one matter only where the verb honours it. The
            // `--due` sweep ignores it and walks every project, so treating it as
            // one matter there let a wide sweep run unheld and write the ledger.
            // §FS-011-command-line.10
            let one_matter = run.item.is_some() && !run.due;
            let gate = gate(&config, "work run", &projects, one_matter, act);
            run_work(&config, run, &projects, &gate)
        }
        WorkCommand::Workflows(workflows) => list_workflows(&config, workflows),
        WorkCommand::Lay(lay) => lay_workflow(&config, lay),
        WorkCommand::Process(process) => {
            let projects = scope.narrow(&process.project, watched())?;
            let gate = gate(
                &config,
                "work process",
                &projects,
                process.item.is_some(),
                act,
            );
            crate::commands::process(&config, process, &projects, &gate)
        }
        WorkCommand::Dismiss(dismiss) => crate::commands::dismiss(&config, dismiss),
        WorkCommand::Forget(forget) => forget_work(&config, forget),
        WorkCommand::States(states) => work_states(&config, states),
    }
}

/// The gate for one of the three sweeps that write (§FS-011-command-line.10).
///
/// The width is the **resolved** project set: what `--project` and the
/// selectors left, where an empty answer still means every watched project —
/// which is why a bare sweep at a site watching four projects is a sweep over
/// four. `one_matter` is `--item`, and it names a matter rather than a sweep,
/// so it is one however wide the site is.
fn gate(
    config: &StatusConfig,
    verb: &str,
    projects: &[String],
    one_matter: bool,
    act: crate::scope::Act,
) -> crate::scope::Gate {
    if one_matter {
        return crate::scope::Gate::acting();
    }
    let width = match projects.is_empty() {
        true => config.projects.len(),
        false => projects.len(),
    };
    act.over(verb, width)
}

/// `ephor work states` — the site's state machine, or with `--project` the
/// one that project's new work roots get (§FS-011-command-line.7,
/// §FS-005-dispatch.6).
///
/// The machine is resolved by [`crate::work::StatesAnswer`], the same order a
/// new root is installed from, so what is printed is byte for byte what ephor
/// would install. Under `--json` it says *which* machine as well as what is in
/// it, and for whom: a program reading a YAML document on standard output
/// could not tell the one ephor ships from one this site or one project
/// configured. The document rides in a field rather than being the whole
/// output because it is not JSON and never will be — the machine is the
/// runtime's language, not ephor's (§REQ-001-boundary.1).
fn work_states(config: &StatusConfig, args: &crate::cli::WorkStatesArgs) -> Result<ExitCode> {
    if let Some(project) = &args.project {
        known_project(config, project)?;
    }
    let answer = crate::work::StatesAnswer::resolve(
        &config.work,
        config
            .projects
            .iter()
            .map(|(id, project)| (id.as_str(), &project.work)),
        args.project.as_deref(),
    )?;
    let machine = &answer.machine;
    if args.json {
        let overrides: Vec<serde_json::Value> = answer
            .overrides
            .iter()
            .map(|over| {
                serde_json::json!({
                    "project": over.project,
                    "path": over.path.display().to_string(),
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "project": machine.project,
                "tier": machine.tier.as_str(),
                "source": machine.source(),
                "path": machine.path.as_ref().map(|path| path.display().to_string()),
                "states": machine.text,
                "overrides": overrides,
            }))
            .unwrap_or_else(|_| "null".to_string())
        );
        return Ok(ExitCode::SUCCESS);
    }
    // Standard output is the machine and nothing else, because it is what a
    // reader redirects into a root's states.yaml; who overrides it goes to the
    // error stream, once (§FS-011-command-line.7).
    if machine.project.is_none() && !answer.overrides.is_empty() {
        let named: Vec<String> = answer
            .overrides
            .iter()
            .map(|over| {
                format!(
                    "{} (`{}`)",
                    over.project,
                    crate::work::states_command(Some(&over.project))
                )
            })
            .collect();
        let sets = match named.len() {
            1 => "sets its",
            _ => "set their",
        };
        eprintln!(
            "note: this is not the machine every project's new work roots get: {} {sets} own",
            named.join(", ")
        );
    }
    print!("{}", machine.text);
    Ok(ExitCode::SUCCESS)
}

/// Refuse a `--project` the site has never heard of — neither registered nor
/// configured — naming it (§FS-011-command-line.7). A registered project with
/// no work block is known: it gets the site's machine, as its root would.
fn known_project(config: &StatusConfig, project: &str) -> Result<()> {
    if config.projects.contains_key(project) {
        return Ok(());
    }
    let registered = crate::feed::commands::load_registry_doc()
        .map(|registry| {
            crate::registry::array_field(&registry, "projects")
                .iter()
                .any(|entry| crate::registry::id_of(entry) == project)
        })
        .unwrap_or(false);
    match registered {
        true => Ok(()),
        false => Err(registry_error(format!(
            "Unknown project '{project}': it is neither in the registry nor under `projects` \
             in the site configuration, so it has no state machine to print."
        ))),
    }
}

/// The gate's own facts, folded into a sweep's reading
/// (§FS-011-command-line.10).
///
/// A gated report answers a program the way every other outcome does: the same
/// document the dry run always printed, with the gate named in it. Absent
/// where nothing was held, because a fact that is not there is absent rather
/// than `false` (§REQ-002-parity.4) — a caller who never reached the gate
/// reads exactly the reading they read before.
fn gated(mut reading: serde_json::Value, gate: &crate::scope::Gate) -> serde_json::Value {
    if let (Some(object), Some(says)) = (reading.as_object_mut(), gate.says()) {
        object.insert("gated".to_string(), serde_json::json!(true));
        object.insert("says".to_string(), serde_json::json!(says));
    }
    reading
}

/// One row with every absent fact left out rather than spelled `null`.
///
/// The published shapes say what these fields *are* — a state is a string, a
/// verdict is a sentence — and a fact that is not there is absent, which is
/// what the API's own views say with `skip_serializing_if` (§REQ-002-parity.4).
/// `serde_json`'s macro turns a `None` into a `null` typed as neither, so a row
/// built by hand has to say it by hand.
fn stated(mut row: serde_json::Value) -> serde_json::Value {
    if let Some(object) = row.as_object_mut() {
        object.retain(|_, value| !value.is_null());
    }
    row
}

/// Every item in the cached feed of the selected projects, with the project's
/// name. Dispatch reads the cache rather than fetching: what it hands over is
/// what the reader was last shown, and a refresh in the middle of a sweep
/// would dispatch work about items nobody has seen.
fn selected_items(config: &StatusConfig, projects: &[String]) -> Result<Vec<Item>> {
    let selected: Vec<&String> = if projects.is_empty() {
        config.projects.keys().collect()
    } else {
        for project in projects {
            if !config.projects.contains_key(project) {
                return Err(registry_error(format!(
                    "Project '{project}' has no feed configuration."
                )));
            }
        }
        projects.iter().collect()
    };
    let now = Utc::now();
    let mut items = Vec::new();
    for project in selected {
        let Some(feed) = cache::load_feed(project)? else {
            continue;
        };
        for item in feed.items() {
            if item.is_visible(now, config.defaults.recent_days) {
                items.push(item.clone());
            }
        }
    }
    items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(items)
}

fn list_work(
    config: &StatusConfig,
    args: &crate::cli::WorkListArgs,
    projects: &[String],
) -> Result<ExitCode> {
    let dispatcher = Dispatcher::load(config)?;
    let style = Style::detect();
    // The items are only needed to say whether an entry has gone stale; work
    // whose item has left the feed is still work, and still listed.
    let items: BTreeMap<String, Item> = selected_items(config, projects)?
        .into_iter()
        .map(|item| (item.id.clone(), item))
        .collect();

    let entries: Vec<(&String, &Entry)> = dispatcher
        .ledger
        .entries
        .iter()
        .filter(|(_, entry)| projects.is_empty() || projects.contains(&entry.project))
        .collect();

    if args.json {
        let rows: Vec<serde_json::Value> = entries
            .iter()
            .map(|(id, entry)| {
                let status = dispatcher.status_of(entry, items.get(*id));
                stated(serde_json::json!({
                    "item": id,
                    "project": entry.project,
                    "title": entry.title,
                    "url": entry.url,
                    "plan": entry.plan,
                    "root": entry.root,
                    "checkout": entry.checkout(),
                    "branch": entry.branch,
                    // Additive multi-root placement detail; the singular
                    // fields above remain the latest placement
                    // (§FS-005-dispatch.4, §REQ-002-parity.4).
                    "plans": status.plans.iter().map(|plan| stated(serde_json::json!({
                        "plan": plan.path,
                        "plan_id": plan.plan_id,
                        "root": plan.root,
                        "checkout": plan.checkout,
                        "branch": plan.branch,
                    }))).collect::<Vec<_>>(),
                    "missing": status.missing,
                    // Where retired work went (§FS-005-dispatch.4); absent
                    // where nothing was retired.
                    "retired": (!status.retired.is_empty()).then(|| status.retired.iter().map(|retired| stated(serde_json::json!({
                        "plan": retired.from,
                        "to": retired.to,
                        "archive": retired.archive,
                        "record": retired.record,
                        "archive_missing": retired.archive_missing,
                    }))).collect::<Vec<_>>()),
                    "stale": status.stale(),
                    "changes": status.changes,
                    "tickets": status.tickets.iter().map(|ticket| stated(serde_json::json!({
                        "id": ticket.id,
                        "recipe": ticket.recipe,
                        "state": ticket.state,
                        "finished": ticket.finished,
                        "cancelled": ticket.cancelled,
                        // Open and being worked on right now are different
                        // facts, here as on the row (§FS-005-dispatch.23).
                        "running": ticket.running,
                        "queued": ticket.queued,
                        "verdict": ticket.verdict,
                        // The files a finished blocked outcome left, absent
                        // for every other ticket (§FS-005-dispatch.23).
                        "outcome_files": (!ticket.outcome_files.is_empty())
                            .then_some(&ticket.outcome_files),
                    }))).collect::<Vec<_>>(),
                    // The plans workflows laid down beside this matter's own
                    // (§FS-005-dispatch.19). They carry no ticket inside the
                    // matter's plan, so without this the ledger's record of
                    // them would be readable nowhere. A retired one says when
                    // it was retired, so a program reading this list alone
                    // does not take it for work still laid in its root
                    // (§FS-005-dispatch.36.5, §REQ-002-parity.4).
                    "workflows": entry.dispatches.iter().filter_map(|dispatch| {
                        dispatch.plan.as_ref().map(|plan| stated(serde_json::json!({
                            "plan": plan,
                            "entry": dispatch.recipe,
                            "at": dispatch.at,
                            "root": dispatch.root.as_ref().unwrap_or(&entry.root),
                            "checkout": dispatch.checkout.clone().unwrap_or_else(|| entry.checkout()),
                            "branch": dispatch.branch(entry),
                            "retired_at": dispatch.retired_at,
                        })))
                    }).collect::<Vec<_>>(),
                }))
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&rows).unwrap());
        return Ok(ExitCode::SUCCESS);
    }

    if entries.is_empty() {
        println!("No work dispatched. `ephor work dispatch --dry-run` shows what would be.");
        return Ok(ExitCode::SUCCESS);
    }

    let width = entries
        .iter()
        .map(|(_, entry)| entry.project.len())
        .max()
        .unwrap_or(0);
    for (id, entry) in entries {
        let status = dispatcher.status_of(entry, items.get(id));
        if args.open && status.open_tickets() == 0 && !status.stale() {
            continue;
        }
        println!(
            "{:<width$}  {}  {}",
            entry.project,
            status.badge(64),
            style.dim(&title(&entry.title)),
        );
        // Where the work finished blocked, the reason is one open away: the
        // first readable file of that outcome (§FS-005-dispatch.23).
        if status.open_tickets() == 0 {
            if let Some(path) = status.tickets.last().and_then(|last| last.outcome_file()) {
                println!(
                    "{:<width$}  {}",
                    "",
                    style.dim(&format!("{}  (why it is blocked)", path.display()))
                );
            }
        }
        // The plans ephor wrote itself, where there are any to name. What a
        // workflow laid is named below with the entry that laid it, so that
        // the widened reading (§FS-005-dispatch.35) adds nothing to this row
        // and no plan is printed on two lines.
        let own: Vec<_> = status.plans.iter().filter(|p| p.laid.is_none()).collect();
        if !own.is_empty() {
            for plan in own {
                println!(
                    "{:<width$}  {}",
                    "",
                    style.dim(&plan.path.display().to_string())
                );
            }
        } else if crate::work::retired::entry_placement_stands(entry) && entry.plan.is_file() {
            // An entry that is nothing but workflows never had a plan of its
            // own (§FS-005-dispatch.19), and printing a path to a file ephor
            // never wrote reads as a loss — which is why a missing laid plan
            // is said by the badge and not by naming the file it is not. Nor
            // is the path of a placement a retirement took: a file there now
            // is not this matter's work (§FS-005-dispatch.4).
            println!(
                "{:<width$}  {}",
                "",
                style.dim(&entry.plan.display().to_string())
            );
        }
        // What a workflow laid down beside it, each its own plan
        // (§FS-005-dispatch.19) — named by the file on disk, so the row is
        // something a reader can open, and by the record's own name where
        // nobody could read it (§FS-005-dispatch.35).
        for dispatch in crate::work::retired::standing(entry).filter(|d| d.is_workflow()) {
            let name = dispatch.plan.as_deref().unwrap_or_default();
            let root = dispatch.root.as_ref().unwrap_or(&entry.root);
            let said = status
                .plans
                .iter()
                .find(|plan| plan.laid.as_deref() == Some(name) && &plan.root == root)
                .map(|plan| plan.path.display().to_string())
                .unwrap_or_else(|| name.to_string());
            println!(
                "{:<width$}  {}",
                "",
                style.dim(&format!("{said}  ({})", dispatch.recipe))
            );
        }
        // Where retired work went, beside work that is not; where it is all
        // there is, the badge already said it (§FS-005-dispatch.4).
        if !status.only_retired() {
            for retired in status.retired_once() {
                println!("{:<width$}  {}", "", style.dim(&retired.said()));
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// `ephor work offers` — one matter's work screen, without the screen
/// (§FS-011-command-line.5).
fn work_offers(config: &StatusConfig, args: &crate::cli::WorkOffersArgs) -> Result<ExitCode> {
    let mut session = crate::api::Session::open(config)?;
    let item = session.item(&args.item).ok_or_else(|| {
        registry_error(format!(
            "'{}' is not in any cached feed — `ephor feed` lists what is.",
            args.item
        ))
    })?;
    let mut view = session.work_of(&item);
    // Finished tickets are folded away by default, exactly as the work screen
    // folds them: they are history, and the plan holds the whole of it
    // (§FS-005-dispatch.18).
    if !args.all {
        if let Some(status) = &mut view.status {
            status
                .tickets
                .retain(|ticket| !ticket.finished && !ticket.cancelled);
        }
    }
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&view).unwrap_or_else(|_| "null".to_string())
        );
        return Ok(ExitCode::SUCCESS);
    }
    let style = Style::detect();
    println!("{}\n", style.bold(&view.title));
    if let Some(status) = &view.status {
        // The plans the reading placed, said as the work screen says them
        // (§FS-005-dispatch.35.1): the entry's own path is not one of them for
        // a matter a workflow laid, and naming it here pointed at a file ephor
        // never wrote while the plan that holds the work went unnamed. Read
        // from the facts `--json` carries, `unread` among them, so the prose
        // says nothing a program cannot (§REQ-002-parity.3).
        let heading = crate::work::plan_heading(
            &status.plan,
            status.plans.iter().map(|plan| plan.plan.as_path()),
            status.missing,
            status.unread > 0,
            crate::work::retired::one_per_archive(
                &status.retired,
                |retired| &retired.archive,
                |retired| retired.archive_missing,
            )
            .into_iter()
            .map(|retired| retired.said.clone())
            .collect(),
            status.retired.iter().any(|retired| retired.archive_missing),
        );
        for plan in &heading.plans {
            let mark = plan
                .mark()
                .map(|mark| format!(" {mark}"))
                .unwrap_or_default();
            println!("  {}{mark}", style.dim(&plan.path.display().to_string()));
        }
        if let Some(note) = heading.note {
            println!("  {note}");
        }
        for retired in &heading.retired {
            println!("  {retired}");
        }
        if status.stale {
            println!("  it has moved since: {}", status.changes.join("; "));
        }
        for ticket in &status.tickets {
            println!(
                "  {} [{}]  {}{}",
                ticket.id,
                ticket.state.as_deref().unwrap_or("?"),
                ticket.recipe,
                // Said as the row says it (§FS-005-dispatch.23).
                match ticket.outcome_files.is_empty() {
                    false => format!(" — finished blocked"),
                    true => ticket
                        .verdict
                        .as_ref()
                        .map(|verdict| format!(" — {verdict}"))
                        .unwrap_or_default(),
                }
            );
        }
        println!();
    }
    println!("{}", style.bold("what could be asked for"));
    // An empty list has two causes and they are different answers: nothing
    // selected this matter, or nothing could be asked at all. Saying the second
    // as the first is the absence §REQ-001-boundary.1 forbids.
    match (&view.unavailable, view.offers.is_empty()) {
        (Some(unavailable), _) => println!("  nothing could be offered: {unavailable}"),
        (None, true) => {
            println!("  nothing matches this matter — `ephor work ask` asks in your own words")
        }
        (None, false) => {}
    }
    for offer in &view.offers {
        println!("  {} {} {}", offer.id, offer.icon, offer.description);
        if let Some(hand) = &offer.hand {
            println!("      → {hand}");
        }
        if let Some(refusal) = &offer.refusal {
            println!("      {refusal}");
        }
    }
    // Recipes considered and refused, in the same words the JSON's `excluded`
    // carries (§FS-005-dispatch.27, §REQ-002-parity.3): a reading that says
    // only "nothing matches" cannot tell a matter nothing is configured for
    // from one a recipe was refused about.
    for exclusion in &view.excluded {
        println!("  {} — refused: {}", exclusion.recipe, exclusion.reason);
    }
    for job in &view.jobs {
        println!("\n{} {}", style.bold("ephor ran"), job.says);
    }
    if let Some(refusal) = &view.refusal {
        println!("\nnothing here runs: {refusal}");
    }
    Ok(ExitCode::SUCCESS)
}

fn title(text: &str) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.chars().count() <= 72 {
        return one_line;
    }
    one_line.chars().take(71).collect::<String>() + "…"
}

fn kind_filter(kind: &Option<String>) -> Result<Option<ItemKind>> {
    match kind {
        Some(kind) => Ok(Some(ItemKind::parse(kind).ok_or_else(|| {
            registry_error(format!(
                "Unknown kind '{kind}' (pr|ci|issue|task|message|status)."
            ))
        })?)),
        None => Ok(None),
    }
}

/// Reorders `items` by the ranking file this dispatch is bound to — the one
/// `--ranking` names, or else the one configured, and unchanged where neither
/// names one (§FS-005-dispatch.26). What the file said, or why it could not
/// be used, and every id it named that matched nothing, are said once each
/// the way every other fact this sweep learns is (§FS-006-project-interface.9)
/// — in prose and in `--json` alike, since both read `dispatcher.notes()`.
/// `asked` is the ordering one invocation named for itself, where the verb has
/// a flag for it; the configured ranking answers otherwise. Read by both
/// sweeps, because an unattended one bounded by a recipe's own limit
/// (§FS-005-dispatch.32.4) is exactly where the order decides which matters get
/// opened at all.
fn order_by_ranking(
    dispatcher: &mut Dispatcher,
    config: &StatusConfig,
    asked: Option<&str>,
    items: Vec<Item>,
) -> Vec<Item> {
    let Some(path) = asked
        .map(str::to_string)
        .or_else(|| config.work.ranking.clone())
    else {
        return items;
    };
    let reading = crate::work::ranking::read(&crate::paths::resolve_path(&path));
    dispatcher.note_once(&reading.says());
    let (ordered, unmatched) =
        crate::work::ranking::order(items, &reading.order, |item| item.id.as_str());
    for id in unmatched {
        dispatcher.note_once(&format!(
            "ranking names '{id}', which matches no item in the feed — skipped"
        ));
    }
    ordered
}

fn dispatch_work(
    config: &StatusConfig,
    args: &crate::cli::WorkDispatchArgs,
    projects: &[String],
    gate: &crate::scope::Gate,
) -> Result<ExitCode> {
    // A held sweep is this verb's own dry run and not a second rendering of
    // it (§FS-011-command-line.10): a dry run already resolves everything and
    // writes nothing (§FS-005-dispatch.26), which is exactly the report the
    // gate owes the reader.
    let dry_run = args.dry_run || gate.holds();
    let mut dispatcher = Dispatcher::load(config)?;
    let items = selected_items(config, projects)?;
    let items = order_by_ranking(&mut dispatcher, config, args.ranking.as_deref(), items);
    // Everything from here to the save is judged against the ledger as it is
    // on disk, under the site's ledger lock, so a dispatch overlapping this one
    // sees its record rather than opening the same ticket again; the slow
    // reads above record nothing (§FS-005-dispatch.4.1). A dry run writes
    // nothing and holds nothing.
    let hold = match dry_run {
        true => None,
        false => Some(dispatcher.hold_ledger()?),
    };
    let kind = kind_filter(&args.kind)?;
    // Who does it, for this dispatch alone — the first of the seven steps
    // (§FS-005-dispatch.14), in the same grammar the tables write. Parsed
    // before the sweep, so a pick that is not one refuses before anything is
    // written.
    let picked = args
        .hand
        .as_deref()
        .map(crate::work::recipe::HandList::parse)
        .transpose()
        .map_err(EphorError::Command)?;
    let style = Style::detect();

    let now = Utc::now();
    let mut opened = 0usize;
    let mut refused = 0usize;
    // Plans a workflow entry that asked to run itself laid down, where no
    // recipe covered the matter (§FS-005-dispatch.28). Counted apart from
    // the tickets because a plan of its own is not a ticket
    // (§FS-005-dispatch.3) — and counted against `--limit` beside them,
    // because both are the sweep handing work over (§FS-005-dispatch.26).
    let mut laid = 0usize;
    // What each item came to, kept as it goes so the machine form is the same
    // sweep the prose describes (§FS-011-command-line.7).
    let mut landed: Vec<serde_json::Value> = Vec::new();
    // Items whose deterministic opening move finished, so there was nothing to
    // dispatch (§FS-005-dispatch.12).
    let mut settled = 0usize;
    let mut asked_for_one = false;
    // Which self-sweeping recipes this walk covered (§FS-005-dispatch.32).
    let mut swept: std::collections::BTreeSet<String> = Default::default();
    for item in &items {
        // The bound is on what actually gets dispatched — opened, or
        // would-open under `--dry-run` — never on what a filter or an
        // already-open ticket steps over (§FS-005-dispatch.26). `--item`
        // names one matter, not the sweep the bound bounds, so it is exempt
        // exactly as `--updated-within` already is below.
        if args.limit.is_some_and(|limit| opened + laid >= limit) && args.item.is_none() {
            break;
        }
        if let Some(id) = &args.item {
            if &item.id != id {
                continue;
            }
            asked_for_one = true;
        }
        if let Some(kind) = kind {
            if item.kind != kind {
                continue;
            }
        }
        // A sweep over everything reaches back years; work about a change
        // nobody has touched since is work nobody asked for.
        if let Some(days) = args.updated_within {
            if (now - item.updated_at).num_days() >= days && args.item.is_none() {
                continue;
            }
        }
        // The ordinary sweep silently withholds work whose prerequisite is
        // still open. Naming that one matter is a question, so answer it with
        // the relationship that refused the hand-off (§FS-005-dispatch.1).
        if let Some(reason) = item.blocking_reason() {
            if asked_for_one {
                let says = format!(
                    "{} is {reason}; finish those prerequisite tickets before handing it over",
                    item.id
                );
                refused += 1;
                landed.push(serde_json::json!({
                    "item": item.id,
                    "title": item.title,
                    "outcome": "refused",
                    "says": says,
                }));
                if !args.json {
                    eprintln!("note: {says}");
                }
            }
            continue;
        }
        let offers = dispatcher.offers(item);
        let recipe = match &args.recipe {
            Some(wanted) => offers.iter().find(|recipe| &recipe.id == wanted).cloned(),
            // The first that matches: recipes are offered in priority order,
            // and one item wants one piece of work.
            None => offers.first().cloned(),
        };
        // A retired dispatch is not work already handed over: a matter whose
        // every dispatch was retired is handed over again (§FS-005-dispatch.5).
        let has_work = dispatcher
            .ledger
            .entries
            .get(&item.id)
            .is_some_and(|entry| {
                entry.dispatches.is_empty()
                    || crate::work::retired::standing(entry).next().is_some()
            });
        let Some(recipe) = recipe else {
            // A recipe named for the one matter asked about and not among its
            // offers is refused out loud: a row in the reading and the same
            // sentence in prose, naming what kept them apart
            // (§FS-005-dispatch.27.1, §FS-011-command-line.7). A sweep naming a
            // recipe passes over each matter it does not apply to, as it always has.
            if let Some(wanted) = args.recipe.as_deref().filter(|_| asked_for_one) {
                let says = dispatcher.why_not_offered(item, wanted);
                refused += 1;
                landed.push(serde_json::json!({
                    "item": item.id,
                    "title": item.title,
                    "recipe": wanted,
                    "outcome": "refused",
                    "says": says,
                }));
                if !args.json {
                    eprintln!("note: {says}");
                }
                continue;
            }
            // No recipe covers this matter. A workflow entry that asked to
            // run itself lays its plan down instead — and only where nothing
            // is under way about the matter already, because a second plan
            // about one matter is `ephor work lay`'s to be asked for
            // (§FS-005-dispatch.28). Naming a recipe asked for that recipe
            // and not for this.
            if args.recipe.is_none() && !has_work {
                lay_autorun(
                    &mut dispatcher,
                    item,
                    picked.as_ref(),
                    args,
                    dry_run,
                    &style,
                    &mut laid,
                    &mut refused,
                    &mut landed,
                )?;
            }
            continue;
        };
        // A sweep leaves work already under way alone — `sync` is what reopens
        // it. Naming a recipe is a different request: it asks for that work,
        // and only the same recipe twice over is the accident worth stopping.
        let already = dispatcher
            .ledger
            .entries
            .get(&item.id)
            .map(|entry| {
                crate::work::retired::standing(entry).any(|dispatch| dispatch.recipe == recipe.id)
            })
            .unwrap_or(false);
        if !args.again && (already || (has_work && args.recipe.is_none())) {
            if asked_for_one {
                // The same fact in both forms, never one of them
                // (§REQ-002-parity.3): the prose says it and the reading
                // carries a row for it, so a script that asked about one
                // matter learns *why* nothing was opened rather than only
                // that nothing was.
                let says = format!(
                    "{} already has work — `--again` adds another ticket, `sync` reopens it \
                     when the item has moved",
                    item.id
                );
                match args.json {
                    // Under `--json` standard output is the reading's alone
                    // (§FS-011-command-line.7), as it is for every other line
                    // this sweep prints.
                    true => landed.push(serde_json::json!({
                        "item": item.id,
                        "title": item.title,
                        "recipe": recipe.id,
                        "outcome": "has-work",
                        "says": says,
                    })),
                    false => println!("{says}"),
                }
            }
            continue;
        }
        // A sweep the reader typed marks the clock too: this opens what a
        // self-sweeping recipe would have opened, so a record that ignored it
        // would send the timer to look again at a queue a person had just
        // emptied by hand (§FS-005-dispatch.32).
        if recipe.dispatch.is_some() {
            swept.insert(crate::work::sweeps::key(&item.project, &recipe.id));
        }
        // A dispatch that names no item is a sweep whoever typed it, and no
        // sweep writes work about a private matter: naming it is the person's
        // move (§FS-018-private-sources.3).
        if let Some(hold) = dispatcher.swept_past(item).filter(|_| args.item.is_none()) {
            landed.push(passed_over(
                item,
                ("recipe", &recipe.id),
                &hold,
                args.json,
                &style,
            ));
            continue;
        }
        match dispatcher.dispatch(item, &recipe, picked.as_ref(), dry_run) {
            // A deterministic opening move that finished is not a ticket
            // (§FS-005-dispatch.12) — it is reported as what it was, and
            // nothing was handed over.
            Ok(outcome @ Outcome::Settled { .. }) => {
                settled += 1;
                landed.push(serde_json::json!({
                    "item": item.id,
                    "title": item.title,
                    "recipe": recipe.id,
                    "outcome": "settled",
                    "says": outcome.describe(),
                }));
                if !args.json {
                    println!(
                        "{}\n  {}",
                        title(&item.title),
                        style.dim(&outcome.describe())
                    );
                }
            }
            Ok(outcome) => {
                opened += 1;
                let ticket = match &outcome {
                    Outcome::Opened { ticket, .. } | Outcome::Reopened { ticket, .. } => {
                        Some(ticket.clone())
                    }
                    _ => None,
                };
                landed.push(serde_json::json!({
                    "item": item.id,
                    "title": item.title,
                    "recipe": recipe.id,
                    "outcome": if dry_run { "would-open" } else { "opened" },
                    "ticket": ticket,
                    "plan": match &outcome {
                        Outcome::Opened { plan, .. }
                        | Outcome::Reopened { plan, .. }
                        | Outcome::Laid { plan, .. } => Some(plan),
                        _ => None,
                    },
                    "says": outcome.describe(),
                }));
                if !args.json {
                    println!(
                        "{} {}\n  {}",
                        if dry_run { "would open" } else { "opened" },
                        title(&item.title),
                        style.dim(&outcome.describe())
                    );
                }
            }
            Err(err) => {
                refused += 1;
                landed.push(serde_json::json!({
                    "item": item.id,
                    "title": item.title,
                    "recipe": recipe.id,
                    "outcome": "refused",
                    "says": err.to_string(),
                }));
                eprintln!("note: {}: {err}", item.id);
            }
        }
    }

    if !dry_run && (opened > 0 || laid > 0 || settled > 0) {
        dispatcher.save()?;
        if !swept.is_empty() {
            let mut sweeps = crate::work::sweeps::load();
            for key in &swept {
                sweeps.swept.insert(key.clone(), now);
            }
            crate::work::sweeps::store(&sweeps)?;
        }
        // Saved, so let go: the sweep below takes the same lock
        // (§FS-005-dispatch.4.1).
        drop(hold);
        // Work that needs nobody to start it gets its run in the same breath
        // as the ticket (§FS-005-dispatch.24). The sweep decides what that
        // is, so this starts nothing where nothing asked for it and nothing
        // in a checkout a run already holds.
        // A person typed this, so a full budget is said and the run starts:
        // the cap is the human's leash on the machine, not on the human
        // (§FS-015-spend-ceiling.6).
        started(
            &mut dispatcher,
            projects,
            &args.runner_args,
            args.json,
            crate::work::spend::Budget::Warns,
        )?;
    }
    // What the reader should know about who got the work: a hand nobody could
    // be named to, a pair ephor cannot check, an agent with no model of its
    // own (§FS-006-project-interface.9). Said once, after the sweep, because a
    // sweep resolves the same table over and over.
    if !args.json {
        for note in dispatcher.notes() {
            println!("note: {}", style.dim(note));
        }
    }
    if args.item.is_some() && !asked_for_one {
        return Err(EphorError::Command(format!(
            "{} is not in any cached feed — run `ephor refresh` first.",
            args.item.as_deref().unwrap_or("")
        )));
    }
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&gated(
                serde_json::json!({
                    "opened": opened,
                    "laid": laid,
                    "settled": settled,
                    "refused": refused,
                    "dry_run": dry_run,
                    "items": landed,
                    "notes": dispatcher.notes(),
                }),
                gate
            ))
            .unwrap_or_else(|_| "null".to_string())
        );
        if asked_for_one && opened == 0 && settled == 0 && laid == 0 {
            return Ok(ExitCode::from(1));
        }
        return Ok(ExitCode::SUCCESS);
    }
    println!(
        "\n{opened} ticket(s){}{}{}{}",
        if dry_run {
            " would be opened"
        } else {
            " opened"
        },
        if laid > 0 {
            format!(
                ", {laid} plan(s) {}",
                match dry_run {
                    true => "would be laid down",
                    false => "laid down",
                }
            )
        } else {
            String::new()
        },
        if settled > 0 {
            format!(", {settled} item(s) finished without one")
        } else {
            String::new()
        },
        if refused > 0 {
            format!(", {refused} item(s) could not be (see above)")
        } else {
            String::new()
        }
    );
    // And why, where the width is the reason (§FS-011-command-line.10): the
    // sentence names `--act`, so a reader who meant to hand the work over has
    // the word that does it rather than only the news that nothing happened.
    if let Some(says) = gate.says() {
        println!("{says}");
    }
    // Asking for exactly one item and being refused is a failure; a sweep that
    // steps over what it cannot reach is not. An item the deterministic move
    // finished is not a refusal — it is the work being over
    // (§FS-005-dispatch.12) — and a workflow laid down about it is the work
    // being handed over (§FS-005-dispatch.28).
    if asked_for_one && opened == 0 && settled == 0 && laid == 0 {
        return Ok(ExitCode::from(1));
    }
    Ok(ExitCode::SUCCESS)
}

/// Lay the first workflow entry that both applies to this matter and asked to
/// run itself, where one does (§FS-005-dispatch.28).
///
/// Reported exactly as a dispatch is: what landed in prose and in the
/// reading's rows alike, and a refusal — an input nobody answered, a hand a
/// narrowing will not permit, a branch that is not checked out — named with
/// nothing written and the sweep going on to the next matter
/// (§FS-005-dispatch.19, §REQ-002-parity.3).
#[allow(clippy::too_many_arguments)]
fn lay_autorun(
    dispatcher: &mut Dispatcher,
    item: &Item,
    picked: Option<&crate::work::recipe::HandList>,
    args: &crate::cli::WorkDispatchArgs,
    // The sweep's own answer, gate included: the report a held sweep prints
    // is a dry run, and a laying is written or not written with everything
    // else it would have done (§FS-011-command-line.10).
    dry_run: bool,
    style: &Style,
    laid: &mut usize,
    refused: &mut usize,
    landed: &mut Vec<serde_json::Value>,
) -> Result<()> {
    let Some(entry) = dispatcher
        .workflow_offers(item)?
        .into_iter()
        .find(|entry| entry.workflow.as_ref().is_some_and(|ask| ask.autorun))
    else {
        return Ok(());
    };
    // The same pass-over a recipe gets, for the same sweep
    // (§FS-018-private-sources.3).
    if let Some(hold) = dispatcher.swept_past(item).filter(|_| args.item.is_none()) {
        landed.push(passed_over(
            item,
            ("entry", &entry.id),
            &hold,
            args.json,
            style,
        ));
        return Ok(());
    }
    match laying_for(dispatcher, item, &entry, picked, dry_run) {
        Ok(landing) => {
            *laid += 1;
            landed.push(serde_json::json!({
                "item": item.id,
                "title": item.title,
                "entry": entry.id,
                "workflow": landing.workflow,
                "outcome": if dry_run { "would-lay" } else { "laid" },
                "plan": landing.plan,
                "says": landing.says,
            }));
            if !args.json {
                println!(
                    "{} {}\n  {}",
                    if dry_run { "would lay" } else { "laid" },
                    title(&item.title),
                    style.dim(&landing.says)
                );
            }
        }
        Err(err) => {
            *refused += 1;
            landed.push(serde_json::json!({
                "item": item.id,
                "title": item.title,
                "entry": entry.id,
                "outcome": "refused",
                "says": err.to_string(),
            }));
            eprintln!("note: {}: {err}", item.id);
        }
    }
    Ok(())
}

/// What one laying came to, in the words both forms of the reading use.
struct Landing {
    workflow: String,
    plan: std::path::PathBuf,
    says: String,
}

/// Resolve one entry about one matter, and write it unless this is a dry run
/// (§FS-005-dispatch.28). A dry run resolves everything — every input, the
/// hand, the workspace — and writes nothing at all, which is what
/// [§FS-005-dispatch.26](crate) promises of a sweep asked what it would do:
/// the files a real laying puts beside the plan are a real laying's.
fn laying_for(
    dispatcher: &mut Dispatcher,
    item: &Item,
    entry: &crate::feed::config::ActionConfig,
    picked: Option<&crate::work::recipe::HandList>,
    dry_run: bool,
) -> Result<Landing> {
    let laying = dispatcher.laying(item, entry, &BTreeMap::new(), picked)?;
    let workflow = laying.workflow.id.clone();
    let plan = laying.root().join(&laying.plan_id);
    if dry_run {
        if let Some(why) = laying.refusal() {
            return Err(EphorError::Command(why));
        }
        return Ok(Landing {
            says: format!(
                "would lay {workflow} down as {} in {}",
                laying.plan_id,
                laying.root().display()
            ),
            workflow,
            plan,
        });
    }
    let done = dispatcher.lay(item, &laying, false)?;
    Ok(Landing {
        says: done.outcome.describe(),
        workflow,
        plan,
    })
}

/// `ephor work ask` — one item, whatever the reader wants done to it
/// (§FS-005-dispatch.10).
fn ask_work(config: &StatusConfig, args: &crate::cli::WorkAskArgs) -> Result<ExitCode> {
    let mut dispatcher = Dispatcher::load(config)?;
    let item = selected_items(config, &[])?
        .into_iter()
        .find(|item| item.id == args.item)
        .ok_or_else(|| {
            EphorError::Command(format!(
                "{} is not in any cached feed — run `ephor refresh` first.",
                args.item
            ))
        })?;

    // Typed as arguments, or piped in — which is how an ask composed in an
    // editor arrives, and those are the ones worth writing at length.
    let words = if args.words.is_empty() {
        let mut piped = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut piped)
            .map_err(|err| EphorError::Command(format!("Cannot read the ask: {err}")))?;
        piped
    } else {
        args.words.join(" ")
    };

    // Judged and saved against the ledger as it is on disk, under the site's
    // ledger lock (§FS-005-dispatch.4.1).
    let hold = match args.dry_run {
        true => None,
        false => Some(dispatcher.hold_ledger()?),
    };
    let outcome = dispatcher.ask(&item, &words, args.state.as_deref(), args.dry_run)?;
    if !args.dry_run {
        dispatcher.save()?;
    }
    drop(hold);
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "item": item.id,
                "title": item.title,
                "dry_run": args.dry_run,
                "says": outcome.describe(),
                "notes": dispatcher.notes(),
            }))
            .unwrap_or_else(|_| "null".to_string())
        );
        return Ok(ExitCode::SUCCESS);
    }
    let style = Style::detect();
    println!(
        "{} {}\n  {}",
        if args.dry_run { "would ask" } else { "asked" },
        title(&item.title),
        style.dim(&outcome.describe())
    );
    // Who got it, where that is worth saying (§FS-006-project-interface.9).
    for note in dispatcher.notes() {
        println!("note: {}", style.dim(note));
    }
    Ok(ExitCode::SUCCESS)
}

/// `ephor work workflows` — what the runtime offers, and what each one takes
/// (§FS-005-dispatch.19). A reading: nothing is written, and where no runtime
/// is bound the answer is that rung's own sentence rather than an empty list
/// pretending there are none.
fn list_workflows(config: &StatusConfig, args: &crate::cli::WorkWorkflowsArgs) -> Result<ExitCode> {
    let mut dispatcher = Dispatcher::load(config)?;
    let project = match &args.project {
        Some(project) => project.clone(),
        None => config
            .projects
            .keys()
            .next()
            .cloned()
            .ok_or_else(|| EphorError::Command("No project is configured.".to_string()))?,
    };
    let offered = match dispatcher.workflows(&project) {
        Ok(offered) => offered,
        Err(err) => {
            // A failed enumeration produced no authoritative reading. Keep
            // its diagnostic and exit status, but do not let the top-level
            // JSON refusal renderer put a different document on stdout.
            let code = match &err {
                EphorError::Registry(_) => 2,
                EphorError::Command(_) => 1,
            };
            eprintln!("ERROR: {err}");
            return Ok(ExitCode::from(code));
        }
    };
    // Nothing offered is an answer, and under `--json` it is an empty array
    // rather than a line of prose: the three ways there can be no workflows —
    // a refusal from the binding, a name that matches none, none at all — used
    // to leave standard output carrying a sentence, so a program asking what
    // the runtime offers got something it could not parse (§REQ-002-parity.3).
    // The reason still reaches whoever is watching, on the error stream
    // (§FS-011-command-line.7).
    if let Some(refusal) = &offered.refusal {
        match args.json {
            true => println!("[]"),
            false => println!("{refusal}"),
        }
        if args.json {
            eprintln!("note: {refusal}");
        }
        return Ok(ExitCode::SUCCESS);
    }
    let style = Style::detect();
    let named: Vec<&crate::work::runtime::workflow::Workflow> = match &args.workflow {
        Some(wanted) => offered
            .workflows
            .iter()
            .filter(|workflow| &workflow.id == wanted)
            .collect(),
        None => offered.workflows.iter().collect(),
    };
    if named.is_empty() {
        let (says, code) = match &args.workflow {
            Some(wanted) => (
                format!("The runtime offers no workflow called '{wanted}'."),
                ExitCode::FAILURE,
            ),
            None => (
                "The runtime offers no workflows here.".to_string(),
                ExitCode::SUCCESS,
            ),
        };
        match args.json {
            true => {
                println!("[]");
                eprintln!("note: {says}");
            }
            false => println!("{says}"),
        }
        return Ok(code);
    }
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&as_json(&named)).unwrap_or_else(|_| "[]".to_string())
        );
        return Ok(ExitCode::SUCCESS);
    }
    // An entry beside a workflow is what makes it an action, so the listing
    // says which ones already have one (§FS-005-dispatch.19).
    let entries: Vec<(String, String)> = dispatcher
        .workflow_entries(&project)?
        .into_iter()
        .filter_map(|(_, entry)| {
            entry
                .workflow
                .as_ref()
                .map(|ask| (ask.name.clone(), entry.id.clone()))
        })
        .collect();
    for workflow in &named {
        let entry = match entries.iter().find(|(name, _)| name == &workflow.id) {
            Some((_, id)) => format!(" · '{id}' beside it"),
            None => String::new(),
        };
        println!(
            "{}  {}",
            workflow.id,
            style.dim(&format!(
                "{} · {}{entry}",
                workflow.version,
                workflow.source.label()
            ))
        );
        if !workflow.description.is_empty() {
            println!("  {}", style.dim(&workflow.description));
        }
        // The inputs in full only where one workflow was named: the whole
        // listing with every input is a screen nobody reads.
        if args.workflow.is_some() {
            for input in &workflow.inputs {
                let mut says = vec![input.kind.label().to_string()];
                if input.required {
                    says.push("required".to_string());
                }
                if input.hand {
                    says.push("names who does the work".to_string());
                }
                if let Some(default) = &input.default {
                    says.push(format!("default {default}"));
                }
                println!("    {}  {}", input.name, style.dim(&says.join(" · ")));
                if !input.description.is_empty() {
                    println!("      {}", style.dim(&input.description));
                }
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn as_json(workflows: &[&crate::work::runtime::workflow::Workflow]) -> serde_json::Value {
    serde_json::Value::Array(
        workflows
            .iter()
            .map(|workflow| {
                serde_json::json!({
                    "id": workflow.id,
                    "description": workflow.description,
                    "version": workflow.version,
                    "source": workflow.source.label(),
                    "inputs": workflow.inputs.iter().map(|input| serde_json::json!({
                        "name": input.name,
                        "description": input.description,
                        "type": input.kind.label(),
                        "required": input.required,
                        "hand": input.hand,
                        "default": input.default,
                    })).collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

/// `ephor work lay` — lay one workflow down about one item
/// (§FS-005-dispatch.19). Writes files and nothing else: what runs the plan
/// is the reader, from the board.
fn lay_workflow(config: &StatusConfig, args: &crate::cli::WorkLayArgs) -> Result<ExitCode> {
    let mut dispatcher = Dispatcher::load(config)?;
    let item = selected_items(config, &[])?
        .into_iter()
        .find(|item| item.id == args.item)
        .ok_or_else(|| {
            EphorError::Command(format!(
                "{} is not in any cached feed — run `ephor refresh` first.",
                args.item
            ))
        })?;
    let typed = typed_inputs(&args.set)?;
    let picked = args
        .hand
        .as_deref()
        .map(crate::work::recipe::HandList::parse)
        .transpose()
        .map_err(EphorError::Command)?;
    let entry = workflow_entry(&mut dispatcher, config, &item, &args.entry)?;
    let file_values = workflow_values(&args.values)?;
    // The laying reads the ledger (the pools it holds) and the lay records in
    // it, so both are made against the ledger as it is on disk, under the
    // site's ledger lock, and saved before it is let go (§FS-005-dispatch.4.1).
    let hold = match args.dry_run {
        true => None,
        false => Some(dispatcher.hold_ledger()?),
    };
    let laying = dispatcher.laying_with_values(
        &item,
        &entry,
        &typed,
        &file_values,
        !args.values.is_empty(),
        picked.as_ref(),
    )?;
    let style = Style::detect();
    if !args.json {
        println!(
            "{} {} {}",
            match args.dry_run {
                true => "would lay",
                false => "laying",
            },
            laying.workflow.id,
            style.dim(&format!("about {}", title(&item.title)))
        );
        // What answered every input, before anything is written: the account a
        // reader is owed of a plan they are about to get (§FS-005-dispatch.19).
        for answer in &laying.answered.answers {
            println!(
                "  {}  {}",
                answer.input,
                style.dim(&match answer.shown.is_empty() {
                    true => format!("({})", answer.from.label()),
                    false => format!("{}  ({})", one_line(&answer.shown), answer.from.label()),
                })
            );
        }
    }
    // What answered every input, in the machine form too: a reader is owed the
    // account of a plan they are about to get, and so is a script
    // (§FS-005-dispatch.19).
    let answers: Vec<serde_json::Value> = laying
        .answered
        .answers
        .iter()
        .map(|answer| {
            serde_json::json!({
                "input": answer.input,
                "shown": answer.shown,
                "from": answer.from.label(),
            })
        })
        .collect();
    let workflow = laying.workflow.id.clone();
    let plan = laying.root().join(&laying.plan_id);
    let laid = dispatcher.lay(&item, &laying, args.dry_run)?;
    if !args.dry_run {
        dispatcher.save()?;
        drop(hold);
        // A person typed this, so a full budget is said and the plan is laid
        // anyway: the cap is the human's leash on the machine, not on the
        // human (§FS-015-spend-ceiling.6). On the error stream, where a
        // warning belongs and where it leaves `--json` stdout a reading
        // (§REQ-002-parity.3). Said where a plan is actually written, so a
        // ceiling is never announced over a dry run that laid nothing —
        // the same place `dispatch` says it.
        if let Some(full) = dispatcher.budgets(Utc::now()).over(&[item.project.clone()]) {
            eprintln!("note: {}", full.says);
        }
    }
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "item": item.id,
                "workflow": workflow,
                "plan": plan,
                "dry_run": args.dry_run,
                "says": laid.outcome.describe(),
                "report": laid.report,
                "answers": answers,
                "notes": dispatcher.notes(),
            }))
            .unwrap_or_else(|_| "null".to_string())
        );
        return Ok(ExitCode::SUCCESS);
    }
    println!("{}", style.dim(&laid.outcome.describe()));
    if !laid.report.trim().is_empty() {
        for line in laid.report.lines() {
            println!("  {}", style.dim(line));
        }
    }
    for note in dispatcher.notes() {
        println!("note: {}", style.dim(note));
    }
    Ok(ExitCode::SUCCESS)
}

/// `--set <input>=<value>`, as the reader wrote them.
fn typed_inputs(set: &[String]) -> Result<std::collections::BTreeMap<String, String>> {
    set.iter()
        .map(|pair| {
            pair.split_once('=')
                .map(|(name, value)| (name.trim().to_string(), value.to_string()))
                .ok_or_else(|| EphorError::Command(format!("'{pair}' is not <input>=<value>.")))
        })
        .collect()
}

/// Load the reader's workflow values in command-line order. The runtime's
/// values-file format is a mapping, and keeping the JSON values intact here
/// lets the answer account and the runtime see the same lists, records,
/// numbers, and flags (§FS-005-dispatch.19).
fn workflow_values(files: &[String]) -> Result<serde_json::Map<String, serde_json::Value>> {
    let mut merged = serde_json::Map::new();
    for name in files {
        let path = workflow_values_path(name)?;
        let text = std::fs::read_to_string(&path).map_err(|err| {
            EphorError::Command(format!(
                "Cannot read workflow values file '{}': {err}",
                path.display()
            ))
        })?;
        let yaml: serde_yaml::Value = serde_yaml::from_str(&text).map_err(|err| {
            EphorError::Command(format!(
                "Cannot parse workflow values file '{}': {err}",
                path.display()
            ))
        })?;
        let value = serde_json::to_value(yaml).map_err(|err| {
            EphorError::Command(format!(
                "Cannot read workflow values file '{}': {err}",
                path.display()
            ))
        })?;
        let serde_json::Value::Object(fields) = value else {
            return Err(EphorError::Command(format!(
                "Workflow values file '{}' must contain a mapping at its root.",
                path.display()
            )));
        };
        merged.extend(fields);
    }
    Ok(merged)
}

/// Resolve a values file relative to the directory where ephor was invoked,
/// not the project's checkout or the process's later runtime directory.
fn workflow_values_path(name: &str) -> Result<std::path::PathBuf> {
    let path = std::path::PathBuf::from(crate::paths::expand_user_vars(name));
    if path.is_absolute() {
        return Ok(path);
    }
    std::env::current_dir()
        .map(|dir| dir.join(path))
        .map_err(|err| {
            EphorError::Command(format!(
                "Cannot resolve workflow values file '{name}': {err}"
            ))
        })
}

/// The entry named on the command line: one written beside a workflow, one
/// the project or the person configured, or — where nothing names it — the
/// workflow itself, asked for by name, which is what
/// [§FS-005-dispatch.10](crate) keeps possible.
fn workflow_entry(
    dispatcher: &mut Dispatcher,
    config: &StatusConfig,
    item: &Item,
    named: &str,
) -> Result<crate::feed::config::ActionConfig> {
    let configured = config
        .projects
        .get(&item.project)
        .map(|project| project.actions.as_slice())
        .unwrap_or_default()
        .iter()
        .chain(config.actions.iter())
        .find(|action| action.id == named && action.workflow.is_some());
    if let Some(action) = configured {
        return Ok(action.clone());
    }
    if let Some((_, entry)) = dispatcher
        .workflow_entries(&item.project)?
        .into_iter()
        .find(|(_, entry)| entry.id == named)
    {
        return Ok(entry);
    }
    let offered = dispatcher.workflows(&item.project)?;
    let workflow = offered.find(named).ok_or_else(|| {
        EphorError::Command(match &offered.refusal {
            Some(why) => format!("'{named}' cannot be laid down: {why}"),
            None => format!(
                "Nothing here is called '{named}' — no entry names it, and the runtime offers \
                 no such workflow. `ephor work workflows` lists what there is."
            ),
        })
    })?;
    Ok(crate::work::workflow::Beside::default().action(workflow))
}

fn one_line(text: &str) -> String {
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match joined.chars().count() > 72 {
        true => format!("{}…", joined.chars().take(71).collect::<String>()),
        false => joined,
    }
}

/// `ephor work cancel` — take tickets back, through the runtime's own move
/// (§FS-005-dispatch.16). One ticket at a time, each reported: a refusal on
/// one — a live run holds it, it is over already, the runtime would not — is
/// said and does not stop the next, and the exit code says whether every one
/// asked for was cancelled.
fn cancel_work(config: &StatusConfig, args: &crate::cli::WorkCancelArgs) -> Result<ExitCode> {
    let dispatcher = Dispatcher::load(config)?;
    let style = Style::detect();
    let why = args.why.as_deref().unwrap_or("");
    let mut refused = 0usize;
    let mut landed: Vec<serde_json::Value> = Vec::new();
    for ticket in &args.tickets {
        match dispatcher.cancel(&args.item, ticket, why, args.dry_run) {
            Ok(cancelled) => {
                landed.push(serde_json::json!({
                    "ticket": ticket,
                    "cancelled": true,
                    "from": cancelled.from,
                    "plan": cancelled.plan,
                    "says": cancelled.describe(),
                    "left_waiting": cancelled.left_waiting,
                }));
                if args.json {
                    continue;
                }
                println!(
                    "{}{}\n  {}",
                    if args.dry_run {
                        "would cancel — "
                    } else {
                        ""
                    },
                    cancelled.describe(),
                    style.dim(&format!(
                        "from '{}' in {}",
                        cancelled.from,
                        cancelled.plan.display()
                    ))
                );
            }
            Err(err) => {
                refused += 1;
                landed.push(serde_json::json!({
                    "ticket": ticket,
                    "cancelled": false,
                    "says": err.to_string(),
                }));
                eprintln!("note: {ticket}: {err}");
            }
        }
    }
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "item": args.item,
                "dry_run": args.dry_run,
                "refused": refused,
                "tickets": landed,
            }))
            .unwrap_or_else(|_| "null".to_string())
        );
    }
    // The ledger records what was asked, and it still was: nothing to save.
    if refused > 0 {
        return Ok(ExitCode::from(1));
    }
    Ok(ExitCode::SUCCESS)
}

fn sync_work(
    config: &StatusConfig,
    args: &crate::cli::WorkSyncArgs,
    projects: &[String],
    gate: &crate::scope::Gate,
) -> Result<ExitCode> {
    // The same reuse dispatch makes: a held sweep is this verb's own dry run
    // (§FS-011-command-line.10).
    let dry_run = args.dry_run || gate.holds();
    let mut dispatcher = Dispatcher::load(config)?;
    let items = selected_items(config, projects)?;
    // The configured ranking orders this walk too: `sync` names no ordering of
    // its own, and a sweep a recipe's limit bounds is where the order decides
    // which matters are opened at all (§FS-005-dispatch.32.4).
    let items = order_by_ranking(&mut dispatcher, config, None, items);
    // From here to the save, every matter is judged against the ledger and the
    // sweep record as they are on disk, under the site's ledger lock, so a
    // sync overlapping this one sees what it opened (§FS-005-dispatch.4.1).
    let hold = match dry_run {
        true => None,
        false => Some(dispatcher.hold_ledger()?),
    };
    let mut reopened = 0usize;
    let mut landed: Vec<serde_json::Value> = Vec::new();
    // The sweep's own record, and what this walk opened per recipe — read once
    // here rather than per matter, because one walk asks the same handful of
    // recipes over and over (§FS-005-dispatch.32).
    let now = Utc::now();
    let mut sweeps = crate::work::sweeps::load();
    let mut swept: std::collections::BTreeSet<String> = Default::default();
    let mut opened_by: std::collections::BTreeMap<String, usize> = Default::default();
    let mut opened = 0usize;
    let style = Style::detect();
    for item in &items {
        if !dispatcher.ledger.entries.contains_key(&item.id) {
            // A matter ephor has no work about. That answer stops being
            // unconditional: it is opened where a recipe asked for its own
            // sweep and that recipe's interval has elapsed, and passed over
            // otherwise, exactly as before (§FS-005-dispatch.32).
            opening(
                &mut dispatcher,
                item,
                now,
                &sweeps,
                &mut swept,
                &mut opened_by,
                &mut opened,
                dry_run,
                args.json,
                &style,
                &mut landed,
            );
            continue;
        }
        match dispatcher.sync_swept(item, dry_run) {
            Ok(Outcome::Current) => {}
            // The item moved, and its work is about a private matter: `sync`
            // is a sweep, so it reopens nothing and says why
            // (§FS-018-private-sources.3).
            Ok(Outcome::PassedOver { recipe, hold }) => {
                landed.push(passed_over(
                    item,
                    ("recipe", &recipe),
                    &hold,
                    args.json,
                    &style,
                ));
            }
            // Reported, not counted: nothing was written, and the reader
            // still wants to know what became of the work their item moved
            // under.
            Ok(Outcome::Dormant { changes }) => {
                // No recipe applies, which is not the same fact as nothing
                // being open (§FS-005-dispatch.35). The discriminator is the
                // plans and never whether a dispatch was a workflow, so a
                // matter whose work is still going is reported as going —
                // and is offered nothing that would untrack it.
                let status = dispatcher
                    .ledger
                    .entries
                    .get(&item.id)
                    .map(|entry| dispatcher.status_of(entry, None));
                // Which of the three things is true of this entry is asked
                // exactly as `forget` asks it, so the sentence and the verb
                // it names cannot drift apart: the work is going, or a plan
                // the record named cannot be read — which `--done` will not
                // clear and `--missing` will — or it really is over.
                let unread = status
                    .as_ref()
                    .is_some_and(|status| !done_enough_to_forget(status));
                let open = status.and_then(|status| status.open_at);
                match &open {
                    Some(going) => {
                        landed.push(serde_json::json!({
                            "item": item.id,
                            "title": item.title,
                            "outcome": "underway",
                            "changes": changes,
                            "plan": going.plan,
                            "ticket": going.ticket,
                            "state": going.state,
                        }));
                        if !args.json {
                            println!(
                                "{}\n  {}",
                                title(&item.title),
                                style.dim(&format!(
                                    "{} — its work is still going at {} ({} · {})",
                                    changes.join("; "),
                                    going.plan.display(),
                                    going.ticket,
                                    going.state
                                ))
                            );
                        }
                    }
                    // Nothing open that anyone can read, because a plan the
                    // record names is not there. That is not a matter that
                    // is over, so it is not offered the verb for one: the
                    // report says what it does not know and names the verb
                    // that does reach it (§FS-005-dispatch.35).
                    None if unread => {
                        landed.push(serde_json::json!({
                            "item": item.id,
                            "title": item.title,
                            "outcome": "unread",
                            "changes": changes,
                        }));
                        if !args.json {
                            println!(
                                "{}\n  {}",
                                title(&item.title),
                                style.dim(&format!(
                                    "{} — a plan its record names cannot be read, so what \
                                     its work came to is unknown; `ephor work forget \
                                     --missing` clears it",
                                    changes.join("; ")
                                ))
                            );
                        }
                    }
                    None => {
                        landed.push(serde_json::json!({
                            "item": item.id,
                            "title": item.title,
                            "outcome": "dormant",
                            "changes": changes,
                        }));
                        if !args.json {
                            println!(
                                "{}\n  {}",
                                title(&item.title),
                                style.dim(&format!(
                                    "{} — no recipe applies to it now; \
                                     `ephor work forget --done` clears it",
                                    changes.join("; ")
                                ))
                            );
                        }
                    }
                }
            }
            Ok(outcome) => {
                reopened += 1;
                landed.push(serde_json::json!({
                    "item": item.id,
                    "title": item.title,
                    "outcome": if dry_run { "would-reopen" } else { "reopened" },
                    "says": outcome.describe(),
                }));
                if !args.json {
                    println!(
                        "{} {}\n  {}",
                        if dry_run { "would reopen" } else { "reopened" },
                        title(&item.title),
                        Style::detect().dim(&outcome.describe())
                    );
                }
            }
            Err(err) => eprintln!("note: {}: {err}", item.id),
        }
    }
    if !dry_run {
        dispatcher.save()?;
        // A dry run writes nothing, and that includes the sweep's own record
        // of having swept (§FS-005-dispatch.32).
        for key in &swept {
            sweeps.swept.insert(key.clone(), now);
        }
        if !swept.is_empty() {
            crate::work::sweeps::store(&sweeps)?;
        }
        // Saved, so let go: the sweep below takes the same lock
        // (§FS-005-dispatch.4.1).
        drop(hold);
        // The same continuation dispatch makes: work reopened because its
        // item moved is work again, and where it needs nobody to start it,
        // nobody has to (§FS-005-dispatch.24, §FS-005-dispatch.5). Work this
        // walk *opened* is in the same position and is reached by the same
        // call, which is why the sweep sits in front of it rather than after
        // (§FS-005-dispatch.32).
        // Nobody typed this one: `work sync` is what a timer runs before
        // `work run --due`, and a budget that bound only the second would let
        // the first start the night's work unbound
        // (§FS-015-spend-ceiling.6). The runner arguments are this
        // invocation's alone, as dispatch's are (§FS-005-dispatch.24).
        started(
            &mut dispatcher,
            projects,
            &args.runner_args,
            args.json,
            crate::work::spend::Budget::Binds,
        )?;
    }
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&gated(
                serde_json::json!({
                    "reopened": reopened,
                    "opened": opened,
                    "dry_run": dry_run,
                    "items": landed,
                    "notes": dispatcher.notes(),
                }),
                gate
            ))
            .unwrap_or_else(|_| "null".to_string())
        );
        return Ok(ExitCode::SUCCESS);
    }
    println!(
        "\n{reopened} ticket(s) {}{}",
        if dry_run {
            "would be reopened"
        } else {
            "reopened"
        },
        // Said only where a recipe asked for its own sweep, so a site that
        // adopted none reads exactly as it did before (§FS-005-dispatch.32).
        match opened {
            0 => String::new(),
            opened => format!(
                ", {opened} {}",
                match dry_run {
                    true => "would be opened",
                    false => "opened",
                }
            ),
        }
    );
    if let Some(says) = gate.says() {
        println!("{says}");
    }
    // The continuation above read the ceilings, so it can have something to
    // say about them (§FS-005-dispatch.24).
    for note in dispatcher.notes() {
        println!("note: {}", Style::detect().dim(note));
    }
    Ok(ExitCode::SUCCESS)
}

/// The row a sweep leaves about a matter it wrote nothing on, because the
/// site lists the source that reported it as private
/// (§FS-018-private-sources.3): `passed-over`, its hold as data beside the
/// sentence rendered from it (§FS-005-dispatch.24.2), and the same said in
/// prose. `what` is the recipe or the entry that would have written.
fn passed_over(
    item: &Item,
    what: (&str, &str),
    hold: &crate::work::hold::Hold,
    json: bool,
    style: &Style,
) -> serde_json::Value {
    let says = hold.says();
    if !json {
        println!("passed over {}\n  {}", title(&item.title), style.dim(&says));
    }
    let mut row = serde_json::json!({
        "item": item.id,
        "title": item.title,
        "outcome": "passed-over",
        "hold": hold.data(),
        "says": says,
    });
    row[what.0] = serde_json::json!(what.1);
    row
}

/// Open a matter ephor has no work about, where a recipe asked for its own
/// sweep and its interval has elapsed (§FS-005-dispatch.32).
///
/// The recipe asked for is the one the reader's own sweep would have chosen —
/// the first that applies, because recipes are offered in priority order and
/// one matter wants one piece of work (§FS-005-dispatch.1). A matter whose best
/// recipe stayed silent is left alone and never handed to a lesser recipe
/// further down the list that happened to carry an interval: that would be this
/// field deciding which work a matter deserves, which is the selector's to
/// decide and the ordering's.
#[allow(clippy::too_many_arguments)]
fn opening(
    dispatcher: &mut Dispatcher,
    item: &Item,
    now: DateTime<Utc>,
    sweeps: &crate::work::sweeps::Sweeps,
    swept: &mut std::collections::BTreeSet<String>,
    opened_by: &mut std::collections::BTreeMap<String, usize>,
    opened: &mut usize,
    dry_run: bool,
    json: bool,
    style: &Style,
    landed: &mut Vec<serde_json::Value>,
) {
    // A matter whose prerequisites are still open is withheld from the
    // unattended sweep in silence, exactly as it is from the reader's
    // (§FS-005-dispatch.1).
    if item.blocking_reason().is_some() {
        return;
    }
    let Some(recipe) = dispatcher.offers(item).first().cloned() else {
        return;
    };
    // Silence is how a recipe declines, one step earlier than `autorun`.
    let Some(sweep) = recipe.dispatch.clone() else {
        return;
    };
    let key = crate::work::sweeps::key(&item.project, &recipe.id);
    // Due is asked against the record as it stood when this walk began, so
    // every matter in one walk gets the same answer: marking the clock per
    // matter would let the first matter of a sweep close the window on the
    // second.
    if !sweep.due(sweeps.last(&item.project, &recipe.id), now) {
        return;
    }
    // The recipe swept, whether or not this matter was opened: looking is what
    // the interval paces, and a sweep that looked and found one matter already
    // bounded has still looked.
    swept.insert(key.clone());
    // This recipe's own bound, counting what it opened in this sweep and
    // nothing else, so two self-sweeping recipes do not spend each other's
    // allowance (§FS-005-dispatch.32.4). It bounds what is opened and never
    // what is stepped over, which is the reading `--limit` already has.
    let mine = opened_by.entry(key).or_insert(0);
    if sweep.limit.is_some_and(|limit| *mine >= limit) {
        return;
    }
    // Nobody named this matter, so work about a private one is not opened,
    // and costs the bound nothing (§FS-018-private-sources.3).
    if let Some(hold) = dispatcher.swept_past(item) {
        landed.push(passed_over(
            item,
            ("recipe", &recipe.id),
            &hold,
            json,
            style,
        ));
        return;
    }
    match dispatcher.dispatch(item, &recipe, None, dry_run) {
        // A deterministic opening move that finished is not a ticket
        // (§FS-005-dispatch.12), and costs the bound nothing: nothing was
        // handed over.
        Ok(outcome @ Outcome::Settled { .. }) => {
            landed.push(serde_json::json!({
                "item": item.id,
                "title": item.title,
                "recipe": recipe.id,
                "outcome": "settled",
                "says": outcome.describe(),
            }));
            if !json {
                println!(
                    "{}\n  {}",
                    title(&item.title),
                    style.dim(&outcome.describe())
                );
            }
        }
        Ok(outcome) => {
            *opened += 1;
            *mine += 1;
            landed.push(serde_json::json!({
                "item": item.id,
                "title": item.title,
                "recipe": recipe.id,
                "outcome": if dry_run { "would-open" } else { "opened" },
                "says": outcome.describe(),
            }));
            if !json {
                println!(
                    "{} {}\n  {}",
                    if dry_run { "would open" } else { "opened" },
                    title(&item.title),
                    style.dim(&outcome.describe())
                );
            }
        }
        // Everything the reader's own sweep refuses, this refuses — a branch
        // that is not checked out, a hand a narrowing will not permit. Named
        // and stepped over, with the walk going on to the next matter: nobody
        // is here to be stopped, and one matter ephor cannot reach is not a
        // reason to abandon the rest (§FS-005-dispatch.32.3).
        Err(err) => {
            landed.push(serde_json::json!({
                "item": item.id,
                "title": item.title,
                "recipe": recipe.id,
                "outcome": "refused",
                "says": err.to_string(),
            }));
            eprintln!("note: {}: {err}", item.id);
        }
    }
}

/// Run the runtime over every work root that still has something to do. One
/// root at a time: the tickets in a root are about one checkout, and two
/// agents in one working tree are two agents editing the same files.
fn run_work(
    config: &StatusConfig,
    args: &crate::cli::WorkRunArgs,
    projects: &[String],
    gate: &crate::scope::Gate,
) -> Result<ExitCode> {
    let mut dispatcher = Dispatcher::load(config)?;
    // An id the record has no work about at all is an input that names
    // nothing, and it is refused by name before anything else is asked —
    // whether a runtime is bound here is not what is wrong with it
    // (§FS-005-dispatch.30, §FS-011-command-line.9). The `--due` sweep
    // ignores `--item` and walks every project, so it is never this.
    if let Some(item) = args.item.as_deref().filter(|_| !args.due) {
        if !dispatcher.ledger.entries.contains_key(item) {
            return Err(EphorError::Registry(crate::work::no_work_recorded(item)));
        }
    }
    // Every value the reader gave is honoured or refused before the verb does
    // anything at all, so a refused exclusion happens instead of the work
    // rather than halfway through it (§FS-011-command-line.9).
    let excluded = excluded(&dispatcher, args)?;
    // The runtime is a rung like every other capacity ephor leans on, and the
    // refusal is the table's sentence rather than this command's own
    // (§AR-005-capabilities.2). A held run starts nothing, so it does not lean
    // on that rung and must not refuse for it: reporting what would run is
    // exactly what you ask for on a machine where the runtime is absent
    // (§FS-011-command-line.10).
    if !gate.holds() {
        if let Some(refusal) = runtime::refusal(&config.work) {
            return Err(EphorError::Command(refusal));
        }
    }
    // Grouped by root, because the tickets in one root are about one checkout
    // and two agents in one working tree edit the same files — but named plan
    // by plan, so a runtime project the reader keeps there for their own work
    // is not swept up by ephor's. A hand the plan language could not spell
    // rides the run as agent flags (§FS-005-dispatch.14), and where the
    // matters in one root want different ones the run carries none: two runs
    // over one working tree would refuse each other, so one root is one run
    // (§FS-005-dispatch.30).
    struct Group {
        root: std::path::PathBuf,
        /// The checkout to run from.
        checkout: std::path::PathBuf,
        /// The hand riding the run.
        hand: Option<runtime::roster::HandFlags>,
        plans: Vec<String>,
        /// Why nothing may be started here at all, where the reading returned
        /// the root only so the reader who named the matter is told no: a
        /// machine that will not read, a checkout standing on another branch.
        /// Refused by name and counted as a refusal, never answered with the
        /// sentence that says the matter holds nothing
        /// (§FS-005-dispatch.30).
        refusal: Option<String>,
        /// Why this run passes the root over: its plans are all about a
        /// private matter, and naming no matter makes this run a sweep for
        /// one (§FS-018-private-sources.3). Not a refusal — the root is said
        /// to be passed over, as the sweep says it, and nothing is counted.
        hold: Option<crate::work::hold::Hold>,
    }
    // The sweep behind autorun (§FS-005-dispatch.24): which roots are due is
    // read from the world — the plans on disk, the machine's own words about
    // their states, and the runtime's lock — rather than from the ledger's
    // memory of what was dispatched. The starting itself is the engine's, so
    // this command, the timer, and a dispatch that just wrote a ticket cannot
    // drift into three ways of doing one thing (§AR-009-surfaces.1).
    if args.due {
        // This verb had no dry run to reuse, so the gate's report is built
        // here: the roots the sweep says are due, and the tickets that made
        // each one due (§FS-011-command-line.10).
        if gate.holds() {
            return would_sweep(&mut dispatcher, args, projects, &excluded, gate);
        }
        return swept(config, &mut dispatcher, args, projects, &excluded);
    }
    // What the key reaches, read the way the sweep reads it and narrowed to
    // the matter where one was named: the roots on disk, the tasks where the
    // runtime wrote them, judged by the machine in force for the plan they are
    // in — the matter's own plan and every one a workflow laid beside it
    // (§FS-005-dispatch.30). The ledger's memory of the tickets ephor opened
    // is what this used to read, and a matter whose work was entirely laid had
    // none of them.
    let due = dispatcher.runnable_of(args.item.as_deref(), projects, Utc::now())?;
    let mut roots: Vec<Group> = Vec::new();
    for root in &due {
        // A root nothing may start in has no run for a hand to ride, and
        // asking for one would note about a run that is not going to happen.
        let hand = match (&root.refusal, &root.private) {
            (None, None) => dispatcher.run_hand_over(root),
            _ => None,
        };
        roots.push(Group {
            root: root.root.clone(),
            checkout: root.checkout.clone(),
            hand,
            plans: root.plans.clone(),
            refusal: root.refusal.clone(),
            hold: root.private.clone(),
        });
    }
    // Only the roots this run would start are owed a word about how they
    // would start: a root passed over as private starts nothing.
    let starting: Vec<crate::work::Due> = due
        .iter()
        .filter(|root| root.private.is_none())
        .cloned()
        .collect();
    // A reader who names the work keeps the key: a plan whose pools cannot
    // all be had right now carries the same clause as a *warning* and starts,
    // because the plan is in front of them and already laid
    // (§FS-005-dispatch.33, §FS-005-dispatch.30). Only the sweep nobody typed
    // is held. Said on the error stream, where standard output is the
    // reading's alone (§FS-011-command-line.7).
    for said in dispatcher.held_warnings(&starting, Utc::now()) {
        eprintln!("note: {said}");
    }
    // What the reader should know about who gets this run — a hand that went
    // unbound, a name nothing resolves — said once, before the terminal is
    // handed over (§FS-006-project-interface.9).
    for note in dispatcher.notes() {
        match args.json {
            // The reading is alone on standard output (§FS-011-command-line.7);
            // a note still reaches whoever is watching.
            true => eprintln!("note: {note}"),
            false => println!("note: {}", Style::detect().dim(note)),
        }
    }
    // The other half of the same report, for the roots a plain `work run`
    // would take: said before the runtime is asked for anything, so a held
    // sweep starts nothing at all (§FS-011-command-line.10).
    if gate.holds() {
        let would: Vec<serde_json::Value> = roots
            .iter()
            .map(|group| {
                let mut row = serde_json::json!({
                    "root": group.root,
                    "checkout": group.checkout,
                    "plans": group.plans,
                    // A root the reading will start nothing in would be
                    // refused rather than run, and a report that said it
                    // would run would be a report of something that cannot
                    // happen (§FS-011-command-line.10). The private hold is
                    // asked first, as `--act` asks it (§FS-018-private-sources.3).
                    "outcome": match (&group.hold, &group.refusal) {
                        (Some(_), _) => "passed-over",
                        (None, Some(_)) => "refused",
                        (None, None) => "would-run",
                    },
                });
                if let (Some(row), Some(hand)) = (row.as_object_mut(), group.hand.as_ref()) {
                    row.insert("hand".to_string(), serde_json::json!(hand.describe()));
                }
                // The hold as data beside the sentence rendered from it, as
                // the sweep's own rows carry it (§FS-005-dispatch.24.2).
                match (
                    row.as_object_mut(),
                    group.hold.as_ref(),
                    group.refusal.as_ref(),
                ) {
                    (Some(row), Some(hold), _) => {
                        row.insert("reason".to_string(), serde_json::json!(hold.says()));
                        row.insert("hold".to_string(), hold.data());
                    }
                    (Some(row), None, Some(says)) => {
                        row.insert("says".to_string(), serde_json::json!(says));
                    }
                    _ => {}
                }
                row
            })
            .collect();
        if args.json {
            println!(
                "{}",
                serde_json::to_string_pretty(&gated(
                    serde_json::json!({ "runs": would, "failed": 0 }),
                    gate
                ))
                .unwrap_or_else(|_| "null".to_string())
            );
            return Ok(ExitCode::SUCCESS);
        }
        for group in &roots {
            // Said about the root rather than counted into the roots that
            // would be run: a report that a run would happen where it would be
            // refused is a report of something that cannot happen.
            if let Some(hold) = &group.hold {
                println!("↷ {} passed over: {}", group.root.display(), hold.says());
                continue;
            }
            if let Some(says) = &group.refusal {
                eprintln!("error: {says}");
                continue;
            }
            println!(
                "would run {} {} ({} plan(s){})",
                runtime::label(&config.work),
                group.root.display(),
                group.plans.len(),
                match &group.hand {
                    Some(hand) => format!(", {}", hand.describe()),
                    None => String::new(),
                }
            );
            println!("  {}", Style::detect().dim(&group.plans.join(", ")));
        }
        println!(
            "\n{} root(s) would be run",
            roots
                .iter()
                .filter(|group| group.refusal.is_none() && group.hold.is_none())
                .count()
        );
        if let Some(says) = gate.says() {
            println!("{says}");
        }
        return Ok(ExitCode::SUCCESS);
    }

    // The record knows the matter — the refusal above settled that — and
    // nothing in its work is a run's to advance. Not a refusal: the command
    // was understood and answered, so it exits 0, names the matter, and
    // carries the same sentence into the reading as `says`, which is where a
    // machine reader's half of the reason sits
    // (§FS-005-dispatch.30, §REQ-002-parity.3).
    if roots.is_empty() {
        let says = crate::work::nothing_to_run(args.item.as_deref());
        if args.json {
            println!(
                "{}",
                serde_json::json!({ "runs": [], "failed": 0, "refused": 0, "says": says })
            );
            return Ok(ExitCode::SUCCESS);
        }
        println!("{says}");
        return Ok(ExitCode::SUCCESS);
    }
    // A run a reader explicitly starts keeps being the reader's move, so a
    // budget that is full is said here and refuses nothing: the person is
    // present, is deciding, and can see the warning. Only groups whose roots
    // passed validation reach that warning; an invalid root has no ordinary
    // start to warn about, while a valid root remains eligible even when the
    // later live-run safety decision refuses it (§FS-015-spend-ceiling.6).
    let over: Vec<String> = starting
        .iter()
        .filter(|root| root.refusal.is_none())
        .flat_map(|root| root.projects.iter().cloned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if !over.is_empty() {
        if let Some(full) = dispatcher.budgets(Utc::now()).over(&over) {
            eprintln!("note: {}", full.says);
        }
    }

    let mut failed = 0usize;
    // Refusals are counted apart from failed runs: nothing went wrong, the
    // command was understood and answered — but the reader asked for a run and
    // got none, which the exit code has to say (§FS-005-dispatch.24).
    let mut refused = 0usize;
    let mut runs: Vec<serde_json::Value> = Vec::new();
    // Which trees a run already holds, read from the same `work_roots()`
    // snapshot the sweep reads, so the swept and the hand-started path cannot
    // drift into two answers about one working tree (§AR-009-surfaces.1). Read
    // once: a probe per root, and the answer is the world's as of now
    // (§FS-005-dispatch.15).
    let snapshot = dispatcher.work_roots();
    let busy = crate::work::live_checkouts(&config.work, &snapshot, &dispatcher.ledger);
    // And which trees this command's own launches have taken, checkout to the
    // root the run was started from. The reading above is older than every
    // launch below, so two groups over one working tree are both in it;
    // without this the second would start into the tree the first is already
    // editing (§FS-005-dispatch.24) — the same book the sweep keeps for the
    // same reason, so the two paths cannot come apart (§AR-009-surfaces.1).
    let mut taken: BTreeMap<std::path::PathBuf, std::path::PathBuf> = BTreeMap::new();
    // A run starts beneath the screen unless the reader asked to watch it
    // (§FS-005-dispatch.20) — and unless the binding has no detached shape, in
    // which case it runs attached as it always did and this says so rather
    // than pretending (§AR-007-runtime.3). Decided once, before any root: the
    // answer is the binding's and does not change between two of them.
    let detaching = !args.watch && runtime::can_detach(&config.work);
    if !args.watch && !detaching {
        let note = format!(
            "{} cannot start a run detached here — watching it in this terminal",
            runtime::runner(&config.work)
        );
        match args.json {
            true => eprintln!("note: {note}"),
            false => println!("note: {}", Style::detect().dim(&note)),
        }
    }
    for (index, group) in roots.iter().enumerate() {
        let Group {
            root,
            checkout,
            hand,
            plans,
            refusal,
            hold,
        } = group;
        let landed = |outcome: &str, says: Option<String>, id: Option<&str>| {
            let mut row = serde_json::json!({
                "root": root,
                "checkout": checkout,
                "plans": plans,
                "outcome": outcome,
                "says": says,
            });
            // Absent where the tickets agreed on nobody, which is what the
            // published shape declares — a `null` typed as a string is a
            // reading that does not hold to its own schema
            // (§REQ-002-parity.4).
            if let (Some(row), Some(hand)) = (row.as_object_mut(), hand.as_ref()) {
                row.insert("hand".to_string(), serde_json::json!(hand.describe()));
            }
            // What the run is called, where it named itself — the id the
            // reader and the runtime agree on (§FS-005-dispatch.20).
            if let (Some(row), Some(id)) = (row.as_object_mut(), id) {
                row.insert("id".to_string(), serde_json::json!(id));
            }
            row
        };
        // Its plans are all about a private matter, and this run names none:
        // passed over as the sweep passes it, said and not counted
        // (§FS-018-private-sources.3, §FS-005-dispatch.24.2).
        if let Some(hold) = hold {
            let says = hold.says();
            if !args.json {
                println!("\n↷ {} passed over: {says}", root.display());
            }
            let mut row = landed("passed-over", Some(says.clone()), None);
            if let Some(row) = row.as_object_mut() {
                row.insert("reason".to_string(), serde_json::json!(says));
                row.insert("hold".to_string(), hold.data());
            }
            runs.push(row);
            continue;
        }
        // Root validity and live-run safety are the shared named-run decision,
        // in that order: the lock lookup is lazy so an invalid root answers
        // without even probing it, and `--force` skips only that lookup
        // (§FS-005-dispatch.30). This loop renders the answer; it does not
        // impose another guard order of its own.
        let decision = crate::work::named_run_decision(
            std::slice::from_ref(&due[index]),
            args.item.as_deref(),
            args.force,
            || {
                crate::work::holding(&busy, checkout)
                    .or_else(|| crate::work::holding(&taken, checkout))
                    .map(|held_by| crate::work::live_in_this_checkout(&config.work, held_by))
            },
        );
        if let Err(says) = decision {
            refused += 1;
            runs.push(landed("refused", Some(says.clone()), None));
            match refusal {
                Some(_) => eprintln!("error: {says}"),
                None => eprintln!("error: {says} — {}", root.display()),
            }
            continue;
        }
        if !args.json {
            println!(
                "\n▶ {} {} ({} plan(s){})",
                runtime::label(&config.work),
                root.display(),
                plans.len(),
                match hand {
                    // The same phrase the key in the interface shows: one run,
                    // one sentence about who is getting it (§FS-005-dispatch.14).
                    Some(hand) => format!(", {}", hand.describe()),
                    None => String::new(),
                }
            );
        }
        if detaching {
            // Started and left: the launcher waits for the child to publish
            // its descriptor and returns, and what comes back is the one line
            // saying the run began and what it is called
            // (§FS-005-dispatch.20). The root turns live on the board from the
            // lock, as every run does.
            match runtime::start_detached(
                &config.work,
                root,
                checkout,
                plans,
                hand.as_ref(),
                &args.runner_args,
            ) {
                Ok(started) => {
                    // What the launcher's own descriptor said, both halves of
                    // it: a run that had nothing to do and exited inside the
                    // handshake is reported as over rather than as started, so
                    // that nobody is sent to a board with nothing on it
                    // (§FS-005-dispatch.20).
                    let (outcome, says) = match (&started.id, started.finished) {
                        (Some(id), false) => ("started", format!("▶ run {id} started")),
                        (Some(id), true) => ("done", format!("✓ run {id} finished already")),
                        // A run that named itself nothing is still a run: the
                        // row is live from the lock alone (§AR-007-runtime.3).
                        (None, false) => ("started", "▶ run started".to_string()),
                        (None, true) => ("done", "✓ the run finished already".to_string()),
                    };
                    if !args.json {
                        println!("{says}");
                    }
                    // A run that is still holding the tree takes it for the
                    // rest of this command. One that named itself nothing
                    // takes it too — the row is live from the lock alone, and
                    // the refusal falls back to naming the root
                    // (§FS-005-dispatch.24). One already over holds nothing.
                    if !started.finished && runtime::watch::live(&config.work, root) {
                        crate::work::take_checkout(&mut taken, checkout, root);
                    }
                    runs.push(landed(outcome, Some(says), started.id.as_deref()));
                }
                Err(err) => {
                    failed += 1;
                    runs.push(landed("failed", Some(err.to_string()), None));
                    eprintln!("error: {err} — {}", root.display());
                }
            }
            continue;
        }
        match runtime::run(
            &config.work,
            root,
            checkout,
            plans,
            hand.as_ref(),
            &args.runner_args,
            // Under `--json` this command's standard output is the reading's,
            // so the runtime's own output goes beside it rather than into it
            // — a run that narrated itself onto the reading would hand a
            // script ephor's prose to parse (§REQ-002-parity.3,
            // §FS-011-command-line.7). It still has a terminal to ask on.
            match args.json {
                true => summons::Mode::Aside,
                false => summons::Mode::Interactive,
            },
        ) {
            Ok(answer) => match answer.outcome {
                SummonsOutcome::Done => runs.push(landed("done", None, None)),
                // The runtime declining for now is not a failed run
                // (§FS-006-project-interface.3).
                SummonsOutcome::Parked => {
                    runs.push(landed("parked", None, None));
                    if !args.json {
                        println!("  parked: {}", root.display());
                    }
                }
                SummonsOutcome::Failed => {
                    failed += 1;
                    let says = answer.refusal(&runtime::label(&config.work));
                    runs.push(landed("failed", Some(says.clone()), None));
                    eprintln!("error: {says} — {}", root.display());
                }
            },
            Err(err) => {
                failed += 1;
                runs.push(landed("failed", Some(err.to_string()), None));
                eprintln!(
                    "error: {} {}: {err}",
                    runtime::label(&config.work),
                    root.display()
                );
            }
        }
    }
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "runs": runs,
                "failed": failed,
                "refused": refused,
            }))
            .unwrap_or_else(|_| "null".to_string())
        );
    }
    if failed > 0 || refused > 0 {
        return Ok(ExitCode::from(1));
    }
    Ok(ExitCode::SUCCESS)
}

/// Start whatever the sweep says is due, after a command that just wrote
/// tickets (§FS-005-dispatch.24).
///
/// The continuation, and it is the same act `--due` and the timer make: one
/// sweep, idempotent, safe on a root that already has a run. Said in one line
/// per run so the reader who asked for a ticket learns that it also began —
/// and, where it could not begin, why.
fn started(
    dispatcher: &mut Dispatcher,
    projects: &[String],
    runner_args: &[String],
    json: bool,
    budget: crate::work::spend::Budget,
) -> Result<()> {
    // Nothing is excluded here: `--except` is one sweep's own instruction
    // from the reader who typed it, and nobody typed this one
    // (§FS-005-dispatch.24).
    let launched = dispatcher.start_due(
        Utc::now(),
        projects,
        runner_args,
        None,
        &crate::work::Excluded::default(),
        budget,
    )?;
    // A budget that is full where a person asked for the sweep is said and
    // stops nothing, on the error stream where a warning belongs — before the
    // runs, because a sweep that started nothing is still a sweep whose
    // ceiling the reader wants to know about (§FS-015-spend-ceiling.6).
    for full in &launched.warned {
        eprintln!("note: {full}");
    }
    if launched.runs.is_empty() {
        return Ok(());
    }
    for run in &launched.runs {
        match (json, run.failed.is_some()) {
            // Under `--json` the reading is alone on standard output
            // (§FS-011-command-line.7); a line about a run still reaches
            // whoever is watching.
            (true, _) | (false, true) => eprintln!("note: {}", run.says()),
            (false, false) => println!("{}", run.says()),
        }
    }
    Ok(())
}

/// `ephor work run --due` — start a run on every root that wants one and has
/// none (§FS-005-dispatch.24).
///
/// The starting is the engine's; this says what came of it. A sweep that
/// starts nothing is the ordinary case and is reported as success, because
/// "every root that wanted a run has one" is the answer, not a failure — a
/// timer that went red on a quiet machine would be a watch reporting on
/// itself. Each root's block is headed by the outcome that root reached, so
/// the start marker is worn by the roots that started and by no others
/// (§FS-005-dispatch.24.1).
fn swept(
    config: &StatusConfig,
    dispatcher: &mut Dispatcher,
    args: &crate::cli::WorkRunArgs,
    projects: &[String],
    excluded: &crate::work::Excluded,
) -> Result<ExitCode> {
    let style = Style::detect();
    let swept = dispatcher.start_due(
        Utc::now(),
        projects,
        &args.runner_args,
        args.max_concurrent,
        excluded,
        crate::work::spend::Budget::Binds,
    )?;
    let launched = &swept.runs;
    let failed = launched.iter().filter(|run| run.failed.is_some()).count();
    // What the ceilings are holding, split into work being done, work
    // waiting on a person and work only polling a machine: a full ceiling
    // must not be the whole story (§FS-005-dispatch.24.4).
    let standing = &swept.capacity;
    if args.json {
        let rows: Vec<serde_json::Value> = launched
            .iter()
            .map(|run| {
                stated(serde_json::json!({
                    "root": run.root,
                    "project": run.project,
                    "item": run.item,
                    "tickets": run.tickets,
                    "outcome": run.outcome(),
                    "says": run.says(),
                    "id": run.id,
                    "reason": run.reason(),
                    // The same hold as data, from the value the reason was
                    // rendered from; absent on every other outcome
                    // (§FS-005-dispatch.24.2).
                    "hold": run.hold().map(Hold::data),
                }))
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "runs": rows,
                "failed": failed,
                // What the sweep learned about the ceilings it read — a pair
                // written the wrong way round, said where it bites rather
                // than only at a check (§FS-005-dispatch.24).
                "notes": dispatcher.notes(),
                "capacity": {
                    "live": standing.live,
                    "active": standing.active,
                    "parked": standing.parked,
                    "polling": standing.polling,
                    "max_concurrent": standing.max_concurrent,
                    "max_active": standing.max_active,
                },
            }))
            .unwrap_or_else(|_| "null".to_string())
        );
        return exit_code(failed);
    }
    if launched.is_empty() {
        println!("Nothing is due: no work root is waiting for a run.");
    } else {
        for run in launched {
            // One blank line between one root's block and the next, wherever
            // that block's first line lands.
            println!();
            // The header is chosen after the outcome is known and carries
            // that outcome's own verb, so `▶` still means the one thing it
            // means here: a run began (§FS-005-dispatch.24.1).
            let began = match (&run.failed, &run.passed_over) {
                // A launch the runner refused: the refusal heads the block,
                // on the stream an error belongs to.
                (Some(_), _) => {
                    eprintln!("error: {}", run.says());
                    false
                }
                // A root nothing was attempted on: the pass-over heads it.
                (None, Some(_)) => {
                    println!("{}", run.says());
                    false
                }
                // A run began — still going, or over before the launcher
                // returned. Either way `▶` over it is true.
                (None, None) => {
                    println!("▶ {} {}", runtime::label(&config.work), run.root.display());
                    true
                }
            };
            // What made the root due, so a run nobody asked for still says
            // what it is about — and a root that got no run still says what
            // it was about (§FS-005-dispatch.24.1).
            println!("  {}", style.dim(&run.tickets.join(", ")));
            // The started root's own line, beneath its tickets where it has
            // always been; the outcomes that got no run said theirs above.
            if began {
                println!("{}", run.says());
            }
        }
    }
    // Said whenever anything is live, whichever ceilings are configured: the
    // reader who set only `max_concurrent` is the one most likely to be
    // surprised that a slot is a person rather than an agent
    // (§FS-005-dispatch.24).
    if standing.live > 0 {
        println!("\n{}", style.dim(&standing.says()));
    }
    // The ceilings this sweep read, where one of them contradicts another. It
    // is said whether or not anything started, because the reading is what is
    // wrong (§FS-005-dispatch.24).
    for note in dispatcher.notes() {
        println!("note: {}", style.dim(note));
    }
    exit_code(failed)
}

/// `ephor work run --due` above one project, which reports rather than starts
/// (§FS-011-command-line.10).
///
/// The roots come from the sweep's own reading, so what this says would be
/// started is what `--act` would start. Nothing is locked and nothing is
/// written: the sweep's record of failed starts is the act's, and a report
/// that wrote one would be a dry run that was not dry.
fn would_sweep(
    dispatcher: &mut Dispatcher,
    args: &crate::cli::WorkRunArgs,
    projects: &[String],
    excluded: &crate::work::Excluded,
    gate: &crate::scope::Gate,
) -> Result<ExitCode> {
    let style = Style::detect();
    // What the sweep would say, exclusions and rests included: a root it
    // would pass over is reported as passed over rather than as `would-run`,
    // because a report that promised a run the act would not make is a report
    // of a second opinion (§FS-011-command-line.10).
    let due = excluded.mark(dispatcher.due_now(Utc::now(), projects)?);
    if args.json {
        let rows: Vec<serde_json::Value> = due
            .iter()
            .map(|root| {
                stated(serde_json::json!({
                    "root": root.root,
                    "project": root.project,
                    "item": root.item,
                    "tickets": root.tickets,
                    "outcome": match root.passed_over() {
                        Some(_) => "passed-over",
                        None => "would-run",
                    },
                    "reason": root.passed_over(),
                    // Only the holds this report asks: private, excluded,
                    // person, rested, stopped (§FS-005-dispatch.24.2,
                    // §FS-005-dispatch.24.3.2).
                    "hold": root.hold().map(Hold::data),
                }))
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&gated(
                serde_json::json!({
                    "runs": rows,
                    "failed": 0,
                    "notes": dispatcher.notes(),
                }),
                gate
            ))
            .unwrap_or_else(|_| "null".to_string())
        );
        return Ok(ExitCode::SUCCESS);
    }
    if due.is_empty() {
        println!("Nothing is due: no work root is waiting for a run.");
    } else {
        for root in &due {
            match root.passed_over() {
                Some(why) => println!("↷ {} passed over: {why}", root.root.display()),
                None => println!("would run {}", root.root.display()),
            }
            // What made the root due, the same reason the act prints
            // (§FS-005-dispatch.24).
            println!("  {}", style.dim(&root.tickets.join(", ")));
        }
    }
    if let Some(says) = gate.says() {
        println!("{says}");
    }
    for note in dispatcher.notes() {
        println!("note: {}", style.dim(note));
    }
    Ok(ExitCode::SUCCESS)
}

/// The work roots `--except` names, each with the value it was named by
/// (§FS-005-dispatch.24).
///
/// A value is a work root where one is on disk at it, and otherwise the matter
/// the ledger knows by that id — so a driver that knows which item is stuck
/// need not know where its work root is. One that is neither is refused
/// quoting what it held: an exclusion that silently bound nothing would tell a
/// driver its own back-off is working when it is not
/// (§FS-011-command-line.9).
///
/// A work root, not any directory: the realistic mistake is a driver naming
/// the checkout where the root beneath it was meant, and both of those are
/// directories. So the test is the one the sweep itself applies — a root is a
/// directory that declares the machine its plans run under
/// (§FS-005-dispatch.24) — and a directory that is not one falls through to
/// the matter lookup and then to the refusal.
fn excluded(
    dispatcher: &Dispatcher,
    args: &crate::cli::WorkRunArgs,
) -> Result<crate::work::Excluded> {
    let mut named: Vec<(std::path::PathBuf, String)> = Vec::new();
    for value in &args.except {
        let path = crate::paths::resolve_path(value);
        if runtime::plan::WorkRoot::open(&path)
            .ok()
            .flatten()
            .is_some()
        {
            named.push((path, value.clone()));
            continue;
        }
        match dispatcher.ledger.entries.get(value) {
            Some(entry) => named.push((entry.root.clone(), value.clone())),
            None => {
                return Err(registry_error(format!(
                    "--except '{value}' is neither a work root on this machine nor a matter \
                     this ledger knows — `ephor work list` says what it knows."
                )))
            }
        }
    }
    Ok(crate::work::Excluded::of(named))
}

/// A sweep is a success unless a launch actually failed: a root passed over
/// for capacity is an answer, not a failure (§FS-005-dispatch.24).
fn exit_code(failed: usize) -> Result<ExitCode> {
    if failed > 0 {
        return Ok(ExitCode::from(1));
    }
    Ok(ExitCode::SUCCESS)
}

/// What `work forget --done` selects: nothing open in any plan the record
/// says is this matter's, and no plan the record named that nobody could read
/// (§FS-005-dispatch.35). A plan nobody can read is not a finished one, so
/// it is `--missing` that reaches an entry whose laid plan has gone.
///
/// A free function because `work sync` asks the same question before it
/// recommends this verb: the words a report writes about an entry and the
/// verb it names are one decision, and having been two is the defect
/// §FS-005-dispatch.35 is about.
fn done_enough_to_forget(status: &crate::work::WorkStatus) -> bool {
    // A retired placement is still the matter's work: an archived task that
    // is not final, or an archived plan that cannot be read, keeps the entry
    // (§FS-005-dispatch.35.1).
    status.open_tickets() == 0
        && status.unread_workflows == 0
        && status.retired.iter().all(|retired| retired.open == Some(0))
}

/// What `work forget --missing` selects: a plan the record named that nobody
/// could read, and nothing still open beside it (§FS-005-dispatch.35).
///
/// The second half is what keeps the rule `--done` obeys from being escapable
/// through the other verb. Since a matter's work is every plan the record says
/// is its own, one of them being unreadable while another holds a task that is
/// not final would otherwise untrack work that is running — which is the harm
/// this point exists to stop, and the verb it is stopped in does not matter.
/// An entry whose unreadable plan is all it has left is reached exactly as
/// before.
fn missing_enough_to_forget(status: &crate::work::WorkStatus) -> bool {
    status.missing && status.open_tickets() == 0
}

/// Drop ledger entries. Ephor deletes no plan: they are the record of what was
/// done, and ephor deleting a reader's work would be the one irreversible thing
/// in here. What the report says of each entry's plans is read from the plans
/// the record says are the matter's and from the disk (§FS-005-dispatch.35.1):
/// the ones on disk stay, and the ones something else removed were already
/// gone.
fn forget_work(config: &StatusConfig, args: &crate::cli::WorkForgetArgs) -> Result<ExitCode> {
    let mut dispatcher = Dispatcher::load(config)?;
    // What is forgotten is chosen from, and saved over, the ledger as it is on
    // disk under the site's ledger lock (§FS-005-dispatch.4.1).
    let _hold = dispatcher.hold_ledger()?;
    let ids: Vec<String> = dispatcher
        .ledger
        .entries
        .iter()
        .filter(|(id, entry)| {
            if let Some(wanted) = &args.item {
                return *id == wanted;
            }
            let status = dispatcher.status_of(entry, None);
            (args.done && done_enough_to_forget(&status))
                || (args.missing && missing_enough_to_forget(&status))
        })
        .map(|(id, _)| id.clone())
        .collect();
    if ids.is_empty() {
        if args.json {
            println!("{}", serde_json::json!({ "forgot": [] }));
            return Ok(ExitCode::SUCCESS);
        }
        println!("Nothing to forget (pass --item, --done, or --missing).");
        return Ok(ExitCode::SUCCESS);
    }
    let mut forgot: Vec<serde_json::Value> = Vec::new();
    for id in &ids {
        if let Some(entry) = dispatcher.ledger.entries.remove(id) {
            // The plans `--done` and `--missing` read, read for `--item` too,
            // and never the entry's own path in their place
            // (§FS-005-dispatch.35.1). `plan` stays what it always was
            // (§REQ-002-parity.4).
            let left = crate::work::recorded_plans(&entry).left();
            if !args.json {
                println!("{}", forgot_line(id, &left));
            }
            forgot.push(serde_json::json!({ "item": id, "plan": entry.plan, "plans": left }));
        }
    }
    dispatcher.save()?;
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({ "forgot": forgot }))
                .unwrap_or_else(|_| "null".to_string())
        );
    }
    Ok(ExitCode::SUCCESS)
}

/// The prose for one dropped entry, saying of each plan what `plans` says of it
/// in `--json` (§FS-005-dispatch.35.1, §REQ-002-parity.3): one on disk stays at
/// its path, one that is not was already gone, and an entry the reading holds
/// no plan for names no path at all.
fn forgot_line(id: &str, left: &[crate::work::LeftPlan]) -> String {
    let said = |plan: &crate::work::LeftPlan| match (&plan.retired_to, plan.missing) {
        // A retired plan is named where it went (§FS-005-dispatch.35.1).
        (Some(to), false) => format!(
            "was retired to {} (from {}), which stays",
            to.display(),
            plan.plan.display()
        ),
        (Some(to), true) => format!(
            "was retired to {}, which is gone (from {})",
            to.display(),
            plan.plan.display()
        ),
        (None, false) => format!("stays at {}", plan.plan.display()),
        (None, true) => format!("was already gone ({})", plan.plan.display()),
    };
    match left {
        [] => format!("forgot {id} — nothing of it stays: no plan of it is on disk"),
        [plan] => format!("forgot {id} — its plan {}", said(plan)),
        plans => std::iter::once(format!("forgot {id} — its plans:"))
            .chain(plans.iter().map(|plan| format!("  {}", said(plan))))
            .collect::<Vec<_>>()
            .join("\n"),
    }
}
