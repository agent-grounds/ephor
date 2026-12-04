//! E2E-091-a-source-states-a-deadline: a source states a matter's deadline
//! under `soft_deadline` and `hard_deadline`, and a value that does not read is
//! said (§FS-022-deadlines.2.1).
//!
//! The scenario is a person whose work is due somewhere other than in their
//! head: a task in the project's own store says when it must ship, a status
//! script says when a release is due, a forge ephor never heard of keeps a date
//! on an issue, and GitHub keeps one on a milestone. Each says it in its own
//! report and ephor reads all of them the same way — an RFC 3339 instant, or a
//! bare date meaning the end of that day in UTC — and says what is in force
//! beside the matter, in UTC, whoever said it.
//!
//! Three things are the point beyond the reading itself. A milestone's due
//! date is the hard deadline unless the person says it is the soft one or
//! none, because it is the one date GitHub keeps and the one a project means
//! as a deadline; the milestone's title goes with it, so the timing reading
//! can say where the date came from. A value that does not read
//! is dropped and the matter is not: it is noted where the source has a channel
//! to be told on, and listed by the timing reading
//! (§FS-022-deadlines.6.4). And where two sources report one matter and state
//! two times for one deadline, the earlier stands, whichever report wins the
//! row (§FS-022-deadlines.2.5).
//!
//! A case has no clock seam, so every instant is written as now plus a whole
//! number of units and half a unit more, and no boundary is anywhere near.

#[path = "../support.rs"]
mod support;

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde_json::{json, Value};

use support::*;

const FORGE: &str = include_str!("../fixtures/closure-forge/gh.py");

/// An instant `offset` from now, to the second, as a source would state it.
fn from_now(offset: Duration) -> DateTime<Utc> {
    let at = Utc::now() + offset;
    DateTime::from_timestamp(at.timestamp(), 0).expect("an instant")
}

/// The spelling ephor writes what is in force in: RFC 3339, in UTC.
fn utc(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn days_and_a_half(days: i64) -> Duration {
    Duration::days(days) + Duration::hours(12)
}

/// Every row `ephor feed --json` prints, held to its published shape. This is
/// the reading, so it carries `deadline`: what is in force and whose word it is
/// (§FS-022-deadlines.9).
fn rows(output: &Output) -> Vec<Value> {
    assert!(
        output.status.success(),
        "ephor feed failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    shaped("feed", output)
        .as_array()
        .cloned()
        .expect("the feed is an array")
}

fn row<'a>(rows: &'a [Value], id: &str) -> &'a Value {
    rows.iter()
        .find(|row| row["id"] == id || row["key"] == id)
        .unwrap_or_else(|| {
            let ids: Vec<&Value> = rows.iter().map(|row| &row["id"]).collect();
            panic!("no {id} in the feed; it holds {ids:?}")
        })
}

/// What the reading says is in force on one row: `(at, by)` for one deadline.
fn in_force(row: &Value, which: &str) -> Option<(String, String)> {
    let stated = row["raw"]["deadline"].get(which)?;
    Some((
        stated["at"].as_str().expect("an instant").to_string(),
        stated["by"].as_str().expect("whose word").to_string(),
    ))
}

fn by_source(at: DateTime<Utc>) -> Option<(String, String)> {
    Some((utc(at), "source".to_string()))
}

