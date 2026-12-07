//! What a build of ephor reports as its version (§FS-002-release.5.1): the
//! manifest version, followed for a dev build by the commit it was built from.
//! One function derives it, and both the build script and the derivation tests
//! include this file by path, so the label is worked out in one place and tested
//! over repositories the test makes itself (§REQ-003-test-isolation.2).
//!
//! Today this is the seam alone: it reports the bare version for every build,
//! which is the behaviour agent-grounds/ephor#292 reports. The derivation is
//! `implement`'s, together with the `build.rs` that includes this file and the
//! `--version` that prints what it records.

use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};

/// What a build records about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildIdentity {
    /// The `<version>` of `ephor --version`: the manifest version, then
    /// `+<commit>` or `+<commit>.dirty` when a dev build has a commit
    /// (§FS-002-release.5.1).
    pub version: String,
    /// The paths whose change can change `version`, each one a
    /// `cargo:rerun-if-changed` line.
    pub watched: Vec<PathBuf>,
}

/// An `EPHOR_BUILD_COMMIT` a dev build refuses, so the build fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MalformedCommit {
    /// The variable's value as given, decoded lossily.
    pub value: String,
}

impl fmt::Display for MalformedCommit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "EPHOR_BUILD_COMMIT={:?} is not ten lowercase hexadecimal digits, \
             optionally followed by `.dirty`",
            self.value
        )
    }
}

/// Derive the identity of the build of the crate at `crate_dir`, whose manifest
/// version is `version`. `commit` is `EPHOR_BUILD_COMMIT` as the build's
/// environment gives it, and `git` the program run to read the tree
/// (§FS-002-release.5.1).
pub fn build_identity(
    version: &str,
    crate_dir: &Path,
    commit: Option<&OsStr>,
    git: &OsStr,
) -> Result<BuildIdentity, MalformedCommit> {
    let _ = (crate_dir, commit, git);
    Ok(BuildIdentity {
        version: version.to_string(),
        watched: Vec::new(),
    })
}
