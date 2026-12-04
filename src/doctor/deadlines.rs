//! What the doctor says of the reader's deadlines (§FS-010-doctor.3): how
//! many are kept and where, or, where the store does not read, the store's
//! own sentence (§FS-022-deadlines.5.4). A note like the monitor store's: it
//! moves neither a project's health nor the exit code, as a record of what the
//! reader has read that does not read moves neither (§FS-010-doctor.5).

use crate::feed::deadline_store::Store;

/// `deadlines   3 kept · <path>`, or the sentence the store is refused with.
pub fn store_note() -> String {
    note(&Store::site())
}

fn note(store: &Store) -> String {
    match store.read() {
        Ok(kept) => format!(
            "deadlines   {} kept · {}",
            kept.values().map(|own| own.len()).sum::<usize>(),
            store.path().display()
        ),
        Err(refused) => refused.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// §FS-010-doctor.3: one line saying how many deadlines are kept and
    /// where, none kept included, and the store's own sentence where it does
    /// not read (§FS-022-deadlines.5.4).
    #[test]
    fn the_store_is_counted_or_its_refusal_said() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deadlines.json");
        let store = Store::at(path.clone());
        assert_eq!(
            note(&store),
            format!("deadlines   0 kept · {}", path.display())
        );
        std::fs::write(
            &path,
            r#"{"version": 1, "matters": {
                "widget": {
                    "github-issues:acme/widget#1": {"subject": "s1",
                        "hard": {"at": "2026-12-10T22:59:59Z"}, "set_at": "2026-12-04T09:00:00Z"}
                },
                "gadget": {
                    "github-issues:acme/widget#1": {"subject": "s2",
                        "soft": {"none": "2026-12-08T23:59:59Z"}, "set_at": "2026-12-04T09:00:00Z"}
                }
            }}"#,
        )
        .unwrap();
        assert_eq!(
            note(&store),
            format!("deadlines   2 kept · {}", path.display())
        );
        std::fs::write(&path, "{ not json").unwrap();
        let said = note(&store);
        assert!(
            said.starts_with(&format!(
                "Cannot read the deadlines kept at {}: ",
                path.display()
            )),
            "{said}"
        );
        assert!(
            said.ends_with("Nothing was changed; repair or move the file."),
            "{said}"
        );
    }

    /// §FS-010-doctor.3: a data directory that is a link to nothing is not a
    /// store with nothing kept; the doctor says the store's sentence
    /// (§FS-022-deadlines.5.4).
    #[cfg(unix)]
    #[test]
    fn a_data_directory_linked_to_nothing_is_not_counted_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("ephor");
        std::os::unix::fs::symlink(dir.path().join("not-mounted"), &data).unwrap();
        let said = note(&Store::at(data.join("deadlines.json")));
        assert!(
            said.starts_with("Cannot read the deadlines kept at ")
                && said.contains("which is not there"),
            "{said}"
        );
    }
}
