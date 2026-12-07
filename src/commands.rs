//! The command-line surface for the abilities the screen used to hold alone
//! (§FS-011-command-line, §REQ-002-parity).
//!
//! Presentation only (§AR-009-surfaces.4): every one of these opens the
//! session, calls a reading or a move, and renders what came back — as prose,
//! or as the same answer in JSON. None of them decides anything.

use std::process::ExitCode;

use crate::api::read::Subject;
use crate::api::{offers, views, Session};
use crate::cli::{
    ActionsArgs, ActionsCommand, ActionsListArgs, ActionsOpenArgs, ActionsRunArgs, BranchesArgs,
    BurnArgs, OperationsArgs, ReactArgs, ReplyArgs, SettleArgs, SubjectArgs, ThreadArgs, TickArgs,
};
use crate::error::{registry_error, EphorError, Result};
use crate::feed::config::load_config;
use crate::feed::model::Item;
use crate::feed::render::Style;

mod monitors;

pub use monitors::monitors;

/// The one place a reading becomes standard output. Under `--json` the
/// reading is alone on it; notes and progress belong on the error stream,
/// where they narrate the run without becoming part of it
/// (§FS-011-command-line.7).
fn emit<T: serde::Serialize>(value: &T) {
    println!(
        "{}",
        serde_json::to_string_pretty(value).unwrap_or_else(|_| "null".to_string())
    );
}

/// A move's outcome, printed and turned into an exit code. `1` where it was
/// refused, because a script that reads only the status still learns whether
/// the thing happened (§REQ-002-parity.3).
fn report(outcome: &views::Outcome, json: bool) -> ExitCode {
    if json {
        emit(outcome);
    } else if outcome.ok {
        println!("{}", outcome.says);
    } else {
        eprintln!("{}", outcome.says);
    }
    match outcome.ok {
        true => ExitCode::SUCCESS,
        false => ExitCode::from(1),
    }
}

/// Which matter or branch was named. Refused rather than guessed: a command
/// that acted on the nearest match is a command nobody can script against.
fn subject_of(session: &Session, args: &SubjectArgs) -> Result<Named> {
    match (&args.item, &args.branch, &args.project) {
        (Some(id), None, _) => {
            let item = session.item(id).ok_or_else(|| {
                registry_error(format!(
                    "'{id}' is not in any cached feed — `ephor feed` lists what is."
                ))
            })?;
            Ok(Named::Item(Box::new(item)))
        }
        (None, Some(branch), Some(project)) => Ok(Named::Branch {
            project: project.clone(),
            branch: branch.clone(),
        }),
        (None, None, _) => Err(registry_error(
            "Name what this is about: --item ID, or --project P --branch B.".to_string(),
        )),
        (Some(_), Some(_), _) => Err(registry_error(
            "A matter and a branch are two subjects: pass --item or --branch, not both."
                .to_string(),
        )),
        (None, Some(_), None) => Err(registry_error(
            "--branch needs --project: a branch name alone does not say whose it is.".to_string(),
        )),
    }
}

enum Named {
    Item(Box<Item>),
    Branch { project: String, branch: String },
}

impl Named {
    fn as_subject(&self) -> Subject<'_> {
        match self {
            Named::Item(item) => Subject::Item(item),
            Named::Branch { project, branch } => Subject::Branch { project, branch },
        }
    }
}

/// `ephor actions` (§FS-011-command-line.1). With no subcommand it lists,
/// because that is the question asked far more often than "run this one".
pub fn actions(args: &ActionsArgs) -> Result<ExitCode> {
    match &args.command {
        Some(ActionsCommand::Run(run)) => actions_run(run),
        Some(ActionsCommand::Open(open)) => actions_open(open),
        Some(ActionsCommand::List(list)) => actions_list(list),
        None => actions_list(&ActionsListArgs {
            subject: args.subject.clone(),
            json: args.json,
        }),
    }
}