fn refreshed(world: &World) -> Value {
    let out = world
        .ephor()
        .args(["refresh", PROJECT, "--json"])
        .output()
        .expect("ephor runs");
    assert!(
        out.status.success(),
        "refresh failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    json_of(&out)
}

/// A task's own block in its store states both, one as an instant with its
/// offset and one as a bare date; a value that does not read is noted at
/// refresh and listed by the timing reading, and its task is a matter as
/// before (§FS-022-deadlines.2.1, §FS-022-deadlines.6.4,
/// §FS-006-project-interface.7).
#[test]
fn a_task_states_it_in_its_own_block_and_one_that_does_not_read_is_noted() {
    let world = World::new();
    let hard = from_now(days_and_a_half(2));
    let day = (Utc::now() + Duration::days(5)).date_naive();
    world.file(
        "panta/work.rhei.md",
        &format!(
            "# Rhei: work\n\n---\nmetadata:\n  tasks:\n    1:\n      hard_deadline: '{}'\n      \
             soft_deadline: '{day}'\n    2:\n      hard_deadline: next tuesday\n---\n\n\
             ## Tasks\n\n### Task 1: Ship the release notes\n**State:** pending\n\n\
             ### Task 2: Pin the toolchain\n**State:** pending\n",
            hard.with_timezone(&chrono::FixedOffset::east_opt(2 * 3600).unwrap())
                .to_rfc3339()
        ),
    );

    let reading = refreshed(&world);
    let notes = reading["projects"][0]["notes"].to_string();
    assert!(
        notes.contains("rhei:work.2: hard_deadline 'next tuesday' is not a time ephor reads"),
        "{notes}"
    );

    let feed = rows(&world.ephor().args(["feed", "--json"]).output().unwrap());
    let stated = row(&feed, "rhei:work.1");
    assert_eq!(in_force(stated, "hard"), by_source(hard), "{stated:#}");
    assert_eq!(
        in_force(stated, "soft"),
        by_source(day.and_hms_opt(23, 59, 59).unwrap().and_utc()),
        "a bare date is the end of that day in UTC: {stated:#}"
    );
    // The matter is not dropped with the value that did not read.
    let unread = row(&feed, "rhei:work.2");
    assert!(unread["raw"].get("deadline").is_none(), "{unread:#}");

    let out = world
        .ephor()
        .args(["timing", "--json"])
        .output()
        .expect("ephor runs");
    let timing = shaped("timing", &out);
    assert_eq!(
        timing["unreadable"],
        json!([{
            "id": "rhei:work.2", "project": PROJECT, "which": "hard", "said": "next tuesday"
        }]),
        "{timing:#}"
    );
}

/// A custom-status matter states them in the passthrough its script writes,
/// read the same way (§FS-006-project-interface.4).
#[test]
fn a_status_script_states_it_in_its_passthrough() {
    let world = World::new();
    let hard = from_now(days_and_a_half(3));
    let day = (Utc::now() + Duration::days(1)).date_naive();
    world.script(
        "scripts/status.sh",
        &answering(
            json!({ "v": 1, "matters": [{
                "key": "release:notes", "kind": "status", "title": "Release notes",
                "state": "waiting", "terminal": false,
                "data": {
                    "soft_deadline": day.to_string(),
                    "hard_deadline": hard
                        .with_timezone(&chrono::FixedOffset::west_opt(5 * 3600).unwrap())
                        .to_rfc3339()
                }
            }] }),
            0,
        ),
    );
    world.configure(json!({ "projects": { PROJECT: { "providers": [
        { "provider": "custom-status", "command": "scripts/status.sh", "format": "answer" }
    ] } } }));
    refreshed(&world);

    let feed = rows(&world.ephor().args(["feed", "--json"]).output().unwrap());
    let release = row(&feed, "release:notes");
    assert_eq!(in_force(release, "hard"), by_source(hard), "{release:#}");
    assert_eq!(
        in_force(release, "soft"),
        by_source(day.and_hms_opt(23, 59, 59).unwrap().and_utc()),
        "{release:#}"
    );
}

/// A forge extension in a few lines of bash, answering one issue and one pull
/// request with a deadline each, in the words of the forge answer
/// (§FS-001-forge-interface.1). `@HARD@` and `@SOFT@` are filled in per case.
const EXTENSION: &str = r#"#!/usr/bin/env bash
set -euo pipefail
cat > /dev/null
case "${1:?subcommand}" in
  capabilities) printf '{"pull_requests":true,"issues":true}' ;;
  pull-requests)
    printf '%s' '[{ "id": "app/101", "repo": "app", "number": "101",
      "title": "Widen the retry window", "url": "https://forge.example/pr/101",
      "updated_at": "2026-07-30T12:00:00Z", "role": "author", "state": "open",
      "cited": false, "threads": [], "soft_deadline": "@SOFT@" }]' ;;
  issues)
    printf '%s' '[{ "key": "acme/widget#7", "title": "Ship the release notes",
      "status": "open", "url": "https://forge.example/acme/widget/7",
      "updated_at": "2026-07-29T09:12:00Z", "messages": [],
      "hard_deadline": "@HARD@" }]' ;;
  *) echo "unknown subcommand: $1" >&2; exit 2 ;;
esac
"#;

