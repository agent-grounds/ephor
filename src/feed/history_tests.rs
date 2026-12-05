//! What a refresh commits, history by history (§FS-001-forge-interface.6.1),
//! and the one order a slot's reports are read in (§AR-008-pipeline.2).

use super::*;
use crate::matter::{Matter, SubjectKey};

fn at(seconds: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(1_790_000_000 + seconds, 0).unwrap()
}

fn report(key: &str) -> Matter {
    Matter {
        key: SubjectKey::stated(key),
        kind: crate::feed::model::ItemKind::Pr,
        placement: crate::matter::Placement::on("widget"),
        source: "gdev".to_string(),
        title: key.to_string(),
        role: None,
        url: None,
        state: None,
        needs_response: false,
        updated_at: at(0),
        links: Vec::new(),
        discussions: Vec::new(),
        events: Vec::new(),
        fingerprint: Default::default(),
        raw: serde_json::Value::Null,
        settles: false,
    }
}

fn keys(slot: &ProviderSlot) -> Vec<String> {
    slot.matters
        .iter()
        .map(|matter| matter.key.as_str().to_string())
        .collect()
}

const FAILED: Failure = Failure {
    message: "gdev: HTTP 503",
    unreachable: false,
};

/// A plain refresh of a source with two blocks, each answering pull requests
/// and issues.
fn answered_whole() -> ProviderSlot {
    commit_whole(
        None,
        at(0),
        Ok(vec![
            (
                Some("pull-requests"),
                vec![vec![report("a-pr")], vec![report("b-pr")]],
            ),
            (Some("issues"), vec![vec![report("a-issue")], vec![]]),
        ]),
        &[Some("pull-requests"), Some("issues")],
    )
}

/// The slot is read by block, then capability in fetch order, whichever run
/// wrote each history (§AR-008-pipeline.2): a narrowed run that replaced
/// `issues` leaves every report where a full refresh would have put it.
#[test]
fn a_slot_reads_by_block_then_capability_whichever_run_wrote_it() {
    let full = answered_whole();
    assert_eq!(keys(&full), ["a-pr", "a-issue", "b-pr"]);

    let narrowed = commit_one(
        Some(&full),
        at(60),
        "issues",
        &[Some("pull-requests"), Some("issues")],
        Ok(vec![vec![report("a-issue")], vec![report("b-issue")]]),
    );
    assert_eq!(keys(&narrowed), ["a-pr", "a-issue", "b-pr", "b-issue"]);
    assert_eq!(
        narrowed.history(Some("pull-requests")).unwrap().asked_at,
        Some(at(0)),
        "the history the run did not ask keeps its time"
    );
    assert_eq!(
        narrowed.history(Some("issues")).unwrap().asked_at,
        Some(at(60))
    );
}

/// A complete answer replaces the history it answers, an empty one included
/// (§FS-001-forge-interface.6.1).
#[test]
fn an_empty_answer_to_one_capability_replaces_it() {
    let full = answered_whole();
    let emptied = commit_one(
        Some(&full),
        at(60),
        "issues",
        &[Some("pull-requests"), Some("issues")],
        Ok(vec![vec![], vec![]]),
    );
    assert_eq!(keys(&emptied), ["a-pr", "b-pr"]);
    let issues = emptied.history(Some("issues")).unwrap();
    assert!(issues.answered() && !issues.stale);
    assert_eq!(issues.answered_at, Some(at(60)));
    assert!(emptied.ok && emptied.error.is_none());
}

/// A failed or partial answer to one capability keeps that history's last-good
/// reports and time, marks it, and touches no other history
/// (§FS-001-forge-interface.6.1).
#[test]
fn a_failed_answer_to_one_capability_keeps_its_last_good() {
    let full = answered_whole();
    let failed = commit_one(
        Some(&full),
        at(60),
        "issues",
        &[Some("pull-requests"), Some("issues")],
        Err(FAILED),
    );
    assert_eq!(keys(&failed), keys(&full), "no report is lost or invented");
    let issues = failed.history(Some("issues")).unwrap();
    assert_eq!(issues.asked_at, Some(at(60)), "asked, though it failed");
    assert_eq!(issues.answered_at, Some(at(0)), "last-good time kept");
    assert!(issues.stale, "its reports are last-good");
    assert_eq!(issues.error.as_deref(), Some("gdev: HTTP 503"));
    let pulls = failed.history(Some("pull-requests")).unwrap();
    assert_eq!(pulls, full.history(Some("pull-requests")).unwrap());
    assert!(!failed.ok && failed.stale);
    assert_eq!(failed.error.as_deref(), Some("gdev: HTTP 503"));
}

