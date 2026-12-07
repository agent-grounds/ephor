//! The label a build of ephor reports, derived over repositories each test makes
//! itself by the build script's own function, without Cargo (§FS-002-release.5.1):
//! which trees have qualifying git, when `.dirty` is earned, when
//! `EPHOR_BUILD_COMMIT` is taken or refused, and that a release reads nothing.
//!
//! No test reads the checkout the suite runs in: under the pre-commit hook its
//! tree is dirty, and a label derived from it would pass in a shell and fail
//! under the hook (§REQ-003-test-isolation.2).

mod common;

#[path = "../../build_identity.rs"]
#[allow(dead_code)]
mod build_identity;

use build_identity::{build_identity, BuildIdentity, MalformedCommit};
use common::{ephor_cmd, git_command, tempdir};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

const DEV: &str = "0.1.0-dev";
const RELEASE: &str = "0.2.0";

/// A crate laid out like this one, at `root`, not yet under git.
fn crate_tree(root: &Path) -> PathBuf {
    write(
        &root.join("Cargo.toml"),
        "[package]\nname = \"ephor\"\nversion = \"0.1.0-dev\"\n",
    );
    write(&root.join("src/main.rs"), "fn main() {}\n");
    write(&root.join("docs/notes.md"), "notes\n");
    write(&root.join(".gitignore"), "/target/\n");
    root.to_path_buf()
}

/// A crate committed as its own repository: qualifying git.
fn checkout(root: &Path) -> PathBuf {
    let root = crate_tree(root);
    git(&root, &["init", "-q"]);
    commit_all(&root, "one");
    root
}

fn commit_all(dir: &Path, message: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", message]);
}

