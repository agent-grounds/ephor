//! The reader's deadlines on disk (§FS-022-deadlines.5).

use super::*;
use crate::deadline::{Entry, Word};

/// Keep `entry` under its project and `key`, as a write does.
fn put(kept: &mut Kept, key: &str, entry: Entry) {
    kept.entry(entry.project.clone())
        .or_default()
        .insert(key.to_string(), entry);
}

/// How many entries are kept, whichever project each is kept under.
fn count(store: &Store) -> usize {
    store.read().unwrap().values().map(Own::len).sum()
}

fn entry(project: &str, hard: Option<Word>) -> Entry {
    Entry {
        project: project.into(),
        subject: "Issue\0acme/widget#412".into(),
        kind: Some("issue".into()),
        title: "Ship the release notes".into(),
        url: Some("https://forge.example/acme/widget/issues/412".into()),
        hard,
        set_at: "2026-12-04T09:12:44Z".parse().unwrap(),
        ..Entry::default()
    }
}

fn hard() -> Option<Word> {
    Some(Word::At("2026-12-10T22:59:59Z".parse().unwrap()))
}

#[test]
fn an_absent_file_keeps_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("deadlines.json"));
    assert_eq!(store.read().unwrap(), Kept::new());
    assert!(!store.path().exists(), "reading writes nothing");
}

/// What is written is what is read back, under a version, and one project's
/// entries are read apart from the rest.
#[test]
fn entries_round_trip_and_are_read_per_project() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data").join("deadlines.json"));
    store
        .change(|own| {
            put(
                own,
                "github-issues:acme/widget#412",
                entry("widget", hard()),
            );
            put(own, "rhei:pins.3", entry("rhei", hard()));
        })
        .unwrap();
    let written: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(store.path()).unwrap()).unwrap();
    assert_eq!(written["version"], VERSION);
    assert_eq!(
        written["matters"]["widget"]["github-issues:acme/widget#412"]["hard"],
        serde_json::json!({ "at": "2026-12-10T22:59:59Z" })
    );
    assert_eq!(count(&store), 2);
    let widget = store.for_project("widget").unwrap();
    assert_eq!(
        widget.keys().collect::<Vec<_>>(),
        ["github-issues:acme/widget#412"]
    );
    assert_eq!(
        widget["github-issues:acme/widget#412"],
        entry("widget", hard())
    );
}

/// A file that does not read is refused with one sentence naming it, and is
/// left exactly as it was (§FS-022-deadlines.5.4).
#[test]
fn a_file_that_does_not_read_is_refused_by_name_and_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("deadlines.json");
    fs::write(&path, "{ not json").unwrap();
    let store = Store::at(path.clone());
    let refused = store.read().unwrap_err().to_string();
    assert!(
        refused.starts_with(&format!(
            "Cannot read the deadlines kept at {}: ",
            path.display()
        )),
        "{refused}"
    );
    assert!(
        refused.ends_with(". Nothing was changed; repair or move the file."),
        "{refused}"
    );
    assert!(store.change(|own| own.clear()).is_err());
    assert!(store.for_project("widget").is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
}

/// A link to a file that is not there, a store on a disk that is not
/// mounted, is not an empty store: it is refused naming the file, and a write
/// leaves the link where it was (§FS-022-deadlines.5.4).
#[cfg(unix)]
#[test]
fn a_link_to_nothing_is_refused_and_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("deadlines.json");
    let target = dir.path().join("not-mounted").join("deadlines.json");
    std::os::unix::fs::symlink(&target, &path).unwrap();
    let store = Store::at(path.clone());
    let refused = store.read().unwrap_err().to_string();
    assert_eq!(
        refused,
        format!(
            "Cannot read the deadlines kept at {}: it links to {}, which is not there. \
             Nothing was changed; repair or move the file.",
            path.display(),
            target.display()
        )
    );
    assert!(store.change(|own| own.clear()).is_err());
    assert_eq!(fs::read_link(&path).unwrap(), target, "the link is kept");
    assert!(!target.exists());
}

/// No store yet is a store with nothing in it, however much of its path is
/// not there yet: the data directory made with no file in it, the data
/// directory not made, the directory above it not made either, or a link to a
/// directory that is there with no file in it (§FS-022-deadlines.5.4).
#[cfg(unix)]
#[test]
fn no_store_yet_keeps_nothing_however_much_of_its_path_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("made")).unwrap();
    fs::create_dir(dir.path().join("elsewhere")).unwrap();
    std::os::unix::fs::symlink(dir.path().join("elsewhere"), dir.path().join("linked")).unwrap();
    for path in [
        dir.path().join("made").join("deadlines.json"),
        dir.path().join("ephor").join("deadlines.json"),
        dir.path()
            .join("share")
            .join("ephor")
            .join("deadlines.json"),
        dir.path().join("linked").join("deadlines.json"),
    ] {
        let store = Store::at(path.clone());
        assert_eq!(store.read().unwrap(), Kept::new(), "{}", path.display());
        assert!(!path.exists(), "reading writes nothing");
    }
}

