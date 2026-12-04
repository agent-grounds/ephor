//! The deadlines the reader set, kept on this machine (§FS-022-deadlines.5):
//! one file, `deadlines.json`, in ephor's data directory, because a deadline
//! somebody typed is the only copy of itself (§FS-022-deadlines.5.1).
//!
//! A reading never writes it and a refresh never reads it
//! (§AR-006-matters.4). A write takes the file's lock, reads it again,
//! applies its change, and replaces it whole through a temporary file, so two
//! writers at once do not erase each other's entries. A file that does not
//! read is refused with one sentence naming it, and is never rewritten,
//! truncated or read past (§FS-022-deadlines.5.4).

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::deadline::{Kept, Own};
use crate::error::{EphorError, Result};

/// The file's own version. A file written by a newer ephor says a higher one,
/// and is refused rather than read as though it meant what this one means.
pub const VERSION: u32 = 1;

/// The reader's deadlines, at one path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Store {
    path: PathBuf,
}

/// The file as written: each project's entries under the project, each
/// entry under its matter's key (§FS-022-deadlines.5).
#[derive(Serialize, Deserialize)]
struct Written {
    version: u32,
    #[serde(default)]
    matters: Kept,
}

impl Store {
    /// The site's store: `deadlines.json` in the data directory
    /// (§FS-022-deadlines.5.1). Under a unit test with no store of its own
    /// set, a path that cannot exist, so a test never reads the developer's
    /// deadlines and one that writes without setting a store fails.
    pub fn site() -> Store {
        #[cfg(test)]
        {
            let path = TEST_STORE
                .with(|store| store.borrow().clone())
                .unwrap_or_else(|| PathBuf::from("/nonexistent/ephor-test/deadlines.json"));
            Store { path }
        }
        #[cfg(not(test))]
        Store {
            path: crate::paths::data_dir().join("deadlines.json"),
        }
    }

    /// The store kept at `path`.
    pub fn at(path: PathBuf) -> Store {
        Store { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Every entry kept: none where the file is absent, and the sentence of
    /// §FS-022-deadlines.5.4 where it does not read. Only a file that is not
    /// there at all is absent, in a directory that is there or that is not
    /// there either: a link on its path to something that is not there, a
    /// component that is not a directory, or a directory that cannot be
    /// searched is a store that cannot be reached, because reading it as empty
    /// would show a quiet feed with the reader's deadlines silently gone.
    pub fn read(&self) -> Result<Kept> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(err) if err.kind() == ErrorKind::NotFound => {
                return match self.unreached() {
                    Some(why) => Err(self.unreadable(why)),
                    None => Ok(Kept::new()),
                }
            }
            Err(err) => return Err(self.unreadable(err)),
        };
        let written: Written = serde_json::from_str(&text).map_err(|err| self.unreadable(err))?;
        if written.version > VERSION {
            return Err(self.unreadable(format!(
                "it says version {}, and this ephor reads version {VERSION}",
                written.version
            )));
        }
        let mut kept = written.matters;
        owned(&mut kept);
        Ok(kept)
    }

    /// Why a file that is not found cannot be reached, where it cannot
    /// (§FS-022-deadlines.5.4): the first link on its path, from the file up,
    /// that leads to nothing, or what stopped ephor from looking. None where
    /// the file is simply not there yet, and the directories above it that
    /// are not there either, as on a machine where ephor never wrote one.
    fn unreached(&self) -> Option<String> {
        for (depth, at) in self.path.ancestors().enumerate() {
            if at.as_os_str().is_empty() {
                break;
            }
            match fs::symlink_metadata(at) {
                Ok(found) if found.file_type().is_symlink() => {
                    let err = fs::metadata(at).err()?;
                    if err.kind() != ErrorKind::NotFound {
                        return Some(err.to_string());
                    }
                    let target = fs::read_link(at)
                        .map(|target| target.display().to_string())
                        .unwrap_or_default();
                    return Some(match depth {
                        0 => format!("it links to {target}, which is not there"),
                        _ => format!("{} links to {target}, which is not there", at.display()),
                    });
                }
                Ok(_) => return None,
                Err(err) if err.kind() == ErrorKind::NotFound => continue,
                Err(err) => return Some(err.to_string()),
            }
        }
        None
    }