fn actions_list(args: &ActionsListArgs) -> Result<ExitCode> {
    let config = load_config()?;
    let mut session = Session::open(&config)?;
    let named = subject_of(&session, &args.subject)?;
    let view = session
        .actions(&named.as_subject())
        .map_err(EphorError::Command)?;
    if args.json {
        emit(&view);
        return Ok(ExitCode::SUCCESS);
    }
    let style = Style::detect();
    println!("{}\n", style.bold(&view.title));
    println!("  in {}", view.workspace.display());
    if view.workspace_state != "ready" {
        println!("  the branch workspace is {}", view.workspace_state);
    }
    println!();
    let width = view
        .offers
        .iter()
        .map(|offer| offer.id.chars().count())
        .max()
        .unwrap_or(0);
    for offer in &view.offers {
        // The row says whether it can run before it says what it is: a reader
        // scanning for something to run is scanning this column
        // (§FS-004-quick-actions.2).
        let mark = match offer.gate {
            "ready" => "·",
            "needs-checkout" => "⇣",
            _ => "✗",
        };
        println!(
            "{mark} {:width$}  {} {}",
            offer.id, offer.icon, offer.description
        );
        // What is already going about this row, and the way in — the same mark
        // the screen sets apart, with the same facts, so a program reading the
        // menu cannot start what a person reading it would have opened
        // (§FS-005-dispatch.21, §FS-011-command-line.8).
        if let Some(running) = &offer.running {
            // What it is, how long it has been going, and what it is at —
            // dropping the last where it is the same word as the first, which
            // is what *queued* is (§FS-005-dispatch.21).
            let mut said = vec![running.kind.to_string()];
            // A run's id is how the reader and the runtime agree on which run
            // they mean, so it is said in its own right and not left to be
            // read out of the attach command (§FS-011-command-line.8).
            if let Some(id) = &running.run {
                said.push(format!("run {id}"));
            }
            if let Some(seconds) = running.since_seconds {
                said.push(crate::feed::render::span(seconds));
            }
            if running.says != running.kind {
                said.push(running.says.clone());
            }
            println!("  {:width$}    ▶ {}", "", said.join(" · "));
            let way_in = running
                .log
                .as_ref()
                .map(|log| log.display().to_string())
                .or_else(|| running.attach.clone())
                .or_else(|| running.window.clone())
                // A parked question nothing is standing at is reached in the
                // plan it is written in (§FS-005-dispatch.9).
                .or_else(|| running.plan.as_ref().map(|plan| plan.display().to_string()));
            if let Some(way_in) = way_in {
                println!("  {:width$}      {way_in}", "");
            }
            if let Some(url) = &running.control_url {
                println!("  {:width$}      {url}", "");
            }
            println!("  {:width$}      ephor actions open {}", "", offer.id);
        }
        if let Some(hand) = &offer.hand {
            println!("  {:width$}    → {hand}", "");
        }
        if let Some(refusal) = &offer.refusal {
            println!("  {:width$}    {refusal}", "");
        }
    }
    if !view.roster.is_empty() {
        println!("\n  --hand may name:");
        for hand in &view.roster {
            match &hand.unavailable {
                Some(why) => println!("    {} (unavailable: {why})", hand.id),
                None if hand.efforts.is_empty() => println!("    {}", hand.id),
                None => println!("    {} at {}", hand.id, hand.efforts.join(", ")),
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// `ephor actions open` (§FS-011-command-line.8): the key on a running row as
/// a command (§FS-005-dispatch.21). It follows the log, attaches to the run, or
/// brings the window forward, by the same binding the key uses — and refuses by
/// name where the entry has nothing going.
fn actions_open(args: &ActionsOpenArgs) -> Result<ExitCode> {
    let config = load_config()?;
    let mut session = Session::open(&config)?;
    let named = subject_of(&session, &args.subject)?;
    let subject = named.as_subject();
    let entries = session.menu(&subject).map_err(EphorError::Command)?;
    let entry = entries
        .iter()
        .find(|entry| entry.key() == args.entry)
        .ok_or_else(|| {
            registry_error(format!(
                "No entry called '{}' here. `ephor actions` lists what there is.",
                args.entry
            ))
        })?;
    // Refused by name, not silently: an entry with nothing going is not an
    // entry to open, and a command that quietly did nothing would read exactly
    // like one that worked (§REQ-001-boundary.1).
    let Some(running) = entry.running.clone() else {
        return Ok(report(
            &views::Outcome::refused(format!(
                "Nothing is going about '{}': `ephor actions run {}` starts it.",
                args.entry, args.entry
            )),
            args.json,
        ));
    };
    let watching = match &running {
        // A job's log is text this command prints, and there is no window in
        // it: under a reading the text goes beside the answer rather than into
        // it (§FS-011-command-line.7).
        crate::api::offers::Running::Job { .. } => match args.json {
            true => crate::api::act::Watching::Aside,
            false => crate::api::act::Watching::Terminal,
        },
        // Everything else opens by the same binding the key uses
        // (§FS-005-dispatch.22, §FS-011-command-line.8) — a window of the
        // reader's own where one is bound, and the terminal otherwise.
        _ => session.watching(args.json),
    };
    Ok(report(&session.open_running(&running, watching), args.json))
}

fn actions_run(args: &ActionsRunArgs) -> Result<ExitCode> {
    let config = load_config()?;
    let mut session = Session::open(&config)?;
    let named = subject_of(&session, &args.subject)?;
    let subject = named.as_subject();
    let placed = session.place(&subject).map_err(EphorError::Command)?;
    let entries = session.menu(&subject).map_err(EphorError::Command)?;

    // The freehand row (§FS-005-dispatch.10). It carries no id because there
    // is nothing configured behind it — `--command` is how it is named.
    let mut entry = match (&args.command, &args.entry) {
        (Some(command), _) => {
            let mut freehand = entries
                .iter()
                .find(|entry| entry.is_freehand)
                .cloned()
                .ok_or_else(|| registry_error("Nothing here can run a command".to_string()))?;
            freehand.action.command = command.clone();
            freehand.action.description = command.clone();
            freehand.is_freehand = false;
            freehand
        }
        (None, Some(id)) => entries
            .iter()
            .find(|entry| &entry.key() == id)
            .cloned()
            .ok_or_else(|| {
                registry_error(format!(
                    "No entry called '{id}' here. `ephor actions` lists what there is."
                ))
            })?,
        (None, None) => {
            return Err(registry_error(
                "Name an entry, or pass --command to run one of your own.".to_string(),
            ))
        }
    };

    if let Some(reason) = entry.gate.refusal() {
        return Ok(report(&views::Outcome::refused(reason), args.json));
    }
    // The row that opens the runtime's own workflows is a screen, not a move:
    // on the command line the listing it opens is already a command
    // (§FS-011-command-line.1).
    if entry.is_workflows {
        return Err(registry_error(
            "That row opens the runtime's workflows: `ephor work workflows` lists them, \
             and `ephor work lay` lays one down."
                .to_string(),
        ));
    }
    // Positive duplicate evidence answers before command-only input and
    // confirmation handling, just as it answers before the TUI opens its
    // input screen (§FS-005-dispatch.19, §FS-011-command-line.1).
    if entry.action.workflow.is_some() {
        if let Named::Item(item) = &named {
            if let Some(refusal) = session.repeated_workflow(item, &entry.action.id) {
                return Ok(report(&refusal, args.json));
            }
        }
    }
    // A confirmation that a screen asks with a second keystroke, a command
    // asks with a flag (§FS-006-project-interface.9).
    if entry.action.confirm && !args.yes && !args.dry_run {
        return Err(registry_error(format!(
            "'{}' asks to be confirmed: pass --yes to run it.",
            entry.key()
        )));
    }
    // The pick for this run alone (§FS-005-dispatch.14), spent by the dispatch
    // and remembered by nothing. It answers "who does this work", so an entry
    // that hands none over is refused by name rather than run with the flag
    // quietly dropped: a reader who named a hand and got the default would
    // have no way to tell (§FS-004-quick-actions.2). The same reasoning
    // refuses `--set` on an entry that lays no workflow down.
    let hands_work = entry.action.agent.is_some() || entry.action.workflow.is_some();
    if let Some(hand) = &args.hand {
        if !hands_work {
            return Err(registry_error(format!(
                "--hand says who does a piece of work, and '{}' hands none over: it {}. \
                 `ephor actions --item …` says which entries do.",
                entry.key(),
                match entry.kind() {
                    "checkout" => "makes the branch workspace",
                    "workflows" => "opens the runtime's workflows",
                    _ => "runs a command here",
                }
            )));
        }
        entry.picked =
            Some(crate::work::recipe::HandList::parse(hand).map_err(EphorError::Command)?);
    }
    // The same for the answers a workflow's inputs take (§FS-005-dispatch.19).
    if !args.set.is_empty() && entry.action.workflow.is_none() {
        return Err(registry_error(format!(
            "--set answers a workflow's inputs, and '{}' lays no workflow down.",
            entry.key()
        )));
    }

    // An entry that hands work over is dispatched, and one that lays a
    // workflow down is laid: both go through the path the work screen uses, so
    // nothing they carry is lost on the way (§FS-005-dispatch.4).
    if entry.action.agent.is_some() || entry.action.workflow.is_some() {
        let Named::Item(item) = &named else {
            return Err(registry_error(
                "Work is asked for about a matter, and a branch row has none.".to_string(),
            ));
        };
        return Ok(report(
            &session.hand_over(item, &entry, &args.set, args.dry_run),
            args.json,
        ));
    }

    let about = match &named {
        Named::Item(item) => crate::api::act::About::Item(item.clone()),
        Named::Branch { project, branch } => crate::api::act::About::Branch {
            project: project.clone(),
            branch: branch.clone(),
        },
    };
    let request = crate::api::act::Run {
        about,
        root: placed.root,
        workspace: placed.workspace,
        state: placed.state,
        checkout: session.checkouts.get(subject.project()).cloned(),
        branch: placed.branch,
        entry,
    };
    if args.dry_run {
        return Ok(report(&dry_run_of(&request), args.json));
    }
    // Beneath the terminal where the entry says so, in a window of the
    // reader's own where it asked for one and one is bound, or where the reader
    // asked (§FS-005-dispatch.17, §FS-005-dispatch.22); here otherwise, because
    // a menu entry has always been allowed to *be* the reader's session. Which
    // of the three is the session's answer, so the command and the key cannot
    // disagree (§AR-009-surfaces.1).
    // `--background` is the reader asking for the place outright, and it is
    // *beneath the screen* — never a window, which is where a program somebody
    // types into goes (§FS-005-dispatch.17, §FS-005-dispatch.22).
    let place = match args.background {
        true => crate::api::act::Runs::Beneath,
        false => session.how(&request.entry),
    };
    let outcome = match place != crate::api::act::Runs::Here {
        true => session.start_job(&request, place),
        // Under `--json` the entry's own output goes beside the reading, so
        // that what a program parses is the outcome alone
        // (§FS-011-command-line.7).
        false => session.run_entry(
            &request,
            match args.json {
                true => crate::api::act::Watching::Aside,
                false => crate::api::act::Watching::Terminal,
            },
        ),
    };
    Ok(report(&outcome, args.json))
}

/// What would run, and where — without running it.
///
/// The whole chain, off the same derivation the run itself walks
/// (§AR-009-surfaces.1): an entry that needs the branch workspace runs the
/// checkout first (§FS-004-quick-actions.7) and then runs *in the workspace
/// that checkout is about to create*, not in the one the reader is standing
/// in. A dry run that named one step and the current directory would be
/// answering a different question than the run it is describing, which is the
/// one thing `--dry-run` may never do.
fn dry_run_of(request: &crate::api::act::Run) -> views::Outcome {
    let chain = match request.chain() {
        Ok(chain) => chain,
        Err(refusal) => return views::Outcome::refused(refusal),
    };
    let steps: Vec<views::Step> = chain
        .iter()
        .map(|link| views::Step {
            icon: link.action.icon.clone(),
            description: link.action.description.clone(),
            command: link.action.command.clone(),
            cwd: link.cwd.clone(),
            // A dry run reports the plan, not a verdict on it: nothing was
            // asked of the world, so nothing here has been refused.
            ok: true,
            refusal: None,
        })
        .collect();
    let says = steps
        .iter()
        .map(|step| format!("would run: {} (in {})", step.command, step.cwd.display()))
        .collect::<Vec<_>>()
        .join("\n");
    views::Outcome {
        steps,
        ..views::Outcome::ok(says)
    }
}

/// `ephor branches` (§FS-011-command-line.2).
pub fn branches(args: &BranchesArgs, scope: &crate::scope::Projects) -> Result<ExitCode> {
    let config = load_config()?;
    let session = Session::open_over(&config, scope)?;
    let projects: Vec<String> = match &args.project {
        Some(project) => {
            scope.admit(project)?;
            if !config.projects.contains_key(project) {
                return Err(registry_error(format!(
                    "Project '{project}' has no feed configuration."
                )));
            }
            vec![project.clone()]
        }
        // Already the scoped list: the session was opened over it
        // (§FS-011-command-line.9).
        None => session.projects.clone(),
    };
    let rows: Vec<views::Branch> = projects
        .iter()
        .flat_map(|project| session.branch_rows(project))
        .filter(|row| !args.checked_out || row.checked_out)
        .collect();
    if args.json {
        emit(&rows);
        return Ok(ExitCode::SUCCESS);
    }
    if rows.is_empty() {
        println!("No branches. A project's registry row names them, and ephor finds the rest.");
        return Ok(ExitCode::SUCCESS);
    }
    let width = rows
        .iter()
        .map(|row| row.branch.chars().count())
        .max()
        .unwrap_or(0);
    let owner = rows
        .iter()
        .map(|row| row.project.chars().count())
        .max()
        .unwrap_or(0);
    for row in &rows {
        let mut says: Vec<String> = Vec::new();
        // A distance with no day on it is a claim about now that nothing
        // measured, so every one of them carries its own (§FS-004-quick-actions.6).
        // Said through the one renderer the reused checkout also says it
        // through, so the two surfaces cannot come apart about one directory
        // (§FS-004-quick-actions.7.1).
        if let Some(behind) = row.behind {
            says.push(behind.says(row.main_branch.as_deref().unwrap_or("its base")));
        }
        if let Some(behind) = row.behind_upstream {
            says.push(behind.says(row.published.as_deref().unwrap_or("its published copy")));
        }
        if row.items > 0 {
            says.push(format!("{} here", row.items));
        }
        println!(
            "{} {:owner$}  {:width$}  {}",
            if row.checked_out { "✓" } else { "·" },
            row.project,
            row.branch,
            says.join(" · ")
        );
    }
    Ok(ExitCode::SUCCESS)
}

/// `ephor operations` (§FS-011-command-line.3).
pub fn operations(args: &OperationsArgs) -> Result<ExitCode> {
    if let Some(crate::cli::OperationsCommand::Attach(attach)) = &args.command {
        return operations_attach(attach);
    }
    let config = load_config()?;
    let mut session = Session::open(&config)?;
    let mut board = session.operations();
    if args.live {
        board.operations.retain(|op| op.live);
    }
    if args.json {
        emit(&board);
        return Ok(ExitCode::SUCCESS);
    }
    if let Some(refusal) = &board.refusal {
        eprintln!("note: {refusal}");
    }
    if board.operations.is_empty() {
        println!("Nothing is running — a live run or job appears here on its own.");
        return Ok(ExitCode::SUCCESS);
    }
    for op in &board.operations {
        // A paused run is live, and marked as paused (§FS-005-dispatch.15).
        let marker = match (op.live, op.paused.is_some()) {
            (true, true) => "⏸",
            (true, false) => "▶",
            (false, _) => "✋",
        };
        println!("{marker} {} · {}   {}", op.project, op.id, op.state);
        println!("    {}", op.says);
        // The way in, and the way out shown but never run
        // (§FS-005-dispatch.20, §FS-011-command-line.8).
        if let Some(attach) = &op.attach {
            println!("    watch it:  {attach}");
        }
        if let Some(url) = &op.control_url {
            println!("    control:   {url}");
        }
        if let Some(stop) = &op.stop {
            println!("    stop it:   {stop}");
        }
        for ticket in &op.tickets {
            println!("      {} [{}]  {}", ticket.id, ticket.state, ticket.says);
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// `ephor guide [topic]` (§FS-020-guide): the guide's text, or its view. It
/// needs no site configuration to answer: without one, the runner is the
/// default binding's, which is the one an agent on a fresh machine would get.
pub fn guide(args: &crate::cli::GuideArgs) -> Result<ExitCode> {
    let work = if crate::feed::config::config_path().exists() {
        load_config()?.work
    } else {
        crate::work::recipe::WorkConfig::default()
    };
    let view = crate::api::guide::guide(&work, args.topic.as_deref())?;
    if args.json {
        emit(&view);
        return Ok(ExitCode::SUCCESS);
    }
    print!("{}", view.text);
    if let Some(why) = &view.schemas_unavailable {
        println!("\nNo schemas: {}.", why.trim_end_matches('.'));
    } else if view.schemas.is_some() {
        println!("\n`ephor guide gate --json` carries the request and answer schemas.");
    }
    Ok(ExitCode::SUCCESS)
}

/// `ephor waiting` (§FS-019-waiting.6): the first screen as a command — the
/// same reading, its three sections, the held line and the overview line, in
/// the screen's order. It reads the cache and the disk and writes nothing.
pub fn waiting(args: &crate::cli::WaitingArgs) -> Result<ExitCode> {
    let config = load_config()?;
    let mut session = Session::open(&config)?;
    let view = session.waiting();
    if args.json {
        emit(&view);
        return Ok(ExitCode::SUCCESS);
    }
    let now = chrono::Utc::now();
    let age = |then| crate::feed::render::age(now, then);
    println!("{}", view.header_at(now));
    if view.quiet() {
        println!();
        println!("{}", view.quiet_answer());
        println!("{}", view.decided_line());
    }
    // The workable rung's sentence stands in for the two sections the
    // runtime would have filled (§FS-019-waiting.2).
    let refused = view
        .refusal
        .as_deref()
        .filter(|_| view.on_you.is_empty() && view.running.is_empty());
    println!();
    println!("Waiting on you ({})", view.on_you.len());
    match refused {
        Some(refusal) => println!("  {refusal}"),
        None if view.on_you.is_empty() => println!("  nothing"),
        None => {
            for row in &view.on_you {
                let mark = if row.movable { "✋" } else { "⏳" };
                println!(
                    "  {mark} {} · {}   {}   {}",
                    row.project,
                    row.title,
                    row.says(),
                    row.ticket
                );
                if let Some(matter) = &row.matter {
                    println!("      {matter}");
                }
            }
        }
    }
    println!();
    println!("New ({})", view.new.len());
    if view.new.is_empty() {
        println!("  nothing");
    }
    for row in &view.new {
        let unread = if row.unread { "●" } else { " " };
        // The state and the mark read after the title as on the feed
        // (§FS-019-waiting.1.2).
        let mark = if row.needs_response {
            crate::feed::render::NEEDS_RESPONSE
        } else {
            ""
        };
        println!(
            "  {unread} {:<7} {} · {}{}{}   {}",
            row.kind.label(),
            row.project,
            row.title,
            crate::feed::render::stated(row.state.as_deref()),
            mark,
            age(row.updated_at)
        );
        // The rhei it would be assigned (§FS-019-waiting.7.1).
        println!("      {}   {}", row.proposal.says(), row.id);
    }
    if !view.held.is_empty() {
        println!();
        println!("Held ({})", view.held.len());
        for row in &view.held {
            println!(
                "    {:<7} {} · {}   held by {}",
                row.kind.label(),
                row.project,
                row.title,
                row.label
            );
        }
    }
    println!();
    // The section names the paused runs beside the running ones, each with
    // its count (§FS-019-waiting.1.3.1).
    match view.running_counts(now) {
        (running, 0) => println!("Running ({running})"),
        (running, paused) => println!("Running ({running}) · Paused ({paused})"),
    }
    match refused {
        Some(refusal) => println!("  {refusal}"),
        None if view.running.is_empty() => println!("  nothing"),
        None => {
            for row in &view.running {
                let about = row
                    .matter
                    .as_deref()
                    .or(row.item.as_deref())
                    .unwrap_or("no matter");
                let since = row
                    .started_at
                    .map(age)
                    .map(|age| format!("   {age}"))
                    .unwrap_or_default();
                let marker = match row.paused_at(now) {
                    Some(_) => "⏸",
                    None => "▶",
                };
                println!("  {marker} {} · {about}{since}", row.project);
                // The entry and branch the ledger records, then the root
                // (§FS-019-waiting.1.3).
                let work: Vec<&str> = [&row.entry, &row.branch]
                    .into_iter()
                    .flatten()
                    .map(String::as_str)
                    .collect();
                match work.is_empty() {
                    true => println!("      {}", row.root.display()),
                    false => println!("      {}   {}", work.join("  "), row.root.display()),
                }
                // A run that holds nothing is paused, with what it waits on,
                // or between turns (§FS-019-waiting.1.3.1).
                match row.paused_at(now) {
                    Some(paused) => println!("      {}", paused.says_at(now)),
                    None if row.tickets.is_empty() => println!("      between turns"),
                    None => {}
                }
                for ticket in &row.tickets {
                    let state = ticket.state.as_deref().unwrap_or("?");
                    println!("      {} [{state}]  {}", ticket.ticket, ticket.title);
                }
                if let Some(attach) = &row.attach {
                    println!("      watch it:  {attach}");
                }
            }
        }
    }
    // What processing laid that waits for a slot (§FS-019-waiting.7.6).
    if let Some(queued) = view.queued_line() {
        println!("  {queued}");
    }
    println!();
    if let Some(adopt) = &view.adopt {
        println!("{adopt}");
    }
    println!("{}", view.overview_line());
    Ok(ExitCode::SUCCESS)
}

/// `ephor work process` (§FS-019-waiting.7.2, §FS-019-waiting.7.5): the
/// Waiting screen's processing move as a command — one matter by `--item`,
/// or every unambiguous one by `--all`, which above one project prints its
/// preview unless `--act` was given (§FS-011-command-line.10).
pub fn process(
    config: &crate::feed::config::StatusConfig,
    args: &crate::cli::WorkProcessArgs,
    projects: &[String],
    gate: &crate::scope::Gate,
) -> Result<ExitCode> {
    let mut session = Session::open(config)?;
    let view = match &args.item {
        Some(id) => {
            let item = matter(&session, id)?;
            let row = session.process(&item, args.entry.as_deref(), &args.set, args.dry_run);
            views::Processing {
                dry_run: args.dry_run,
                processed: vec![row],
                left: Vec::new(),
                gated: false,
                says: None,
            }
        }
        None => {
            let mut view = session.process_all(projects, args.dry_run || gate.holds());
            if let Some(says) = gate.says() {
                view.gated = true;
                view.says = Some(says.to_string());
            }
            view
        }
    };
    // One matter refused is a failure; a sweep that leaves rows for the
    // reader is not (§REQ-002-parity.3).
    let failed = args.item.is_some() && view.processed.iter().any(|row| !row.ok);
    if args.json {
        emit(&view);
    } else {
        print_processing(&view, args.item.is_some());
    }
    Ok(match failed {
        true => ExitCode::from(1),
        false => ExitCode::SUCCESS,
    })
}

/// Prose for [`process`]: each matter, the entry, and what the move said.
fn print_processing(view: &views::Processing, one: bool) {
    let style = Style::detect();
    if !one {
        let verb = match view.dry_run {
            true => "would process",
            false => "processed",
        };
        let noun = match view.processed.len() {
            1 => "new matter",
            _ => "new matters",
        };
        println!("{verb} {} {noun}", view.processed.len());
    }
    for row in &view.processed {
        let mark = match row.ok {
            true => "✓",
            false => "✗",
        };
        let line = format!("{mark} {} · {}", row.item, row.title);
        let says = match row.entry.is_empty() {
            true => row.says.clone(),
            false => format!("{} · {}", row.entry, row.says),
        };
        match (row.ok, one) {
            (false, true) => {
                eprintln!("{line}");
                eprintln!("    {}", says.replace('\n', "\n    "));
            }
            _ => {
                println!("{line}");
                println!("    {}", says.replace('\n', "\n    "));
            }
        }
        for answer in &row.answers {
            println!(
                "      {}  {}",
                answer.input,
                style.dim(&match answer.shown.is_empty() {
                    true => format!("({})", answer.from),
                    false => format!("{}  ({})", answer.shown, answer.from),
                })
            );
        }
        if let Some(plan) = &row.plan {
            println!("      {}", style.dim(&plan.display().to_string()));
        }
    }
    if !view.left.is_empty() {
        println!("left for you ({})", view.left.len());
        for row in &view.left {
            println!(
                "  · {} · {}   {}",
                row.item,
                row.title,
                style.dim(&row.says)
            );
        }
    }
    if let Some(says) = &view.says {
        println!("{says}");
    }
}

/// `ephor work dismiss` (§FS-019-waiting.7.4): the record that a matter needs
/// no rhei, with the reader's reason.
pub fn dismiss(
    config: &crate::feed::config::StatusConfig,
    args: &crate::cli::WorkDismissArgs,
) -> Result<ExitCode> {
    let mut session = Session::open(config)?;
    let item = matter(&session, &args.item)?;
    Ok(report(&session.dismiss(&item, &args.reason), args.json))
}

/// `ephor operations attach` (§FS-011-command-line.8): the board's own key as
/// a command. It watches; it starts nothing and stops nothing
/// (§FS-005-dispatch.15).
fn operations_attach(args: &crate::cli::OperationsAttachArgs) -> Result<ExitCode> {
    let config = load_config()?;
    let mut session = Session::open(&config)?;
    // The root the run is on, where this board still shows it — only somewhere
    // for the surface to start from, since a run is reached by its id.
    let board = session.operations();
    let root = board
        .operations
        .iter()
        .find(|op| op.run.as_deref() == Some(args.run.as_str()))
        .and_then(|op| op.root.clone())
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    // Attaching goes to a window where one is bound, by the same binding the
    // board's own key uses (§FS-005-dispatch.22, §FS-011-command-line.8).
    let watching = session.watching(args.json);
    Ok(report(
        &session.attach_run(&root, &args.run, watching),
        args.json,
    ))
}

/// The matter a conversation command was aimed at.
fn matter(session: &Session, id: &str) -> Result<Item> {
    session.item(id).ok_or_else(|| {
        registry_error(format!(
            "'{id}' is not in any cached feed — `ephor feed` lists what is."
        ))
    })
}

/// `ephor thread` (§FS-011-command-line.4).
pub fn thread(args: &ThreadArgs) -> Result<ExitCode> {
    let config = load_config()?;
    let session = Session::open(&config)?;
    let item = reply_matter(&session, &args.item)?;
    let view = session.conversation(&item).view(&item);
    if args.json {
        emit(&view);
        return Ok(ExitCode::SUCCESS);
    }
    let style = Style::detect();
    println!("{}\n", style.bold(&view.title));
    if view.messages.is_empty() {
        println!("Nothing has been said on this matter that ephor recorded.");
    }
    for (index, message) in view.messages.iter().enumerate() {
        let when = match message.at {
            Some(at) => format!("  {}", at.format("%b %-d %H:%M")),
            None => String::new(),
        };
        // The number is the address a move takes (§REQ-002-parity.2), so it
        // leads the line rather than trailing it.
        let box_glyph = match &message.task {
            Some(task) if task.resolved => "☑ ",
            Some(_) => "☐ ",
            None => "",
        };
        println!("[{index}] {box_glyph}{}{when}", style.bold(&message.author));
        for line in message.text.lines() {
            println!("    {line}");
        }
        // Every file, each on its own line under the words; a file sent with
        // no words is its line alone (§FS-011-command-line.4).
        for file in message.attachments.iter().flatten() {
            println!("    attached: {}", file.shown());
        }
        for reaction in &message.reactions {
            println!(
                "    {} {} ({})",
                reaction.emoji,
                reaction.users.len(),
                reaction.users.join(", ")
            );
        }
        println!();
    }
    if let Some(draft) = &view.draft {
        println!("{}", style.bold("── a run drafted this reply, unsent ──"));
        for line in draft.text.lines() {
            println!("    {line}");
        }
        if let Some(target) = &draft.target {
            println!("\n    Bound thread {} target: {target}", draft.thread);
        }
        if let Some(reason) = &draft.stale_reason {
            println!("\n    {reason}");
        }
        let stale = draft.redraft.is_some() || draft.redraft_refused.is_some();
        if stale {
            println!();
            for line in stale_lines(&view.item, draft, &draft.since) {
                match line.is_empty() {
                    true => println!(),
                    false => println!("    {line}"),
                }
            }
        }
        match draft.sendable {
            true => println!("\n    `ephor reply {}` sends it.", view.item),
            // The ways on above already say where the words are.
            false if stale => {}
            false
                if draft.stale_reason.is_some()
                    || view.pending_reply.is_some()
                    || view.reply_error.is_some() =>
            {
                println!("\n    Copy or edit the words at {}.", draft.path.display())
            }
            // A stated degrade, not a failure (§REQ-001-boundary.1): the words
            // are still here, and this says where they sit.
            false => println!(
                "\n    This channel declared no way to send it — the words are at {}",
                draft.path.display()
            ),
        }
    }
    if let Some(pending) = &view.pending_reply {
        println!(
            "\n── saved reply ({}) ──\n    Target: {}\n\n{}",
            pending.status,
            pending
                .target
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            pending.text
        );
        if let Some(note) = &pending.note {
            println!("{note}");
        }
        if let Some(reason) = &pending.reason {
            println!("{reason}");
        }
        if pending.retry {
            println!("Retry saved send: `ephor reply {}`", view.item);
        } else if !pending.resolutions.is_empty() {
            println!(
                "Check the channel and resolve: `ephor reply {} --resolve sent|not-sent`",
                view.item
            );
        } else {
            println!("Saved recovery is refused; check the channel and original binding.");
        }
    }
    if let Some(error) = &view.reply_error {
        println!("{error}");
    }
    for diagnostic in &view.reply_diagnostics {
        println!("{diagnostic}");
    }
    Ok(ExitCode::SUCCESS)
}

/// `ephor react` (§FS-011-command-line.4). The three moves inside a
/// conversation take `--json` like every other move: these are the moves the
/// command line exists for — a runtime that can read a feed but cannot post
/// the reply its own run drafted holds half a tool (§REQ-002-parity).
pub fn react(args: &ReactArgs) -> Result<ExitCode> {
    let config = load_config()?;
    let session = Session::open(&config)?;
    let item = matter(&session, &args.item)?;
    Ok(report(
        &session.react(&item, args.message, &args.content),
        args.json,
    ))
}

/// `ephor tick` (§FS-004-quick-actions.5).
pub fn tick(args: &TickArgs) -> Result<ExitCode> {
    let config = load_config()?;
    let session = Session::open(&config)?;
    let item = matter(&session, &args.item)?;
    Ok(report(&session.tick(&item, args.message), args.json))
}

/// `ephor reply` (§FS-005-dispatch.13).
pub fn reply(args: &ReplyArgs) -> Result<ExitCode> {
    let config = load_config()?;
    let session = Session::open(&config)?;
    let item = reply_matter(&session, &args.item)?;
    let words = match args.words.is_empty() {
        true => None,
        false => Some(args.words.join(" ")),
    };
    // A dry run is a reading of what the move would do, so it is the move with
    // the post left out rather than a second description of it: `ok` means it
    // would go out, and `says` carries the words themselves
    // (§REQ-002-parity.3). Assembling the answer here instead reported success
    // on a channel that declares no way to reply — the one thing a flag
    // documented as "the reading a program checks before letting the move
    // happen" may never do.
    let sending = match args.dry_run {
        true => crate::api::act::Sending::Dry,
        false => crate::api::act::Sending::Now,
    };
    let outcome = match args.resolve {
        Some(resolution) => session.resolve_reply(&item, words.as_deref(), resolution, sending),
        None => session.reply(&item, words.as_deref(), sending),
    };
    let code = report(&outcome, args.json);
    // A stale draft's refusal prints the review and the ways on under its
    // reason, as the reading does (§FS-011-command-line.4); `--json` carries
    // the review as `since` instead.
    if !outcome.ok && !args.json && words.is_none() && args.resolve.is_none() {
        let draft = session
            .conversation(&item)
            .view(&item)
            .draft
            .filter(|draft| {
                draft.stale_reason.as_deref() == Some(outcome.says.as_str())
                    && (draft.redraft.is_some() || draft.redraft_refused.is_some())
            });
        if let Some(draft) = draft {
            eprintln!();
            for line in stale_lines(&item.id, &draft, &outcome.since) {
                eprintln!("{line}");
            }
        }
    }
    Ok(code)
}

/// What a stale draft is shown against, and its two ways on: the command that
/// drafts it again or why none is offered, and the person's own words
/// (§FS-005-dispatch.13.2, §FS-011-command-line.4). One rendering for the
/// reading and the refusal, so both say the same lines. The path is the one
/// the request recorded, as recorded.
fn stale_lines(item: &str, draft: &views::Draft, since: &[crate::replies::Since]) -> Vec<String> {
    let mut lines = Vec::new();
    if !since.is_empty() {
        lines.push("Since the draft:".to_string());
        lines.extend(
            since
                .iter()
                .flat_map(crate::replies::Since::lines)
                .map(|line| format!("  {line}")),
        );
        lines.push(String::new());
    }
    match (&draft.redraft, &draft.redraft_refused) {
        (Some(redraft), _) => lines.push(format!("Draft it again: `{}`", redraft.command)),
        (None, Some(why)) => lines.push(why.clone()),
        (None, None) => {}
    }
    lines.push(format!(
        "Or type your own: `ephor reply {item} '<words>'` — the old words stay at {}",
        draft.path.display()
    ));
    lines
}

/// `ephor settle` (§FS-011-command-line.4): the move `s` makes, with the
/// dry run the move stopped one call short rather than a description of it.
pub fn settle(args: &SettleArgs) -> Result<ExitCode> {
    let config = load_config()?;
    let mut session = Session::open(&config)?;
    let item = matter(&session, &args.item)?;
    let sending = match args.dry_run {
        true => crate::api::act::Sending::Dry,
        false => crate::api::act::Sending::Now,
    };
    Ok(report(&session.settle(&item, sending), args.json))
}

/// Saved unresolved rows remain addressable through both conversation commands
/// (§FS-001-forge-interface.9, §FS-011-command-line.4).
fn reply_matter(session: &Session, id: &str) -> Result<Item> {
    session
        .reply_item(id)?
        .ok_or_else(|| registry_error(format!("'{id}' is not in any cached feed or saved reply")))
}

/// Kept beside the rest so a surface never reaches past the API for the one
/// name a freehand entry answers to (§AR-009-surfaces.5).
pub const FREEHAND: &str = offers::FREEHAND_ID;

/// A name that fits its column. The reading is a table, and a key long enough
/// to push the numbers out of line is a table nobody can read down.
fn clipped(name: &str, width: usize) -> String {
    match name.chars().count() > width {
        true => format!("{}…", name.chars().take(width - 1).collect::<String>()),
        false => name.to_string(),
    }
}

/// How many live sessions the prose form lists before it says how many more
/// there are. `--json` is never cut: a program reads every row.
const STRIP: usize = 6;

/// `ephor burn` (§FS-013-burn.8): what this machine is spending on agents.
///
/// It refreshes the store before reading it, and only where the store has
/// gone stale (§FS-013-burn.8). That is reading local files the agent tools
/// were writing anyway, not a fetch — `refresh` is still the only verb that
/// asks the world (§FS-001-forge-interface.7).
pub fn burn(args: &BurnArgs) -> Result<ExitCode> {
    let config = load_config()?;
    let mut session = Session::open(&config)?;
    session.burn_refresh(args.rescan);
    let reading = session.burn(args.window, args.by);
    if args.json {
        emit(&reading);
        return Ok(ExitCode::SUCCESS);
    }
    use crate::burn::render;
    let spans: Vec<u64> = reading.now.spans.iter().map(|span| span.tokens).collect();
    println!(
        "Burn · {} · by {} · {} lens",
        reading.window, reading.by, reading.lens
    );
    println!(
        "now  {:<12}  {}",
        render::rate(reading.now.rate),
        render::spark(&spans)
    );
    // The busiest sessions, and then how many more there are. Prose is read by
    // a person and a machine running two dozen agents at once would otherwise
    // bury the table under the strip that introduces it; `--json` is read by a
    // program and carries every row.
    for row in reading.now.live.iter().take(STRIP) {
        println!(
            "  {:<22} {:<14} {:>10}  live{}",
            row.model,
            row.project,
            render::rate(row.rate),
            if row.subagent { " · sub-agent" } else { "" }
        );
    }
    if let Some(rest) = reading.now.live.len().checked_sub(STRIP).filter(|n| *n > 0) {
        println!("  and {rest} more going — `--json` has every one");
    }
    println!();
    println!(
        "  {:<28} {:>9} {:>9} {:>9} {:>9}  {}",
        reading.by, "in", "out", "cache-r", "cache-w", "cost"
    );
    for row in &reading.groups {
        let named = match &row.detail {
            Some(detail) => format!("{} ({detail})", row.key),
            None => row.key.clone(),
        };
        println!(
            "  {:<28} {:>9} {:>9} {:>9} {:>9}  {}",
            clipped(&named, 28),
            render::tokens(row.spend.input),
            render::tokens(row.spend.output),
            render::tokens(row.spend.cache_read),
            render::tokens(row.spend.cache_write),
            render::cost(row.spend.cost_usd),
        );
    }
    println!(
        "  {:<28} {:>9} {:>9} {:>9} {:>9}  {}",
        "total",
        render::tokens(reading.totals.input),
        render::tokens(reading.totals.output),
        render::tokens(reading.totals.cache_read),
        render::tokens(reading.totals.cache_write),
        render::cost(reading.totals.cost_usd),
    );
    // What the lens could not measure is part of the reading, never a low
    // number left to be read as a fact (§FS-013-burn.2).
    if let Some(says) = &reading.says {
        println!();
        println!("note: {says}");
    }
    Ok(ExitCode::SUCCESS)
}