/// A store whose directory cannot be reached is refused naming the file, not
/// read as empty, and a write makes nothing: the data directory a link to
/// nothing, a directory higher on its path a link to nothing, or a file where
/// a directory should be (§FS-022-deadlines.5.4).
#[cfg(unix)]
#[test]
fn a_store_whose_directory_cannot_be_reached_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let gone = dir.path().join("not-mounted");
    let data = dir.path().join("ephor");
    std::os::unix::fs::symlink(&gone, &data).unwrap();
    let share = dir.path().join("share");
    std::os::unix::fs::symlink(&gone, &share).unwrap();
    let file = dir.path().join("a-file");
    fs::write(&file, "").unwrap();
    for (path, why) in [
        (
            data.join("deadlines.json"),
            format!(
                "{} links to {}, which is not there",
                data.display(),
                gone.display()
            ),
        ),
        (
            share.join("ephor").join("deadlines.json"),
            format!(
                "{} links to {}, which is not there",
                share.display(),
                gone.display()
            ),
        ),
        (file.join("ephor").join("deadlines.json"), String::new()),
    ] {
        let store = Store::at(path.clone());
        let refused = store.read().unwrap_err().to_string();
        assert!(
            refused.starts_with(&format!(
                "Cannot read the deadlines kept at {}: {why}",
                path.display()
            )),
            "{refused}"
        );
        assert!(
            refused.ends_with(". Nothing was changed; repair or move the file."),
            "{refused}"
        );
        assert_eq!(
            store.change(|own| own.clear()).unwrap_err().to_string(),
            refused
        );
    }
    assert!(!gone.exists(), "a write makes nothing where the link leads");
    assert_eq!(fs::read_link(&data).unwrap(), gone, "the link is kept");
}

/// A store in a directory that cannot be searched is refused, not read as
/// empty (§FS-022-deadlines.5.4).
#[cfg(unix)]
#[test]
fn a_store_that_cannot_be_reached_is_refused() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("ephor");
    let store = Store::at(data.join("deadlines.json"));
    store
        .change(|own| {
            put(own, "rhei:pins.3", entry("rhei", hard()));
        })
        .unwrap();
    fs::set_permissions(&data, fs::Permissions::from_mode(0o000)).unwrap();
    let reachable = fs::read_dir(&data).is_ok();
    let read = store.read();
    fs::set_permissions(&data, fs::Permissions::from_mode(0o755)).unwrap();
    if reachable {
        // Run as root, nothing is out of reach; there is nothing to show.
        return;
    }
    let refused = read.unwrap_err().to_string();
    assert!(
        refused.starts_with(&format!(
            "Cannot read the deadlines kept at {}: ",
            store.path().display()
        )),
        "{refused}"
    );
    assert_eq!(count(&store), 1);
}

/// A write replaces the file whole and leaves nothing beside it.
#[test]
fn a_write_is_whole_and_leaves_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("deadlines.json"));
    for writer in 0..3 {
        store
            .change(|own| {
                put(own, &format!("rhei:pins.{writer}"), entry("rhei", hard()));
            })
            .unwrap();
    }
    assert_eq!(count(&store), 3);
    let mut left: Vec<String> = fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, ["deadlines.json", "deadlines.json.lock"]);
}

/// A file a newer ephor wrote is not read as though it meant what this one
/// means.
#[test]
fn a_file_from_a_newer_ephor_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("deadlines.json");
    let newer = r#"{ "version": 2, "matters": {} }"#;
    fs::write(&path, newer).unwrap();
    let refused = Store::at(path.clone()).read().unwrap_err().to_string();
    assert!(
        refused.contains("it says version 2, and this ephor reads version 1"),
        "{refused}"
    );
    assert!(refused.contains(&path.display().to_string()), "{refused}");
    assert_eq!(fs::read_to_string(&path).unwrap(), newer);
}

/// An entry left with neither deadline is not kept (§FS-022-deadlines.5).
#[test]
fn an_entry_with_nothing_left_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("deadlines.json"));
    store
        .change(|own| {
            put(own, "rhei:pins.3", entry("rhei", hard()));
        })
        .unwrap();
    store
        .change(|own| {
            own.get_mut("rhei")
                .unwrap()
                .get_mut("rhei:pins.3")
                .unwrap()
                .hard = None;
        })
        .unwrap();
    assert_eq!(
        store.read().unwrap(),
        Kept::new(),
        "nor is a project left with none"
    );
}

/// Two writers at once each read what the other wrote under the lock, so
/// neither erases the other's entry (§FS-022-deadlines.5).
#[test]
fn two_writers_keep_each_others_entries() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("deadlines.json"));
    const WRITERS: usize = 8;
    std::thread::scope(|scope| {
        for writer in 0..WRITERS {
            let store = store.clone();
            scope.spawn(move || {
                store
                    .change(|own| {
                        std::thread::sleep(std::time::Duration::from_millis(20));
                        put(own, &format!("rhei:pins.{writer}"), entry("rhei", hard()));
                    })
                    .unwrap();
            });
        }
    });
    assert_eq!(count(&store), WRITERS);
}

/// Under a unit test the site's store is the one the test set, and without
/// one it is a path that cannot exist, so no test reads or writes the
/// reader's own.
#[test]
fn a_unit_test_never_reaches_the_readers_own_store() {
    assert!(!Store::site().path().exists());
    assert!(Store::site().change(|_| {}).is_err());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("deadlines.json");
    let _store = use_test_store(path.clone());
    assert_eq!(Store::site().path(), path);
}