/// A source asked whole that did not answer completely rolls back whole:
/// every history keeps its last-good reports, is marked stale and failed, and
/// is stamped asked (§FS-001-forge-interface.6.1).
#[test]
fn a_source_asked_whole_rolls_back_every_history() {
    let full = answered_whole();
    let failed = commit_whole(Some(&full), at(60), Err(FAILED), &[Some("pull-requests")]);
    assert_eq!(keys(&failed), keys(&full));
    for history in &failed.histories {
        assert_eq!(history.asked_at, Some(at(60)), "{history:?}");
        assert_eq!(history.answered_at, Some(at(0)), "{history:?}");
        assert!(history.stale, "{history:?}");
        assert_eq!(history.error.as_deref(), Some("gdev: HTTP 503"));
    }
    assert_eq!(failed.histories.len(), 2, "no history dropped or added");
    // Read as the slot always read: one diagnosis, last-good time kept.
    assert_eq!(failed.error.as_deref(), Some("gdev: HTTP 503"));
    assert_eq!(failed.fetched_at, Some(at(0)));

    // With nothing to keep, failure is explicit and nothing is invented.
    let first = commit_whole(None, at(60), Err(FAILED), &[None]);
    assert!(first.matters.is_empty() && !first.ok && !first.stale);
    assert_eq!(first.histories.len(), 1);
    assert_eq!(first.histories[0].asked_at, Some(at(60)));
    assert_eq!(first.histories[0].answered_at, None);
}

/// A capability the slot has no history for is recorded as never asked, not
/// as an empty answer, and a whole answer from a source never probed gives
/// way to the declaration (§FS-001-forge-interface.6.1).
#[test]
fn a_capability_not_asked_is_recorded_never_asked() {
    let never_probed = commit_whole(None, at(0), Err(FAILED), &[None]);
    let narrowed = commit_one(
        Some(&never_probed),
        at(60),
        "issues",
        &[Some("pull-requests"), Some("issues"), Some("notices")],
        Ok(vec![vec![report("a-issue")]]),
    );
    let capabilities: Vec<Option<&str>> = narrowed
        .histories
        .iter()
        .map(|history| history.capability.as_deref())
        .collect();
    assert_eq!(
        capabilities,
        [Some("pull-requests"), Some("issues"), Some("notices")]
    );
    assert!(!narrowed.history(Some("pull-requests")).unwrap().asked());
    assert!(!narrowed.history(Some("notices")).unwrap().asked());
    assert!(narrowed.history(Some("issues")).unwrap().answered());
    // Never asked is not failed, and not answered either.
    assert!(narrowed.ok);
    assert_eq!(narrowed.fetched_at, None);
}

/// Counts that do not add up — a slot written by hand — never lose a report.
#[test]
fn a_slot_whose_counts_do_not_add_up_keeps_every_report() {
    let mut odd = answered_whole();
    odd.matters.push(report("stray"));
    let narrowed = commit_one(
        Some(&odd),
        at(60),
        "issues",
        &[Some("pull-requests"), Some("issues")],
        Err(FAILED),
    );
    assert_eq!(narrowed.matters.len(), odd.matters.len());
}

