//! The world an e2e case runs in: a temp forest, a registry row, a site
//! configuration, and a `PATH` of stubs (§AR-002-summons.1).
//!
//! Every case builds its own world and throws it away, so nothing here reads
//! the machine it runs on: the registry, the feed cache, the home directory and
//! everything a summons can reach are inside one temporary directory. That is
//! what makes a case a scenario rather than a test of this laptop — and it is
//! the same isolation §REQ-001-boundary.2 asks of ephor itself, which takes a
//! checkout and its own configuration and nothing else.
//!
//! The bindings are stubs, and deliberately so (§FS-001-forge-interface.2,
//! §FS-006-project-interface.3): a forge, a check verb, a gate and a runtime
//! are commands ephor summons, so a shell script standing in for one exercises
//! the whole seam without a forge, a CI system, or an agent runtime being
//! anywhere near the test.

// Each case is its own test binary and uses the part of this world it needs;
// the rest would read as dead code under `RUSTFLAGS=-D warnings`.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

// The one helper under `tests/` that builds `git` and `ephor` without git's
// repository variables, and `ephor` without its own flag spellings
// (§REQ-003-test-isolation.3.4, §REQ-003-test-isolation.4.4). A binary that
// uses only part of it would warn about the rest.
#[path = "../shared/git_env.rs"]
mod git_env;
#[allow(unused_imports)]
pub use git_env::{ephor_command, git_command, remove_git_variables};

// A case re-run with the caller's flag spellings exported (§REQ-003-test-isolation.4).
#[path = "../shared/flag_spellings.rs"]
mod flag_spellings;
#[allow(unused_imports)]
pub use flag_spellings::holds_with_the_callers_flag_spellings;

/// The project every case watches. One id, so a case reads as a story about a
/// project rather than as a fixture with names in it.
pub const PROJECT: &str = "demo";

pub struct World {
    dir: tempfile::TempDir,
}

