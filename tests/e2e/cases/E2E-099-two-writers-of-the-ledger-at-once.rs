//! E2E-099: two writers of the ledger at once write it as if one followed the
//! other (§FS-005-dispatch.4.1).
//!
//! Dispatch runs from timers and by hand on one site, so two `ephor work`
//! processes that write the ledger overlap. The second of two sequential
//! dispatches about one matter opens nothing, because the ledger already
//! records the first one's ticket (§FS-005-dispatch.4); the second of two
//! overlapping ones must do the same, rather than deciding against the copy of
//! the ledger it read before the first one saved.
//!
//! The overlap is made deterministic with a barrier inside each process's
//! load-to-save window: each process is handed a ranking file of its own that
//! is a FIFO, and a dispatch or a sync reads its ranking after it has started
//! and before it saves. A writer opening each FIFO learns that its process has
//! reached the read; it holds both there at once where it can, then lets one
//! run to its exit before it lets the other go on. A process that cannot reach
//! its read while the other holds the site's ledger lock is not waited for past
//! a short window — that is the fixed behaviour, and it is let go once the
//! other has exited.
//!
//! Beside the race: a staged write leaves a temporary another writer staged
//! where it was, and a dispatch or sync whose recipe runs itself still starts
//! its run, so the lock a writer holds is never one it then waits on itself
//! (§FS-005-dispatch.24).

#[path = "../support.rs"]
mod support;

use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use serde_json::{json, Value};
use support::*;

const MATTER: &str = "job:alpha";

/// How long a second process is given to reach its barrier while the first
/// holds there. Before the fix both reach it in milliseconds; after it the
/// second is held by the lock and never does until the first has exited.
const RACE_WINDOW: Duration = Duration::from_secs(5);

/// How long any one process is given to reach its barrier or exit when
/// nothing is holding it.
const PATIENCE: Duration = Duration::from_secs(120);

/// The recipe that takes the one matter, needing no checkout, with `extra`
/// merged over it.
fn recipe(extra: Value) -> Value {
    let mut recipe = json!({
        "id": "implement",
        "icon": "*",
        "description": "work the job",
        "when": { "kinds": ["status"] },
        "needs_checkout": false,
        "state": "fix",
        "brief": "Work {title}."
    });
    if let (Some(recipe), Some(extra)) = (recipe.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            recipe.insert(key.clone(), value.clone());
        }
    }
    recipe
}

/// A world watching one matter through a custom-status source, with one
/// recipe that takes it, refreshed so the matter is in the feed.
fn watching(recipe: Value, work: Value) -> World {
    let world = World::new();
    world.stub(
        "status-reporter",
        &answering(
            json!({"v": 1, "matters": [{
                "key": MATTER, "kind": "issue", "title": "Alpha", "state": "open"
            }]}),
            0,
        ),
    );
    let mut work = work;
    work["recipes"] = json!([recipe]);
    world.configure(json!({
        "projects": {PROJECT: {"providers": [{
            "provider": "custom-status", "format": "answer", "command": "status-reporter"
        }]}},
        "work": work
    }));
    world.ephor().args(["refresh", PROJECT]).assert().success();
    world
}

/// A FIFO at `path`, and a writer that opens it: `arrived` says the process
/// reading it has reached its first read, and a send on `release` closes it,
/// which the reader takes as an empty ranking.
struct Barrier {
    arrived: Receiver<()>,
    release: Sender<()>,
}

fn barrier(path: &Path) -> Barrier {
    let status = std::process::Command::new("mkfifo")
        .arg(path)
        .status()
        .expect("mkfifo runs");
    assert!(status.success(), "mkfifo {} failed", path.display());
    let (arrived_tx, arrived) = channel();
    let (release, release_rx) = channel::<()>();
    let path = path.to_path_buf();
    std::thread::spawn(move || {
        // Opening a FIFO for writing blocks until its reader opens it.
        let held = std::fs::OpenOptions::new().write(true).open(&path);
        let _ = arrived_tx.send(());
        let _ = release_rx.recv();
        drop(held);
        // A verb may read its ranking more than once, a sync again when it
        // orders what is due: every later read is answered empty at once.
        loop {
            if std::fs::OpenOptions::new().write(true).open(&path).is_err() {
                break;
            }
        }
    });
    Barrier { arrived, release }
}