/// Declarations survive whole-source rollback, independently of report
/// ownership (§FS-001-forge-interface.6.1, §FS-011-command-line.12).
#[test]
fn a_failed_whole_answer_keeps_new_requirements_and_removed_reports() {
    let issues = commit_whole(
        None,
        at(0),
        Ok(vec![(Some("issues"), vec![vec![report("ticket")]])]),
        &[Some("issues")],
    );
    let failed = commit_whole(
        Some(&issues),
        at(60),
        Err(FAILED),
        &[Some("pull-requests"), Some("issues")],
    );
    let pulls = failed.history(Some("pull-requests")).unwrap();
    assert!(pulls.required() && !pulls.answered());
    assert_eq!(pulls.asked_at, Some(at(60)));
    assert_eq!(pulls.answered_at, None);
    assert_eq!(pulls.error.as_deref(), Some(FAILED.message));
    assert_eq!(keys(&failed), ["ticket"]);
    assert_eq!(
        failed.history(Some("issues")).unwrap().answered_at,
        Some(at(0))
    );

    // The reverse change removes the requirement even on a failed full run.
    let removed = commit_whole(Some(&failed), at(120), Err(FAILED), &[Some("issues")]);
    assert!(!removed.history(Some("pull-requests")).unwrap().required());
    assert_eq!(removed.required_histories().count(), 1);
    assert_eq!(keys(&removed), ["ticket"]);

    // Removing a declaration on a narrowed run never removes its old reports
    // or lets an obsolete never-asked placeholder hold back age/mark-read.
    for previous in [answered_whole(), failed] {
        let narrowed = commit_one(
            Some(&previous),
            at(180),
            "issues",
            &[Some("issues")],
            Ok(vec![vec![]]),
        );
        let old_pulls = previous.history(Some("pull-requests")).unwrap();
        let mut retained = old_pulls.clone();
        retained.retained_only = true;
        assert_eq!(narrowed.history(Some("pull-requests")), Some(&retained));
        let feed = crate::feed::cache::ProjectFeed {
            providers: std::collections::BTreeMap::from([("gdev".to_string(), narrowed)]),
            ..Default::default()
        };
        assert_eq!(crate::feed::age::age(Some(&feed), &["gdev"]), Some(at(180)));
        assert!(!crate::feed::age::never_asked(Some(&feed), &["gdev"]));
    }
}

/// A real whole history can hold opaque reports; a first capability commit
/// preserves both healthy and failed last-good metadata, without inventing
/// a PR answer (§FS-001-forge-interface.6.1).
#[test]
fn a_nonempty_whole_history_survives_the_first_capability_answer() {
    let mut whole = commit_whole(
        None,
        at(0),
        Ok(vec![(
            None,
            vec![vec![report("opaque-a")], vec![report("opaque-b")]],
        )]),
        &[None],
    );
    whole.histories[0].cursor = Some("position".to_string());
    for previous in [
        whole.clone(),
        commit_whole(
            Some(&whole),
            at(60),
            Err(Failure {
                message: "destination unreachable",
                unreachable: true,
            }),
            &[None],
        ),
    ] {
        let narrowed = commit_one(
            Some(&previous),
            at(120),
            "issues",
            &[Some("pull-requests"), Some("issues")],
            Ok(vec![vec![report("ticket")], vec![]]),
        );
        assert_eq!(keys(&narrowed), ["opaque-a", "ticket", "opaque-b"]);
        let mut retained = previous.history(None).unwrap().clone();
        retained.retained_only = true;
        assert_eq!(narrowed.history(None), Some(&retained));
        assert!(!narrowed.history(Some("pull-requests")).unwrap().asked());
        assert!(!narrowed.history(Some("pull-requests")).unwrap().answered());
        assert_eq!(
            serde_json::to_value(&narrowed.matters[0]).unwrap(),
            serde_json::to_value(&previous.matters[0]).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&narrowed.matters[2]).unwrap(),
            serde_json::to_value(&previous.matters[1]).unwrap()
        );

        // A later empty selected answer replaces only its own reports. It
        // cannot resurrect the previous selected answer from retained data.
        let empty = commit_one(
            Some(&narrowed),
            at(180),
            "issues",
            &[Some("pull-requests"), Some("issues")],
            Ok(vec![vec![], vec![]]),
        );
        assert_eq!(keys(&empty), ["opaque-a", "opaque-b"]);
        assert_eq!(empty.history(None), Some(&retained));
        assert!(empty.history(Some("issues")).unwrap().answered());
    }
}