impl World {
    /// A world with a forest on disk, an empty registry row for it, and a
    /// configuration that watches nothing yet. A case adds what it is about.
    pub fn new() -> World {
        // The world is built inside a base directory the operating system has
        // already resolved. macOS hands out `/var/folders/…` temporary
        // directories that are really `/private/var/…`, and a summoned shell
        // prints the second spelling as its `$PWD` — so a case asserting that
        // a runtime ran from the checkout compared two spellings of the same
        // directory and failed on macOS alone, which says nothing about the
        // behaviour it was written to pin down.
        let mut base = std::env::temp_dir();
        if !cfg!(windows) {
            if let Ok(resolved) = base.canonicalize() {
                base = resolved;
            }
        }
        let dir = tempfile::Builder::new()
            .tempdir_in(base)
            .expect("a temporary world");
        let world = World { dir };
        fs::create_dir_all(world.forest()).expect("the forest root");
        fs::create_dir_all(world.path().join("fakebin")).expect("a PATH of stubs");
        fs::write(
            world.path().join("agents.tmpl"),
            "# AGENTS.md\n\n{summary}\n",
        )
        .expect("the AGENTS template the registry schema asks for");
        world.register(json!({}));
        world.configure(json!({}));
        world
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    /// The forest root: where the project is on disk, and the only thing a
    /// verb, a gate or a store is read from (§REQ-001-boundary.2).
    pub fn forest(&self) -> PathBuf {
        self.path().join(PROJECT)
    }

    pub fn registry_path(&self) -> PathBuf {
        self.path().join("workspaces.json")
    }

    pub fn config_path(&self) -> PathBuf {
        self.path().join("status.json")
    }

    /// Write the registry, with `row` merged over the minimum a project row
    /// needs. The row is where a person's authority lives: it says where the
    /// project is and how much of its manifest to believe
    /// (§FS-006-project-interface.2).
    pub fn register(&self, row: Value) {
        let mut project = json!({
            "id": PROJECT,
            "type": "monorepo",
            "display_name": "Demo",
            "root": self.forest().to_string_lossy(),
            "main_branch": "main",
            "branches": []
        });
        merge(&mut project, row);
        let registry = json!({
            "project_types": [{
                "id": "monorepo",
                "layout": "monorepo",
                "repos": [{
                    "id": "repo",
                    "path": ".",
                    "role": "Repository root",
                    "required": true,
                    "update_mode": "branch",
                    "default_branch": "{branch}"
                }],
                "agents": {
                    "template": self.path().join("agents.tmpl").to_string_lossy(),
                    "structure_intro": "This project uses a single repository root:",
                    "summary_template": "This project root tracks `{display_name}` on branch `{branch}`."
                }
            }],
            "hook_sets": [],
            "projects": [project]
        });
        write_json(&self.registry_path(), &registry);
    }

    /// Write the site configuration, with `config` merged over defaults that
    /// keep a case fast and offline.
    pub fn configure(&self, config: Value) {
        let mut settings = json!({
            "defaults": { "ttl_seconds": 600, "provider_timeout_seconds": 10 },
            "projects": { PROJECT: { "providers": [] } }
        });
        merge(&mut settings, config);
        write_json(&self.config_path(), &settings);
    }

    /// Declare an organization and put the project inside it. Which
    /// organization a project belongs to is the registry's to say and is said
    /// nowhere else, which is what lets a ceiling be written over the grouping
    /// (§FS-005-dispatch.24).
    pub fn organize(&self, id: &str, name: &str) {
        let mut registry = self.registry_doc();
        registry["organizations"] = json!([{ "id": id, "name": name }]);
        registry["projects"][0]["organization"] = json!(id);
        write_json(&self.registry_path(), &registry);
    }

    /// The registry as ephor reads it — for the parts of a scenario that ask
    /// the library a question the command line has no surface for.
    pub fn registry_doc(&self) -> Value {
        read_json(&self.registry_path())
    }

    /// An executable on the world's `PATH`. This is how a forge extension, a
    /// vendor CLI, or an agent runtime is installed for a case: ephor looks
    /// each of them up by name, so a name found first is the implementation.
    pub fn stub(&self, name: &str, body: &str) -> PathBuf {
        let path = self.path().join("fakebin").join(name);
        executable(&path, body);
        path
    }

    /// A file in the forest, named relative to its root.
    pub fn file(&self, relative: &str, body: &str) -> PathBuf {
        let path = self.forest().join(relative);
        fs::create_dir_all(path.parent().expect("a parent directory")).expect("make the directory");
        fs::write(&path, body).expect("write the file");
        path
    }

    /// A runnable file in the forest — a check verb, a gate verb, or anything
    /// else the project binds to a path of its own.
    pub fn script(&self, relative: &str, body: &str) -> PathBuf {
        let path = self.file(relative, body);
        set_executable(&path);
        path
    }

    /// The project's own manifest, at the forest root
    /// (§FS-006-project-interface.2).
    pub fn manifest(&self, manifest: Value) -> PathBuf {
        self.file(
            "ephor.json",
            &(serde_json::to_string_pretty(&manifest).expect("a manifest serializes") + "\n"),
        )
    }

    /// `ephor`, as a person runs it, in this world: its home, its registry,
    /// its site configuration and its stubs ahead of `PATH`, with nothing of
    /// git's repository variables or of ephor's own flag spellings from
    /// whoever ran the suite (§REQ-003-test-isolation.3.3,
    /// §REQ-003-test-isolation.4).
    pub fn ephor(&self) -> assert_cmd::Command {
        assert_cmd::Command::from_std(self.ephor_raw())
    }

    /// The same binary in the same world, as a plain command — for a case that
    /// has to point its streams somewhere, the way ephor points a job
    /// supervisor's at the job's log (§FS-005-dispatch.17).
    pub fn ephor_raw(&self) -> std::process::Command {
        let mut command = ephor_command();
        command
            .env(
                "PATH",
                format!(
                    "{}:{}",
                    self.path().join("fakebin").to_string_lossy(),
                    std::env::var("PATH").unwrap_or_default()
                ),
            )
            .env("HOME", self.path())
            .env("XDG_STATE_HOME", self.path().join("state"))
            .env("EPHOR_REGISTRY", self.registry_path())
            .env("EPHOR_STATUS_CONFIG", self.config_path());
        command
    }

    /// The cached feed, which is what a refresh left behind and every surface
    /// reads (§AR-008-pipeline.1).
    pub fn feed(&self) -> Value {
        self.feed_of(PROJECT)
    }

    /// The cached feed of one home: a project, or the `unattributed` bucket a
    /// site-wide source's findings land in when nothing claimed them
    /// (§FS-008-attribution.4).
    pub fn feed_of(&self, home: &str) -> Value {
        read_json(
            &self
                .path()
                .join("state/ephor/feed")
                .join(format!("{home}.json")),
        )
    }

    /// Every matter in the cached feed, whichever source reported it.
    pub fn matters(&self) -> Vec<Value> {
        self.matters_in(PROJECT)
    }

    /// Every matter one home's cached feed holds, whichever source reported it.
    pub fn matters_in(&self, home: &str) -> Vec<Value> {
        self.feed_of(home)["providers"]
            .as_object()
            .map(|providers| {
                providers
                    .values()
                    .filter_map(|slot| slot["matters"].as_array())
                    .flatten()
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Whether the feed holds a matter with this key at all — for a scenario
    /// whose point is that something is *not* there.
    pub fn has_matter(&self, key: &str) -> bool {
        self.has_matter_in(PROJECT, key)
    }

    pub fn has_matter_in(&self, home: &str, key: &str) -> bool {
        self.matters_in(home)
            .iter()
            .any(|matter| matter["key"] == key || matter["id"] == key)
    }

    /// The matter with this key, or a panic naming what was there instead —
    /// a scenario that cannot find its subject has to say what it saw.
    pub fn matter(&self, key: &str) -> Value {
        self.matter_in(PROJECT, key)
    }

    pub fn matter_in(&self, home: &str, key: &str) -> Value {
        let matters = self.matters_in(home);
        matters
            .iter()
            .find(|matter| matter["key"] == key || matter["id"] == key)
            .cloned()
            .unwrap_or_else(|| {
                let keys: Vec<&str> = matters
                    .iter()
                    .filter_map(|matter| matter["key"].as_str())
                    .collect();
                panic!("no matter {key} in the {home} feed; it holds {keys:?}")
            })
    }

    pub fn read(&self, relative: &str) -> String {
        let path = self.path().join(relative);
        fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()))
    }
}

/// A shell script that writes an answer envelope and exits with `code`
/// (§FS-006-project-interface.3, §FS-006-project-interface.4). Every stub verb
/// in the cases is built from this: the contract is exit code plus the file
/// `$EPHOR_ANSWER` names, and nothing else.
pub fn answering(envelope: Value, code: i32) -> String {
    format!(
        "#!/usr/bin/env bash\nset -euo pipefail\ncat > \"$EPHOR_ANSWER\" <<'ENVELOPE'\n{}\nENVELOPE\nexit {code}\n",
        serde_json::to_string_pretty(&envelope).expect("an envelope serializes")
    )
}

pub fn read_json(path: &Path) -> Value {
    let text =
        fs::read_to_string(path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    serde_json::from_str(&text)
        .unwrap_or_else(|err| panic!("{} is not JSON: {err}", path.display()))
}

pub fn write_json(path: &Path, value: &Value) {
    fs::write(
        path,
        serde_json::to_string_pretty(value).expect("the fixture serializes"),
    )
    .unwrap_or_else(|err| panic!("write {}: {err}", path.display()));
}

/// The JSON a command printed with `--json`, which is the shape a workflow or
/// another program reads.
pub fn json_of(output: &std::process::Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|err| {
        panic!(
            "stdout is not JSON: {err}\n{}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

/// The same, held to the shape the command publishes (§REQ-002-parity.4).
///
/// A schema nobody validates against is a declaration rather than a contract:
/// the lists in `src/api/schema.rs` only ever asked whether a *name* appeared in
/// the document, which a schema describing something else entirely passes. This
/// is what makes the published shapes true of what the commands print — every
/// `--json` a case reads goes through here, so a field that changed type, a
/// required field that stopped being printed, or a shape declared an object
/// while the command prints an array fails the case that reads it.
pub fn shaped(shape: &str, output: &std::process::Output) -> Value {
    let value = json_of(output);
    let problems = ephor::api::schema::holds(shape, &value);
    assert!(
        problems.is_empty(),
        "`--json` printed something the published '{shape}' shape does not describe:\n  {}\n\
         Either the command prints the wrong thing or assets/ephor-views.schema.json \
         declares the wrong thing — one of them is untrue.\n{}",
        problems.join("\n  "),
        serde_json::to_string_pretty(&value).unwrap_or_default()
    );
    value
}

fn executable(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().expect("a parent directory")).expect("make the directory");
    fs::write(path, body).unwrap_or_else(|err| panic!("write {}: {err}", path.display()));
    set_executable(path);
}

fn set_executable(path: &Path) {
    #[cfg(not(unix))]
    let _ = path;
    // The exec bit is a Unix thing, and so is the type that sets it.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(path).expect("stat the script").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(path, permissions).expect("make it runnable");
    }
}

/// Wait until a stand-in this process just wrote can be executed, for one a
/// case binds by path and ephor then runs inside a shell, where nothing could
/// wait.
///
/// While the file was open for writing, a child another test thread forked
/// inherited that descriptor, and until the child reaches its own `exec` every
/// `exec` of the file fails with `ETXTBSY`. Executing it once here, retrying
/// that error 20 x 5 ms as the library's own `settle_executable` does, settles
/// it for good: nothing writes the file again. Run with no arguments, so a
/// stand-in settled here must do nothing a case observes when given none; its
/// output is discarded and its exit code ignored.
pub fn settle(path: &Path) {
    for _ in 0..20 {
        let probe = std::process::Command::new(path)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        match probe {
            Err(err) if err.raw_os_error() == Some(26) => {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            _ => return,
        }
    }
}

/// Deep-merge `overlay` into `base`, so a case states only the fields its
/// scenario is about.
fn merge(base: &mut Value, overlay: Value) {
    match (base, overlay) {
        (Value::Object(base), Value::Object(overlay)) => {
            for (key, value) in overlay {
                match base.get_mut(&key) {
                    Some(existing) => merge(existing, value),
                    None => {
                        base.insert(key, value);
                    }
                }
            }
        }
        (base, overlay) => *base = overlay,
    }
}

/// Re-runs `tests` of the calling case's own binary as a git hook committing
/// from a linked worktree runs them, and holds both halves of
/// §REQ-003-test-isolation.2: they pass, and the repository the hook's
/// `GIT_DIR` names — a decoy no test names — keeps its configuration, refs,
/// `HEAD`s and index (§REQ-003-test-isolation.1). The case's own `git` and the
/// `ephor` it spawns both inherit whatever the case is handed, so the decoy
/// stands in for the checkout being committed to.
pub fn holds_under_a_worktree_hook(tests: &[&str]) {
    let temp = tempfile::tempdir().expect("a temp dir for the decoy");
    let main = temp.path().join("main");
    let wt = temp.path().join("wt");
    fs::create_dir_all(&main).expect("the decoy's main checkout");
    decoy_git(&main, &["init", "-q", "-b", "main"]);
    fs::write(main.join("README.md"), "decoy\n").expect("a decoy file");
    decoy_git(&main, &["add", "README.md"]);
    decoy_git(
        &main,
        &[
            "-c",
            "user.name=decoy",
            "-c",
            "user.email=decoy@example.invalid",
            "commit",
            "-q",
            "-m",
            "decoy",
        ],
    );
    decoy_git(&main, &["worktree", "add", "-q", "-b", "topic", "../wt"]);
    fs::write(wt.join("change.txt"), "the commit under test\n").expect("a staged file");
    decoy_git(&wt, &["add", "change.txt"]);
    let before = decoy_state(&main, &wt);

    // What git exports to a hook run from a linked worktree: both absolute.
    let git_dir = main.join(".git").join("worktrees").join("wt");
    let mut child = std::process::Command::new(std::env::current_exe().expect("this binary"));
    let output = remove_git_variables(&mut child)
        .arg("--exact")
        .args(tests)
        .env("GIT_DIR", &git_dir)
        .env("GIT_INDEX_FILE", git_dir.join("index"))
        .current_dir(&wt)
        .output()
        .expect("the case's binary re-runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let after = decoy_state(&main, &wt);

    assert!(
        stdout.contains(&format!("running {} tests", tests.len())),
        "the child ran something other than {tests:?}:\n{stdout}"
    );
    assert_eq!(
        before,
        after,
        "a case's git or the ephor it spawned wrote into {}, a repository no test named \
         (§REQ-003-test-isolation.1)",
        main.display()
    );
    assert!(
        output.status.success(),
        "the case fails under a worktree hook's GIT_DIR and GIT_INDEX_FILE, and passes \
         without them (§REQ-003-test-isolation.2):\n{stdout}"
    );
}

/// A `git` run on the decoy on purpose, aimed by `-C` with nothing inherited.
fn decoy_git(dir: &Path, args: &[&str]) -> String {
    let output = git_command()
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {args:?} on the decoy at {} failed: {}",
        dir.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Everything §REQ-003-test-isolation.1 measures, read without a hook's variables.
fn decoy_state(main: &Path, wt: &Path) -> Vec<String> {
    vec![
        decoy_git(main, &["config", "--local", "--list"]),
        decoy_git(main, &["for-each-ref", "--format=%(refname) %(objectname)"]),
        decoy_git(main, &["symbolic-ref", "HEAD"]),
        decoy_git(wt, &["symbolic-ref", "HEAD"]),
        decoy_git(wt, &["ls-files", "--stage"]),
    ]
}

/// Make the next ledger save fail where it stages: the state directory is made
/// read-only once the lock file is in it, so a writer can still take the
/// site's ledger lock, and keep reply outcomes in their own directory, but
/// cannot create its own temporary beside the ledger.
/// A temporary planted at a fixed name no longer does it, because a writer
/// stages through a name of its own and leaves any other alone
/// (§FS-005-dispatch.4.1). The guard makes the directory writable again.
pub struct ReadOnlyState(std::path::PathBuf);

impl Drop for ReadOnlyState {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}

pub fn forced_save_failure(state: &std::path::Path) -> ReadOnlyState {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(state.join("replies")).unwrap();
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(state.join("work.autorun.lock"))
        .unwrap();
    std::fs::set_permissions(state, std::fs::Permissions::from_mode(0o555)).unwrap();
    ReadOnlyState(state.to_path_buf())
}