/// Git on a fixture, with git's repository variables removed
/// (§REQ-003-test-isolation.3) and no global or system configuration read.
fn git(dir: &Path, args: &[&str]) -> String {
    let output = git_command()
        .args([
            "-c",
            "init.defaultBranch=main",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(["-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", dir.join("no-global-gitconfig"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Fixture")
        .env("GIT_AUTHOR_EMAIL", "fixture@example.com")
        .env("GIT_COMMITTER_NAME", "Fixture")
        .env("GIT_COMMITTER_EMAIL", "fixture@example.com")
        .output()
        .expect("run git");
    assert!(
        output.status.success(),
        "git {args:?} in {}: {output:?}",
        dir.display()
    );
    String::from_utf8(output.stdout).unwrap()
}

/// The first ten hexadecimal digits of HEAD's full SHA, read here independently.
fn head(dir: &Path) -> String {
    git(dir, &["rev-parse", "HEAD"]).trim()[..10].to_string()
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn derive(
    version: &str,
    crate_dir: &Path,
    commit: Option<&str>,
) -> Result<BuildIdentity, MalformedCommit> {
    build_identity(
        version,
        crate_dir,
        commit.map(OsStr::new),
        OsStr::new("git"),
    )
}

fn label(version: &str, crate_dir: &Path, commit: Option<&str>) -> String {
    derive(version, crate_dir, commit)
        .unwrap_or_else(|refused| panic!("the build was refused: {refused}"))
        .version
}

/// §FS-002-release.5.1: a dev build of a clean tree names its commit as ten
/// lowercase hexadecimal digits of build metadata, and nothing else.
#[test]
#[ignore = "red until #292: a dev build of a clean repository still reports the bare version; implement removes this"]
fn a_clean_dev_build_names_its_commit() {
    let dir = tempdir();
    let root = checkout(dir.path());
    assert_eq!(label(DEV, &root, None), format!("{DEV}+{}", head(&root)));
}

/// §FS-002-release.5.1: a tracked file edited in the working tree makes it `.dirty`.
#[test]
#[ignore = "red until #292: an unstaged edit to a tracked file is not reported as .dirty; implement removes this"]
fn an_edited_tracked_file_makes_it_dirty() {
    let dir = tempdir();
    let root = checkout(dir.path());
    write(&root.join("docs/notes.md"), "notes, edited\n");
    assert_eq!(
        label(DEV, &root, None),
        format!("{DEV}+{}.dirty", head(&root))
    );
}

/// §FS-002-release.5.1: a change staged in the index makes it `.dirty`, which is
/// the tree a pre-commit hook builds.
#[test]
#[ignore = "red until #292: a staged change is not reported as .dirty; implement removes this"]
fn a_staged_change_makes_it_dirty() {
    let dir = tempdir();
    let root = checkout(dir.path());
    write(&root.join("src/lib.rs"), "pub fn staged() {}\n");
    git(&root, &["add", "src/lib.rs"]);
    assert_eq!(
        label(DEV, &root, None),
        format!("{DEV}+{}.dirty", head(&root))
    );
}

/// §FS-002-release.5.1: untracked and ignored files never make it dirty.
#[test]
#[ignore = "red until #292: a tree with only untracked and ignored files does not name its commit; implement removes this"]
fn untracked_and_ignored_files_leave_it_clean() {
    let dir = tempdir();
    let root = checkout(dir.path());
    write(&root.join("scratch.txt"), "untracked\n");
    write(&root.join("target/debug/ephor"), "ignored\n");
    assert_eq!(label(DEV, &root, None), format!("{DEV}+{}", head(&root)));
}

/// §FS-002-release.5.1: a later commit is named, not the first one, so a label is
/// HEAD's and not whatever the tree started from.
#[test]
#[ignore = "red until #292: a dev build does not name HEAD's commit; implement removes this"]
fn a_new_commit_is_the_one_named() {
    let dir = tempdir();
    let root = checkout(dir.path());
    let first = head(&root);
    write(&root.join("docs/notes.md"), "second\n");
    commit_all(&root, "two");
    let second = head(&root);
    assert_ne!(first, second);
    assert_eq!(label(DEV, &root, None), format!("{DEV}+{second}"));
}

/// §FS-002-release.5.1 and §FS-002-release.3: a tree with no `.git` — the
/// `cargo publish` tarball, `cargo install ephor` — builds, and reports the bare
/// version.
#[test]
fn a_tree_without_git_reports_the_bare_version() {
    let dir = tempdir();
    let root = crate_tree(dir.path());
    assert_eq!(label(DEV, &root, None), DEV);
}

/// §FS-002-release.5.1: a crate copied inside some other checkout is not that
/// checkout's commit; it has no qualifying git and reports the bare version.
#[test]
fn a_crate_nested_in_another_repository_reports_the_bare_version() {
    let dir = tempdir();
    let outer = dir.path().join("outer");
    write(&outer.join("README.md"), "another project\n");
    git(&outer, &["init", "-q"]);
    let nested = crate_tree(&outer.join("vendor/ephor"));
    commit_all(&outer, "vendor ephor");
    assert_eq!(label(DEV, &nested, None), DEV);
}

/// §FS-002-release.5.1: a repository with no commit yet has no qualifying git.
#[test]
fn a_repository_with_no_commit_reports_the_bare_version() {
    let dir = tempdir();
    let root = crate_tree(dir.path());
    git(&root, &["init", "-q"]);
    git(&root, &["add", "-A"]);
    assert_eq!(label(DEV, &root, None), DEV);
}

/// §FS-002-release.5.1: where no qualifying git exists, `EPHOR_BUILD_COMMIT` is
/// the label, used exactly as given, `.dirty` included.
#[test]
#[ignore = "red until #292: EPHOR_BUILD_COMMIT is not used where the tree carries no git; implement removes this"]
fn the_build_variable_names_the_commit_where_there_is_no_git() {
    let dir = tempdir();
    let root = crate_tree(dir.path());
    assert_eq!(
        label(DEV, &root, Some("2a23f22a3a")),
        format!("{DEV}+2a23f22a3a")
    );
    assert_eq!(
        label(DEV, &root, Some("2a23f22a3a.dirty")),
        format!("{DEV}+2a23f22a3a.dirty")
    );
}

/// §FS-002-release.5.1: qualifying git comes first; the variable does not
/// override the commit the tree itself names.
#[test]
#[ignore = "red until #292: a dev build with qualifying git does not report git's commit over the variable; implement removes this"]
fn qualifying_git_wins_over_the_build_variable() {
    let dir = tempdir();
    let root = checkout(dir.path());
    let commit = head(&root);
    let other = if commit == "0123456789" {
        "abcdefabcd"
    } else {
        "0123456789"
    };
    assert_eq!(label(DEV, &root, Some(other)), format!("{DEV}+{commit}"));
}

/// §FS-002-release.5.1: a dev build refuses a malformed `EPHOR_BUILD_COMMIT`,
/// the empty string included, whether or not git supplies the commit.
#[test]
#[ignore = "red until #292: a malformed EPHOR_BUILD_COMMIT is accepted rather than failing the dev build; implement removes this"]
fn a_malformed_build_variable_fails_a_dev_build() {
    let dir = tempdir();
    let bare = crate_tree(&dir.path().join("bare"));
    let repo = checkout(&dir.path().join("repo"));
    for tree in [&bare, &repo] {
        for value in [
            "",
            "2a23f22a3",
            "2a23f22a3a0",
            "2A23F22A3A",
            "2a23f22a3g",
            "2a23f22a3a.DIRTY",
            "2a23f22a3a-dirty",
            "2a23f22a3a.dirty.dirty",
            " 2a23f22a3a",
        ] {
            match derive(DEV, tree, Some(value)) {
                Err(refused) => assert_eq!(refused.value, value),
                Ok(identity) => panic!(
                    "EPHOR_BUILD_COMMIT={value:?} was accepted in {} as {:?}",
                    tree.display(),
                    identity.version
                ),
            }
        }
    }
}

/// §FS-002-release.5.1: a release version reads neither git nor
/// `EPHOR_BUILD_COMMIT`; it is exactly its version, even in a dirty checkout and
/// with a variable a dev build would refuse.
#[cfg(unix)]
#[test]
fn a_release_reads_no_git_and_reports_exactly_its_version() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempdir();
    let root = checkout(&dir.path().join("repo"));
    write(&root.join("docs/notes.md"), "dirty\n");
    let marker = dir.path().join("git-was-run");
    let recorder = dir.path().join("recording-git");
    write(
        &recorder,
        &format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marker.display()),
    );
    fs::set_permissions(&recorder, fs::Permissions::from_mode(0o755)).unwrap();
    for commit in [None, Some(OsStr::new("not a commit"))] {
        let identity = build_identity(RELEASE, &root, commit, recorder.as_os_str())
            .expect("a release is never refused");
        assert_eq!(identity.version, RELEASE);
        assert!(identity.watched.is_empty(), "{:?}", identity.watched);
    }
    assert!(!marker.exists(), "a release build ran git");
}

/// §FS-002-release.5.1: a clean dev build watches HEAD, the ref it points to and
/// the index, so a new commit or a staged change refreshes the label, and every
/// path it watches exists, since Cargo reads a missing one as always changed.
#[test]
#[ignore = "red until #292: a dev build watches nothing, so a new commit never refreshes its label; implement removes this"]
fn a_clean_dev_build_watches_head_its_ref_and_the_index() {
    let dir = tempdir();
    let root = checkout(dir.path());
    let identity = derive(DEV, &root, None).expect("not refused");
    let git_dir = root.join(".git");
    // Compared resolved, so a spelling of the same file is the same file.
    let watched: Vec<PathBuf> = identity
        .watched
        .iter()
        .filter_map(|path| path.canonicalize().ok())
        .collect();
    for path in [
        git_dir.join("HEAD"),
        git_dir.join("refs/heads/main"),
        git_dir.join("index"),
        root.join("docs/notes.md"),
    ] {
        let path = path.canonicalize().unwrap();
        assert!(
            watched.contains(&path),
            "{} is not watched: {:?}",
            path.display(),
            identity.watched
        );
    }
    for path in &identity.watched {
        assert!(path.exists(), "{} is watched but missing", path.display());
    }
}

/// §FS-002-release.5.1: `ephor --version` prints exactly the label the build
/// script derived and recorded as `EPHOR_BUILD_VERSION`, in the one grammar a
/// program may parse: the manifest version, then for a dev build either nothing
/// or `+<ten lowercase hex>` with an optional `.dirty`. It compares with what
/// the build recorded rather than reading this checkout's git, whose tree a
/// pre-commit hook leaves dirty (§REQ-003-test-isolation.2).
#[test]
#[ignore = "red until #292: no build script records EPHOR_BUILD_VERSION and --version prints only the manifest version; implement removes this"]
fn version_prints_the_label_the_build_recorded() {
    let recorded = option_env!("EPHOR_BUILD_VERSION")
        .expect("the build script records EPHOR_BUILD_VERSION for --version to print");
    let output = ephor_cmd().arg("--version").output().expect("run ephor");
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("ephor {recorded}\n")
    );

    let manifest = env!("CARGO_PKG_VERSION");
    let metadata = recorded
        .strip_prefix(manifest)
        .unwrap_or_else(|| panic!("{recorded:?} does not start with {manifest:?}"));
    if !manifest.ends_with("-dev") {
        assert_eq!(metadata, "", "a release carries no build metadata");
    } else if !metadata.is_empty() {
        let label = metadata
            .strip_prefix('+')
            .unwrap_or_else(|| panic!("{metadata:?} is not build metadata"));
        let commit = label.strip_suffix(".dirty").unwrap_or(label);
        assert!(
            commit.len() == 10
                && commit
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
            "{label:?} is not ten lowercase hexadecimal digits with an optional .dirty"
        );
    }
}