/// The stale marker follows contributing histories, including reports merged
/// across capabilities and sources (§FS-001-forge-interface.6.1).
#[test]
fn a_fresh_issue_does_not_inherit_an_unrelated_pr_failure() {
    let full = answered_whole();
    let failed = commit_whole(
        Some(&full),
        at(60),
        Err(FAILED),
        &[Some("pull-requests"), Some("issues")],
    );
    let fresh = commit_one(
        Some(&failed),
        at(120),
        "issues",
        &[Some("pull-requests"), Some("issues")],
        Ok(vec![vec![report("ticket")]]),
    );
    let mut feed = crate::feed::cache::ProjectFeed {
        providers: std::collections::BTreeMap::from([("gdev".to_string(), fresh)]),
        ..Default::default()
    };
    assert!(feed.is_stale(&report("a-pr").as_item()));
    assert!(!feed.is_stale(&report("ticket").as_item()));
    // An unrelated failure in a different source does not taint the ticket.
    let other = commit_whole(
        None,
        at(0),
        Ok(vec![(None, vec![vec![report("other")]])]),
        &[None],
    );
    let stale = commit_whole(Some(&other), at(60), Err(FAILED), &[None]);
    feed.providers.insert("other".to_string(), stale);
    assert!(!feed.is_stale(&report("ticket").as_item()));
    // But a stale contributor to this subject does, even if the merged row
    // takes the fresh report's source and content.
    let mut other_report = report("ticket");
    other_report.source = "other".to_string();
    let ticket = commit_whole(
        None,
        at(0),
        Ok(vec![(None, vec![vec![other_report]])]),
        &[None],
    );
    feed.providers.insert(
        "other".to_string(),
        commit_whole(Some(&ticket), at(60), Err(FAILED), &[None]),
    );
    let rows = feed.matters();
    let ticket = rows
        .iter()
        .find(|matter| matter.key.as_str() == "ticket")
        .unwrap();
    assert!(feed.is_stale(&ticket.as_item()));
    assert_eq!(
        rows.iter()
            .filter(|matter| matter.key.as_str() == "ticket")
            .count(),
        1
    );

    // A weakly placed site report stays its own subject even though its flat
    // rendering also carries a repository and number (§FS-008-attribution.3).
    let mut weak = report("weak");
    weak.raw = serde_json::json!({"repo": "G", "number": "7"});
    weak.placement =
        crate::matter::Placement::claimed("widget", crate::attribution::Strength::Fallback);
    let whole = commit_whole(
        None,
        at(0),
        Ok(vec![(None, vec![vec![weak.clone()]])]),
        &[None],
    );
    feed.providers.insert(
        "site".to_string(),
        commit_whole(Some(&whole), at(60), Err(FAILED), &[None]),
    );
    assert!(feed.is_stale(&weak.as_item()));
}

/// An attempted question following a failed probe is not a new successful
/// declaration (§FS-001-forge-interface.6.1).
#[test]
fn a_failed_probe_cannot_declare_the_attempted_capability() {
    let previous = commit_whole(
        None,
        at(0),
        Ok(vec![(Some("issues"), vec![vec![]])]),
        &[Some("issues")],
    );
    let failed = commit_one(
        Some(&previous),
        at(60),
        "pull-requests",
        &[Some("issues")],
        Err(FAILED),
    );
    assert!(!failed.history(Some("pull-requests")).unwrap().required());
    assert!(!failed.history(Some("pull-requests")).unwrap().answered());
    assert_eq!(failed.required_histories().count(), 1);
}

// One head's pull requests, a history of its own (§FS-001-forge-interface.6.1.1).
// Red until #276 lands: `commit_head`, `shown` and `hidden` are stubs, and
// `implement` removes each `#[ignore]` in the commit that makes it pass.

const PRS: &[Option<&str>] = &[Some("pull-requests"), Some("issues")];

/// A pull request `G/<number>` the forge reported on `head`, titled `title`.
fn pr(number: &str, head: &str, title: &str) -> Matter {
    let mut matter = report(&format!("G/{number}"));
    matter.title = title.to_string();
    matter.raw = serde_json::json!({ "branch": head, "repo": "G", "number": number });
    matter
}

fn shown_keys(slot: &ProviderSlot) -> Vec<String> {
    let mut keys: Vec<String> = shown(slot)
        .iter()
        .map(|matter| matter.key.as_str().to_string())
        .collect();
    keys.sort();
    keys
}