/// One `ephor work …` process, its ranking held at a barrier of its own.
struct Writer {
    name: &'static str,
    child: Child,
    barrier: Barrier,
    out: PathBuf,
    err: PathBuf,
}

impl Writer {
    fn finish(mut self) -> (String, std::process::ExitStatus, String, String) {
        let deadline = std::time::Instant::now() + PATIENCE;
        let status = loop {
            if let Some(status) = self.child.try_wait().expect("wait for the writer") {
                break status;
            }
            if std::time::Instant::now() > deadline {
                let _ = self.child.kill();
                panic!("writer {} did not exit within {PATIENCE:?}", self.name);
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let out = std::fs::read_to_string(&self.out).unwrap_or_default();
        let err = std::fs::read_to_string(&self.err).unwrap_or_default();
        (self.name.to_string(), status, out, err)
    }
}

/// Starts `ephor <args>` as writer `name`, its ranking a FIFO of its own:
/// `--ranking` where the verb takes one, and otherwise a site configuration
/// of its own naming it, which is what the configured ranking is read from.
fn start(world: &World, name: &'static str, args: &[&str], ranking_flag: bool) -> Writer {
    let fifo = world.path().join(format!("ranking-{name}"));
    let barrier = barrier(&fifo);
    let out = world.path().join(format!("{name}.out"));
    let err = world.path().join(format!("{name}.err"));
    let mut command = world.ephor_raw();
    command.current_dir(world.path()).args(args);
    if ranking_flag {
        command.args(["--ranking", fifo.to_str().expect("a UTF-8 path")]);
    } else {
        let mut config = read_json(&world.config_path());
        config["work"]["ranking"] = json!(fifo.to_string_lossy());
        let own = world.path().join(format!("status-{name}.json"));
        write_json(&own, &config);
        command.env("EPHOR_STATUS_CONFIG", own);
    }
    let child = command
        .stdin(Stdio::null())
        .stdout(std::fs::File::create(&out).expect("stdout file"))
        .stderr(std::fs::File::create(&err).expect("stderr file"))
        .spawn()
        .expect("ephor starts");
    Writer {
        name,
        child,
        barrier,
        out,
        err,
    }
}

/// Runs two writers of the ledger staggered: both are held inside their
/// load-to-save window at once where they can be, then the first to arrive
/// runs to its exit before the second goes on. Returns both, first first.
fn staggered(
    world: &World,
    args: &[&str],
    ranking_flag: bool,
) -> Vec<(String, std::process::ExitStatus, String, String)> {
    let a = start(world, "A", args, ranking_flag);
    let b = start(world, "B", args, ranking_flag);
    // Whichever reaches its read first is the first writer.
    let (first, second) = loop {
        if a.barrier
            .arrived
            .recv_timeout(Duration::from_millis(10))
            .is_ok()
        {
            break (a, b);
        }
        if b.barrier
            .arrived
            .recv_timeout(Duration::from_millis(10))
            .is_ok()
        {
            break (b, a);
        }
    };
    // Hold the first there while the second reaches its own read, if it can.
    let second_arrived = match second.barrier.arrived.recv_timeout(RACE_WINDOW) {
        Ok(()) => true,
        Err(RecvTimeoutError::Timeout) => false,
        Err(RecvTimeoutError::Disconnected) => panic!("the barrier's writer went away"),
    };
    let _ = first.barrier.release.send(());
    let first = first.finish();
    if !second_arrived {
        second
            .barrier
            .arrived
            .recv_timeout(PATIENCE)
            .expect("the second writer reaches its ranking once the first has exited");
    }
    let _ = second.barrier.release.send(());
    let second = second.finish();
    vec![first, second]
}

/// The one plan about the matter in the project's work root.
fn plan(world: &World) -> (PathBuf, String) {
    let root = world.forest().join("panta");
    let plans: Vec<PathBuf> = std::fs::read_dir(&root)
        .unwrap_or_else(|err| panic!("no work root at {}: {err}", root.display()))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".rhei.md") && name.starts_with("job-alpha"))
        })
        .collect();
    assert_eq!(plans.len(), 1, "one plan about the matter: {plans:?}");
    let text = std::fs::read_to_string(&plans[0]).expect("the plan reads");
    (plans[0].clone(), text)
}