fn extension(world: &World, soft: &str, hard: &str) {
    world.stub(
        "ephor-forge-demoforge",
        &EXTENSION.replace("@SOFT@", soft).replace("@HARD@", hard),
    );
}

/// A forge ephor never heard of states a deadline on a pull request and on an
/// issue under the answer's two names, and each is read as GitHub's would be
/// (§FS-001-forge-interface.2).
#[test]
fn a_forge_extension_states_it_on_an_issue_and_a_pull_request() {
    let world = World::new();
    let soft = from_now(days_and_a_half(1));
    let hard = from_now(-days_and_a_half(2));
    extension(&world, &soft.to_rfc3339(), &utc(hard));
    world.configure(json!({ "projects": { PROJECT: { "providers": [
        { "provider": "demoforge", "user": "dev", "repos": ["app"] }
    ] } } }));
    refreshed(&world);

    let feed = rows(&world.ephor().args(["feed", "--json"]).output().unwrap());
    let pull = row(&feed, "demoforge:app/101");
    assert_eq!(in_force(pull, "soft"), by_source(soft), "{pull:#}");
    assert_eq!(in_force(pull, "hard"), None, "{pull:#}");
    // A deadline that has passed is still the one in force: passing it is
    // what makes it matter.
    let issue = row(&feed, "demoforge:acme/widget#7");
    assert_eq!(in_force(issue, "hard"), by_source(hard), "{issue:#}");
    assert_eq!(in_force(issue, "soft"), None, "{issue:#}");
}

/// The offline GitHub: `gh.py` answers GraphQL from a model in `forge.json`
/// and logs every query it was asked.
struct GitHub {
    world: World,
    python: String,
}

impl GitHub {
    fn new(block: Value) -> GitHub {
        let world = World::new();
        fs::write(world.path().join("gh.py"), FORGE).unwrap();
        world.stub(
            "gh",
            "#!/bin/sh\nexec \"$CLOSURE_PY\" -I \"$CLOSURE_GH\" \"$@\"\n",
        );
        let out = Command::new("python3")
            .args(["-c", "import sys; print(sys.executable)"])
            .output()
            .expect("python3 for the offline forge");
        assert!(out.status.success());
        let python = String::from_utf8(out.stdout).unwrap().trim().to_owned();
        let mut github = json!({
            "provider": "github-issues", "repos": ["acme/widget"],
            "participating": false, "comments": false, "updated_within_days": 0
        });
        for (key, value) in block.as_object().unwrap() {
            github[key] = value.clone();
        }
        world.configure(json!({
            "defaults": { "github_user": "tester" },
            "projects": { PROJECT: { "providers": [github] } }
        }));
        let site = GitHub { world, python };
        site.forge(json!({
            "login": "tester",
            "repos": { "acme/widget": { "pulls": {}, "issues": {
                "7": { "title": "Ship the release notes", "state": "OPEN" },
                "8": { "title": "Pin the toolchain", "state": "OPEN" },
                "9": { "title": "Plan the next release", "state": "OPEN" }
            } } }
        }));
        site
    }

    fn forge_path(&self) -> PathBuf {
        self.world.path().join("forge.json")
    }

    fn forge(&self, model: Value) {
        write_json(&self.forge_path(), &model);
    }

    /// Put issue `number` in a milestone due at `due`, or in none.
    fn milestone(&self, number: u32, due: Option<DateTime<Utc>>) {
        let mut model = read_json(&self.forge_path());
        model["repos"]["acme/widget"]["issues"][number.to_string()]["milestone"] = match due {
            Some(due) => json!({ "title": "1.4", "dueOn": utc(due), "state": "OPEN" }),
            None => Value::Null,
        };
        self.forge(model);
    }

    /// Put issue `number` in a milestone that has no due date.
    fn undated_milestone(&self, number: u32) {
        let mut model = read_json(&self.forge_path());
        model["repos"]["acme/widget"]["issues"][number.to_string()]["milestone"] =
            json!({ "title": "someday", "dueOn": null, "state": "OPEN" });
        self.forge(model);
    }

    /// Close the milestone issue `number` sits in.
    fn close_milestone(&self, number: u32) {
        let mut model = read_json(&self.forge_path());
        model["repos"]["acme/widget"]["issues"][number.to_string()]["milestone"]["state"] =
            json!("CLOSED");
        self.forge(model);
    }