fn shown_title(slot: &ProviderSlot, key: &str) -> Vec<String> {
    shown(slot)
        .iter()
        .filter(|matter| matter.key.as_str() == key)
        .map(|matter| matter.title.clone())
        .collect()
}

/// A whole answer asked and answered at `when`, which began asking at
/// `began`: `G/5` on fix/foo, `G/6` on fix/bar, and one issue.
fn whole_at(began: i64, when: i64) -> ProviderSlot {
    let mut slot = commit_whole(
        None,
        at(when),
        Ok(vec![
            (
                Some("pull-requests"),
                vec![vec![
                    pr("5", "fix/foo", "whole 5"),
                    pr("6", "fix/bar", "whole 6"),
                ]],
            ),
            (Some("issues"), vec![vec![report("I-1")]]),
        ]),
        PRS,
    );
    for history in &mut slot.histories {
        history.began_at = Some(at(began));
    }
    slot
}

/// A branch answer stamps its own history and nothing declared: the project's
/// age, the slot's `fetched_at` and `ok`, and the declared `pull-requests`
/// history's times are what they were, and its reports decide only fix/foo's
/// pull requests — `G/5`, absent from it, is gone, and `G/7`, now on fix/foo,
/// is shown (§FS-001-forge-interface.6.1.1).
#[test]
#[ignore = "red until #276: a branch answer is a history of its own that decides only its head; implement removes this"]
fn a_branch_answer_is_its_own_history_and_decides_only_its_head() {
    let whole = whole_at(0, 0);
    let slot = commit_head(
        Some(&whole),
        "fix/foo",
        at(300),
        at(310),
        Ok(vec![vec![pr("7", "fix/foo", "branch 7")]]),
    );
    assert_eq!(slot.fetched_at, whole.fetched_at);
    assert!(slot.ok);
    assert_eq!(
        slot.history(Some("pull-requests")),
        whole.history(Some("pull-requests")),
        "the declared history is not stamped, replaced or completed"
    );
    assert_eq!(slot.histories, whole.histories);
    assert_eq!(slot.heads.len(), 1);
    let head = &slot.heads[0];
    assert_eq!(head.head, "fix/foo");
    assert_eq!(head.history.asked_at, Some(at(310)));
    assert_eq!(head.history.answered_at, Some(at(310)));
    assert_eq!(head.history.began_at, Some(at(300)));
    assert_eq!(shown_keys(&slot), ["G/6", "G/7", "I-1"]);
}

/// An empty complete answer for a head retires every pull request the whole
/// answer recorded on it, and nothing else (§FS-001-forge-interface.6.1.1).
#[test]
#[ignore = "red until #276: an empty branch answer retires its head's pull requests; implement removes this"]
fn an_empty_branch_answer_retires_its_heads_pull_requests() {
    let slot = commit_head(
        Some(&whole_at(0, 0)),
        "fix/foo",
        at(300),
        at(310),
        Ok(vec![vec![]]),
    );
    assert_eq!(shown_keys(&slot), ["G/6", "I-1"]);
}

/// A failed branch answer keeps its last-good answer, marks it stale and
/// failed, and is stamped asked; the source does not read failed for it
/// (§FS-001-forge-interface.6.1.1).
#[test]
#[ignore = "red until #276: a failed branch answer keeps its last good; implement removes this"]
fn a_failed_branch_answer_keeps_its_last_good() {
    let answered = commit_head(
        Some(&whole_at(0, 0)),
        "fix/foo",
        at(300),
        at(310),
        Ok(vec![vec![pr("5", "fix/foo", "branch 5")]]),
    );
    let failed = commit_head(Some(&answered), "fix/foo", at(400), at(410), Err(FAILED));
    let head = &failed.heads[0];
    assert_eq!(head.history.asked_at, Some(at(410)));
    assert_eq!(head.history.answered_at, Some(at(310)));
    assert_eq!(head.history.began_at, Some(at(300)));
    assert!(head.history.stale);
    assert_eq!(head.history.error.as_deref(), Some(FAILED.message));
    assert!(
        failed.ok,
        "a branch history does not make the source read failed"
    );
    assert_eq!(failed.fetched_at, answered.fetched_at);
    assert_eq!(shown_title(&failed, "G/5"), ["branch 5"]);
}