    /// The entries kept for one project's matters.
    pub fn for_project(&self, project: &str) -> Result<Own> {
        Ok(self.read()?.remove(project).unwrap_or_default())
    }

    /// Change the entries under the file's lock: read them again, apply
    /// `change`, drop any entry left with neither deadline and any project
    /// left with no entry, and write the file whole through a temporary one.
    pub fn change(&self, change: impl FnOnce(&mut Kept)) -> Result<()> {
        let parent = self.path.parent().ok_or_else(|| {
            EphorError::Command(format!("No parent directory for {}", self.path.display()))
        })?;
        // A store that cannot be reached is refused before a directory is
        // made, with the sentence a reading says (§FS-022-deadlines.5.4).
        if let Some(why) = self.unreached() {
            return Err(self.unreadable(why));
        }
        fs::create_dir_all(parent).map_err(|err| {
            EphorError::Command(format!("Cannot create {}: {err}", parent.display()))
        })?;
        let lock_path = self.path.with_extension("json.lock");
        let lock = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)
            .map_err(|err| {
                EphorError::Command(format!("Cannot open {}: {err}", lock_path.display()))
            })?;
        lock.lock().map_err(|err| {
            EphorError::Command(format!("Cannot lock {}: {err}", lock_path.display()))
        })?;
        let mut matters = self.read()?;
        change(&mut matters);
        // An entry left with neither deadline is dropped; nothing else prunes
        // the file (§FS-022-deadlines.5).
        for own in matters.values_mut() {
            own.retain(|_, entry| entry.soft.is_some() || entry.hard.is_some());
        }
        matters.retain(|_, own| !own.is_empty());
        let text = serde_json::to_string_pretty(&Written {
            version: VERSION,
            matters,
        })
        .expect("the deadlines serialize");
        // The only copy (§FS-022-deadlines.5.1): the new file is on disk
        // before it replaces the old, and the rename is on disk before the
        // write is said to be done.
        let tmp = self.path.with_extension("json.tmp");
        let cannot_write = |err: std::io::Error| {
            EphorError::Command(format!("Cannot write {}: {err}", tmp.display()))
        };
        let mut file = fs::File::create(&tmp).map_err(cannot_write)?;
        file.write_all(text.as_bytes()).map_err(cannot_write)?;
        file.sync_all().map_err(cannot_write)?;
        drop(file);
        fs::rename(&tmp, &self.path).map_err(|err| {
            EphorError::Command(format!("Cannot rename {}: {err}", tmp.display()))
        })?;
        if let Ok(directory) = fs::File::open(parent) {
            let _ = directory.sync_all();
        }
        drop(lock);
        Ok(())
    }

    /// The one sentence a store that does not read is refused with
    /// (§FS-022-deadlines.5.4).
    fn unreadable(&self, why: impl std::fmt::Display) -> EphorError {
        EphorError::Command(format!(
            "Cannot read the deadlines kept at {}: {why}. Nothing was changed; repair or move the file.",
            self.path.display()
        ))
    }
}

/// Each entry says the project it is kept under, which the file says once,
/// as the key above it.
fn owned(kept: &mut Kept) {
    for (project, own) in kept.iter_mut() {
        for entry in own.values_mut() {
            entry.project = project.clone();
        }
    }
}

#[cfg(test)]
thread_local! {
    static TEST_STORE: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Keep this thread's deadlines at `path` until the guard drops, so a test of
/// a reading or a move never touches the reader's own (§REQ-003-test-isolation).
#[cfg(test)]
pub(crate) fn use_test_store(path: PathBuf) -> TestStore {
    TEST_STORE.with(|store| {
        assert!(store.borrow().is_none());
        *store.borrow_mut() = Some(path);
    });
    TestStore
}

#[cfg(test)]
pub(crate) struct TestStore;

#[cfg(test)]
impl Drop for TestStore {
    fn drop(&mut self) {
        TEST_STORE.with(|store| *store.borrow_mut() = None);
    }
}

#[cfg(test)]
#[path = "deadline_store_tests.rs"]
mod tests;