/// The task ids the plan's frontmatter names under `metadata.tasks`, in
/// order and with any repeat kept: a repeat is what rhei refuses.
fn frontmatter_tasks(plan: &str) -> Vec<String> {
    let frontmatter = plan
        .split("\n---\n")
        .nth(1)
        .expect("the plan carries frontmatter");
    let mut tasks = Vec::new();
    let mut in_tasks = false;
    for line in frontmatter.lines() {
        if line == "  tasks:" {
            in_tasks = true;
        } else if in_tasks && line.starts_with("    ") && !line.starts_with("     ") {
            tasks.push(
                line.trim()
                    .trim_end_matches(':')
                    .trim_matches('"')
                    .to_string(),
            );
        } else if in_tasks && !line.starts_with("      ") {
            in_tasks = false;
        }
    }
    tasks
}

/// The task ids the plan's body declares, one per `### Task <id>:` block.
fn task_blocks(plan: &str) -> Vec<String> {
    plan.lines()
        .filter_map(|line| line.strip_prefix("### Task "))
        .filter_map(|rest| rest.split_once(':').map(|(id, _)| id.to_string()))
        .collect()
}

/// The tickets the ledger records for the matter.
fn recorded(world: &World) -> Vec<String> {
    let ledger = read_json(&world.path().join("state/ephor/work.json"));
    ledger["entries"][MATTER]["dispatches"]
        .as_array()
        .map(|dispatches| {
            dispatches
                .iter()
                .filter_map(|dispatch| dispatch["ticket"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Every staging temporary left anywhere under `dir`.
fn temporaries(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return found;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(temporaries(&path));
        } else if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.contains("ephor-tmp") || name.ends_with(".tmp"))
        {
            found.push(path);
        }
    }
    found
}

/// What two writers of one matter must leave, whichever order they ran in:
/// one of them opened the matter's ticket and the other opened nothing, one
/// task block, the ledger recording that ticket, and no temporary.
fn one_ticket(world: &World, writers: &[(String, std::process::ExitStatus, String, String)]) {
    let said = writers
        .iter()
        .map(|(name, status, out, err)| format!("{name}: {status}\n{out}\n{err}"))
        .collect::<Vec<_>>()
        .join("\n---\n");
    for (name, status, _, _) in writers {
        assert!(status.success(), "writer {name} failed:\n{said}");
    }
    let (path, text) = plan(world);
    let blocks = task_blocks(&text);
    let tasks = frontmatter_tasks(&text);
    assert_eq!(
        blocks,
        vec!["implement-1".to_string()],
        "the plan {} holds one task block for one matter, not one per writer \
         (frontmatter tasks {tasks:?}):\n{said}",
        path.display()
    );
    assert_eq!(
        tasks,
        vec!["implement-1".to_string()],
        "the plan's frontmatter names the one ticket once:\n{said}"
    );
    assert_eq!(
        recorded(world),
        vec!["implement-1".to_string()],
        "the ledger records the ticket the plan holds:\n{said}"
    );
    let mut left = temporaries(&world.forest());
    left.extend(temporaries(&world.path().join("state")));
    assert!(
        left.is_empty(),
        "no staging temporary is left behind: {left:?}"
    );
}

/// The control the race is measured against: two dispatches one after the
/// other open the matter's ticket once (§FS-005-dispatch.4).
#[test]
fn two_dispatches_one_after_the_other_open_one_ticket() {
    let world = watching(recipe(json!({})), json!({}));
    for _ in 0..2 {
        world
            .ephor()
            .args(["work", "dispatch", "--project", PROJECT, "--json"])
            .assert()
            .success();
    }
    let (_, text) = plan(&world);
    assert_eq!(task_blocks(&text), vec!["implement-1".to_string()]);
    assert_eq!(frontmatter_tasks(&text), vec!["implement-1".to_string()]);
    assert_eq!(recorded(&world), vec!["implement-1".to_string()]);
}

/// Two dispatches that overlap on the matter leave what two sequential ones
/// leave: the second sees the first's record and opens nothing.
#[test]
#[ignore = "red until #294: a dispatch decides against the ledger it read before another dispatch saved, so both open a ticket; implement removes this"]
fn two_overlapping_dispatches_open_one_ticket() {
    let world = watching(recipe(json!({})), json!({}));
    let writers = staggered(
        &world,
        &["work", "dispatch", "--project", PROJECT, "--json"],
        true,
    );
    one_ticket(&world, &writers);
}

/// The same holds for the sweep a timer runs: two `work sync`s that overlap
/// open the matter the recipe asked to sweep once.
#[test]
#[ignore = "red until #294: a sync decides against the ledger it read before another sync saved, so both open a ticket; implement removes this"]
fn two_overlapping_syncs_open_one_ticket() {
    let world = watching(recipe(json!({"dispatch": "0h"})), json!({}));
    let writers = staggered(
        &world,
        &["work", "sync", "--project", PROJECT, "--json"],
        false,
    );
    one_ticket(&world, &writers);
}

/// A temporary another writer staged beside the ledger or a work-root file is
/// that writer's, mid-write: a dispatch writing the same files stages through
/// names of its own, leaves the other's temporary as it was, and leaves none
/// of its own.
#[test]
#[ignore = "red until #294: the ledger and the plan writer stage through one fixed name, so a dispatch overwrites and renames away a temporary another writer staged; implement removes this"]
fn a_dispatch_leaves_another_writers_staged_temporaries_alone() {
    let world = watching(recipe(json!({})), json!({}));
    // What a dispatch writes, learned from one that ran in a world of its own,
    // so the names below are the files this dispatch will stage.
    let state = world.path().join("state/ephor");
    let root = world.forest().join("panta");
    std::fs::create_dir_all(&state).expect("the state directory");
    std::fs::create_dir_all(&root).expect("the work root");
    let theirs = [
        state.join("work.json.tmp"),
        root.join("index.panta.ephor-tmp"),
        root.join(".gitignore.ephor-tmp"),
    ];
    for path in &theirs {
        std::fs::write(path, "another writer's half-written file\n").expect("stage");
    }
    world
        .ephor()
        .args(["work", "dispatch", "--project", PROJECT, "--json"])
        .assert()
        .success();
    assert_eq!(recorded(&world), vec!["implement-1".to_string()]);
    for path in &theirs {
        assert_eq!(
            std::fs::read_to_string(path).ok().as_deref(),
            Some("another writer's half-written file\n"),
            "the dispatch took over a temporary another writer staged at {}",
            path.display()
        );
    }
    let mut left = temporaries(&world.forest());
    left.extend(temporaries(&world.path().join("state")));
    left.retain(|path| !theirs.contains(path));
    assert!(
        left.is_empty(),
        "the dispatch left a temporary of its own: {left:?}"
    );
}

/// A runner that answers `run` by recording that it was started.
const STARTING_RUNTIME: &str = r#"#!/usr/bin/env bash
set -euo pipefail
verb="$1"; shift
if [ "$verb" = run ] && [ "${1:-}" = --help ]; then
  printf '%s\n' '      --headless  Detach the run'
  exit 0
fi
if [ "$verb" = run ]; then
  printf 'run\n' >> "$HOME/started"
  printf '%s\n' '{"id":"started","status":"finished"}'
fi
exit 0
"#;

/// The lock a writer holds over its reload-to-save is the one a start takes
/// to reserve capacity, so it is let go before the start: a dispatch, and a
/// sync, whose recipe runs itself still start the run rather than wait on
/// themselves. Passes today, and guards the fix against a self-deadlock.
#[test]
fn a_writer_whose_recipe_runs_itself_still_starts_its_run() {
    for args in [
        vec!["work", "dispatch", "--project", PROJECT],
        vec!["work", "sync", "--project", PROJECT],
    ] {
        let world = watching(
            recipe(json!({"autorun": true, "dispatch": "0h"})),
            json!({"runner": "starting-runtime"}),
        );
        world.stub("starting-runtime", STARTING_RUNTIME);
        world
            .ephor()
            .args(&args)
            .timeout(PATIENCE)
            .assert()
            .success();
        assert_eq!(
            recorded(&world),
            vec!["implement-1".to_string()],
            "{args:?}"
        );
        let started = std::fs::read_to_string(world.path().join("started")).unwrap_or_default();
        assert!(
            started.lines().any(|line| line == "run"),
            "`ephor {}` opened the ticket but never started its run",
            args.join(" ")
        );
    }
}