/// "Newer" compares when each run began asking, not when it stamped
/// (author's addition 1 on #276): a whole run that began at 0 and stamped at
/// 600 is older than a branch run that began at 300, so the branch answer is
/// shown. A tie goes to the declared history, and a branch run that began
/// before the whole one shows nothing (§FS-001-forge-interface.6.1.1).
#[test]
#[ignore = "red until #276: overlapping runs compare when each began asking; implement removes this"]
fn overlapping_runs_compare_when_each_began_asking() {
    let branch = Ok(vec![vec![pr("5", "fix/foo", "branch 5")]]);
    let overlapped = commit_head(
        Some(&whole_at(0, 600)),
        "fix/foo",
        at(300),
        at(310),
        branch.clone(),
    );
    assert_eq!(shown_title(&overlapped, "G/5"), ["branch 5"]);

    let tie = commit_head(
        Some(&whole_at(300, 600)),
        "fix/foo",
        at(300),
        at(310),
        branch.clone(),
    );
    assert_eq!(shown_title(&tie, "G/5"), ["whole 5"]);

    let older = commit_head(
        Some(&whole_at(400, 600)),
        "fix/foo",
        at(300),
        at(310),
        branch,
    );
    assert_eq!(shown_title(&older, "G/5"), ["whole 5"]);
    assert_eq!(shown_keys(&older), ["G/5", "G/6", "I-1"]);
}

/// A history written before the start was kept is read as having begun when
/// it was asked (§FS-001-forge-interface.6.1.1).
#[test]
#[ignore = "red until #276: a history with no recorded start began when it was asked; implement removes this"]
fn a_history_with_no_recorded_start_began_when_it_was_asked() {
    let mut whole = whole_at(0, 600);
    for history in &mut whole.histories {
        history.began_at = None;
    }
    let slot = commit_head(
        Some(&whole),
        "fix/foo",
        at(300),
        at(310),
        Ok(vec![vec![pr("5", "fix/foo", "branch 5")]]),
    );
    assert_eq!(shown_title(&slot, "G/5"), ["whole 5"]);
}

/// A declared `pull-requests` history that never answered counts as the
/// earliest, so a branch answer is shown over it (§FS-001-forge-interface.6.1.1).
#[test]
#[ignore = "red until #276: a never-answered declared history counts as the earliest; implement removes this"]
fn a_declared_history_that_never_answered_counts_as_the_earliest() {
    let never = commit_whole(None, at(0), Err(FAILED), PRS);
    let slot = commit_head(
        Some(&never),
        "fix/foo",
        at(300),
        at(310),
        Ok(vec![vec![pr("5", "fix/foo", "branch 5")]]),
    );
    assert_eq!(shown_title(&slot, "G/5"), ["branch 5"]);
}

/// Two winning branch histories that both report a pull request whose head
/// moved between them show the newest, whichever head was committed first
/// (author's addition 5 on #276, §FS-001-forge-interface.6.1.1).
#[test]
#[ignore = "red until #276: the newest of two winning heads shows a moved pull request; implement removes this"]
fn the_newest_of_two_winning_heads_shows_a_moved_pull_request() {
    let whole = whole_at(0, 0);
    let on_foo = Ok(vec![vec![pr("5", "fix/foo", "foo 5")]]);
    let on_bar = Ok(vec![vec![pr("5", "fix/bar", "bar 5")]]);

    let foo_first = commit_head(Some(&whole), "fix/foo", at(300), at(310), on_foo.clone());
    let foo_first = commit_head(
        Some(&foo_first),
        "fix/bar",
        at(400),
        at(410),
        on_bar.clone(),
    );
    let bar_first = commit_head(Some(&whole), "fix/bar", at(400), at(410), on_bar);
    let bar_first = commit_head(Some(&bar_first), "fix/foo", at(300), at(310), on_foo);

    assert_eq!(shown_title(&foo_first, "G/5"), ["bar 5"]);
    assert_eq!(shown_title(&bar_first, "G/5"), ["bar 5"]);
    assert_eq!(shown_keys(&foo_first), shown_keys(&bar_first));
}