    /// `ephor timing` and its `--json`, both of which must succeed.
    fn timing(&self) -> (String, Value) {
        let text = self.ephor(&["timing"]);
        assert!(
            text.status.success(),
            "{}",
            String::from_utf8_lossy(&text.stderr)
        );
        let json = self.ephor(&["timing", "--json"]);
        (
            String::from_utf8(text.stdout).expect("utf-8"),
            shaped("timing", &json),
        )
    }

    fn ephor(&self, args: &[&str]) -> Output {
        let mut command = self.world.ephor_raw();
        for key in ["GH_HOST", "GH_TOKEN", "GITHUB_TOKEN"] {
            command.env_remove(key);
        }
        command
            .env("XDG_CONFIG_HOME", self.world.path().join("config"))
            .env("XDG_CACHE_HOME", self.world.path().join("cache"))
            .env("CLOSURE_PY", &self.python)
            .env("CLOSURE_GH", self.world.path().join("gh.py"))
            .env("CLOSURE_FORGE", self.forge_path())
            .args(args)
            .output()
            .expect("ephor runs")
    }

    fn refresh(&self) {
        let out = self.ephor(&["refresh", PROJECT]);
        assert!(
            out.status.success(),
            "refresh failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn feed(&self) -> Vec<Value> {
        rows(&self.ephor(&["feed", "--json"]))
    }

    /// Every search query the forge was asked, in order.
    fn searches(&self) -> Vec<String> {
        let calls = fs::read_to_string(format!("{}.calls", self.forge_path().display()))
            .unwrap_or_default();
        calls
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).expect("a logged call"))
            .filter(|call| call["kind"] == "search")
            .map(|call| call["detail"].as_str().unwrap_or_default().to_string())
            .collect()
    }
}