/// A shown branch report takes the `pull-requests` place within its block:
/// block a's pull requests, then block a's issues, then block b's
/// (§FS-001-forge-interface.6.1.1, §AR-008-pipeline.2).
#[test]
#[ignore = "red until #276: a branch report takes the pull-requests place in its block; implement removes this"]
fn a_branch_report_takes_the_pull_requests_place_in_its_block() {
    let whole = commit_whole(
        None,
        at(0),
        Ok(vec![
            (
                Some("pull-requests"),
                vec![
                    vec![pr("5", "fix/foo", "whole 5")],
                    vec![pr("8", "fix/baz", "whole 8")],
                ],
            ),
            (Some("issues"), vec![vec![report("I-1")], vec![]]),
        ]),
        PRS,
    );
    let slot = commit_head(
        Some(&whole),
        "fix/foo",
        at(300),
        at(310),
        Ok(vec![vec![pr("5", "fix/foo", "branch 5")], vec![]]),
    );
    let order: Vec<String> = shown(&slot)
        .iter()
        .map(|matter| matter.key.as_str().to_string())
        .collect();
    assert_eq!(order, ["G/5", "I-1", "G/8"]);
}

/// The reports a winning branch history hides are live for pruning read marks:
/// only a whole reading deletes a mark (author's addition 4 on #276,
/// §FS-001-forge-interface.6.1.1).
#[test]
#[ignore = "red until #276: a branch history's hidden reports stay live for read marks; implement removes this"]
fn the_reports_a_branch_history_hides_stay_live_for_read_marks() {
    let slot = commit_head(
        Some(&whole_at(0, 0)),
        "fix/foo",
        at(300),
        at(310),
        Ok(vec![vec![]]),
    );
    let hidden: Vec<String> = hidden(&slot)
        .iter()
        .map(|matter| matter.key.as_str().to_string())
        .collect();
    assert_eq!(hidden, ["G/5"]);
}

/// Branch histories are carried by every commit of the source except a
/// complete declared `pull-requests` answer that began after them (author's
/// addition 2 on #276, §FS-001-forge-interface.6.1.1): another capability
/// asked alone, a failed whole answer and a failed `pull-requests` answer keep
/// them; a complete whole or `pull-requests` answer drops them.
#[test]
#[ignore = "red until #276: branch histories survive every commit but a newer complete pull-requests answer; implement removes this"]
fn branch_histories_survive_every_commit_but_a_newer_complete_pull_requests_answer() {
    let slot = commit_head(
        Some(&whole_at(0, 0)),
        "fix/foo",
        at(300),
        at(310),
        Ok(vec![vec![pr("5", "fix/foo", "branch 5")]]),
    );
    let heads = |slot: &ProviderSlot| -> Vec<String> {
        slot.heads.iter().map(|head| head.head.clone()).collect()
    };

    let issues = commit_one(Some(&slot), at(500), "issues", PRS, Ok(vec![vec![]]));
    assert_eq!(heads(&issues), ["fix/foo"], "another capability carries it");
    let failed_whole = commit_whole(Some(&slot), at(500), Err(FAILED), PRS);
    assert_eq!(
        heads(&failed_whole),
        ["fix/foo"],
        "a failed whole answer carries it"
    );
    let failed_prs = commit_one(Some(&slot), at(500), "pull-requests", PRS, Err(FAILED));
    assert_eq!(
        heads(&failed_prs),
        ["fix/foo"],
        "a failed pull-requests answer carries it"
    );
    assert_eq!(shown_title(&failed_prs, "G/5"), ["branch 5"]);

    let whole = commit_whole(
        Some(&slot),
        at(900),
        Ok(vec![
            (
                Some("pull-requests"),
                vec![vec![pr("5", "fix/foo", "whole 5")]],
            ),
            (Some("issues"), vec![vec![]]),
        ]),
        PRS,
    );
    assert!(
        whole.heads.is_empty(),
        "a newer complete whole answer drops it"
    );
    let prs = commit_one(
        Some(&slot),
        at(900),
        "pull-requests",
        PRS,
        Ok(vec![vec![pr("5", "fix/foo", "whole 5")]]),
    );
    assert!(
        prs.heads.is_empty(),
        "a newer complete pull-requests answer drops it"
    );
}