/// A milestone's due date is the hard deadline with nothing said, a closed
/// milestone's included; `"hard"` says the same, `"soft"` makes it the soft
/// deadline, and `"off"` does not even ask for the milestone. An issue in no
/// milestone, or in one with no due date, states nothing. The milestone's
/// title goes with the date, and `ephor timing` names it on the row and under
/// `reason` (§FS-022-deadlines.2.1, §FS-022-deadlines.6.1,
/// §FS-001-forge-interface.1).
#[test]
fn githubs_milestone_is_the_hard_deadline_unless_the_block_says_otherwise() {
    let due = from_now(days_and_a_half(4));

    for (block, which) in [
        (json!({}), Some("hard")),
        (json!({ "milestone_due": "hard" }), Some("hard")),
        (json!({ "milestone_due": "soft" }), Some("soft")),
        (json!({ "milestone_due": "off" }), None),
    ] {
        let site = GitHub::new(block.clone());
        site.milestone(7, Some(due));
        site.close_milestone(7);
        site.milestone(8, None);
        site.undated_milestone(9);
        site.refresh();
        let asked = site.searches();
        assert!(!asked.is_empty(), "{block}");
        assert!(
            asked
                .iter()
                .all(|query| query.contains("milestone{title dueOn}") == which.is_some()),
            "{block}: {asked:?}"
        );
        let feed = site.feed();
        let issue = row(&feed, "github-issues:acme/widget#7");
        for deadline in ["soft", "hard"] {
            let expected = if which == Some(deadline) {
                by_source(due)
            } else {
                None
            };
            assert_eq!(in_force(issue, deadline), expected, "{block}: {issue:#}");
        }
        for quiet in ["github-issues:acme/widget#8", "github-issues:acme/widget#9"] {
            let quiet = row(&feed, quiet);
            assert!(quiet["raw"].get("deadline").is_none(), "{block}: {quiet:#}");
        }

        let (text, json) = site.timing();
        let rows = json["rows"].as_array().expect("rows");
        match which {
            Some(which) => {
                assert_eq!(rows.len(), 1, "{block}: {json:#}");
                assert_eq!(rows[0]["id"], "github-issues:acme/widget#7");
                assert_eq!(rows[0]["deciding"], which, "{json:#}");
                assert_eq!(rows[0]["reason"], "milestone 1.4", "{json:#}");
                let line = text
                    .lines()
                    .find(|line| line.contains("Ship the release notes"))
                    .unwrap_or_else(|| panic!("{text}"));
                assert!(line.ends_with("  · milestone 1.4"), "{line}");
            }
            None => {
                assert!(rows.is_empty(), "{block}: {json:#}");
                assert!(text.contains("no matter has a deadline"), "{text}");
            }
        }
    }

    // Any other word is refused where the block is read, naming the key and
    // the three words it takes.
    let refused = GitHub::new(json!({ "milestone_due": "firm" }));
    let out = refused.ephor(&["refresh", PROJECT]);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{said}");
    assert!(
        said.contains("milestone_due")
            && said.contains("firm")
            && said.contains(r#""hard", "soft", or "off""#),
        "{said}"
    );
    assert!(refused.searches().is_empty(), "{:?}", refused.searches());
}

/// GitHub and an extension report one issue. Each states a hard deadline, and
/// the earlier stands whichever is earlier; a value that does not read loses
/// to one that does (§FS-022-deadlines.2.5).
#[test]
fn where_two_sources_report_one_matter_the_earlier_time_stands() {
    let site = GitHub::new(json!({}));
    let mut config = read_json(&site.world.config_path());
    config["projects"][PROJECT]["providers"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "provider": "demoforge", "user": "dev", "repos": ["app"] }));
    write_json(&site.world.config_path(), &config);
    let earlier = from_now(days_and_a_half(1));
    let later = from_now(days_and_a_half(6));
    let soft = from_now(Duration::hours(6) + Duration::minutes(30));

    // The one row the two reports are, whichever of them won it.
    let merged = || {
        let feed = site.feed();
        let issue: Vec<&Value> = feed
            .iter()
            .filter(|row| {
                row["id"]
                    .as_str()
                    .is_some_and(|id| id.ends_with(":acme/widget#7"))
            })
            .collect();
        assert_eq!(issue.len(), 1, "one subject is one row: {feed:#?}");
        issue[0].clone()
    };

    // GitHub's is the earlier.
    site.milestone(7, Some(earlier));
    extension(&site.world, &utc(soft), &utc(later));
    site.refresh();
    let row = merged();
    assert_eq!(in_force(&row, "hard"), by_source(earlier), "{row:#}");

    // The extension's is the earlier.
    site.milestone(7, Some(later));
    extension(&site.world, &utc(soft), &utc(earlier));
    site.refresh();
    let row = merged();
    assert_eq!(in_force(&row, "hard"), by_source(earlier), "{row:#}");

    // The extension's does not read: GitHub's stands, however late.
    extension(&site.world, &utc(soft), "the week after next");
    site.refresh();
    let row = merged();
    assert_eq!(in_force(&row, "hard"), by_source(later), "{row:#}");
}

/// What a source stated that does not read as a time is listed by the timing
/// reading, as the source wrote it, beside the deadline the same matter
/// states that does read (§FS-022-deadlines.6.4).
#[test]
fn what_does_not_read_is_listed_by_the_timing_reading() {
    let world = World::new();
    let soft = from_now(days_and_a_half(2));
    world.script(
        "scripts/status.sh",
        &answering(
            json!({ "v": 1, "matters": [{
                "key": "release:pins", "kind": "status", "title": "Pin the toolchain",
                "state": "waiting", "terminal": false,
                "data": { "soft_deadline": utc(soft), "hard_deadline": "next tuesday" }
            }] }),
            0,
        ),
    );
    world.configure(json!({ "projects": { PROJECT: { "providers": [
        { "provider": "custom-status", "command": "scripts/status.sh", "format": "answer" }
    ] } } }));
    refreshed(&world);

    let out = world
        .ephor()
        .args(["timing", "--json"])
        .output()
        .expect("ephor runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let timing = shaped("timing", &out);
    assert_eq!(
        timing["unreadable"],
        json!([{
            "id": "release:pins", "project": PROJECT, "which": "hard", "said": "next tuesday"
        }]),
        "{timing:#}"
    );
    let rows = timing["rows"].as_array().expect("rows");
    let pins = rows
        .iter()
        .find(|row| row["id"] == "release:pins")
        .unwrap_or_else(|| panic!("the matter is a row by its soft deadline: {timing:#}"));
    assert_eq!(pins["deciding"], "soft", "{pins:#}");
    assert_eq!(pins["at"], utc(soft), "{pins:#}");
}
