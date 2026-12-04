//! Unresolved review threads on the user's open PRs where the last word is
//! not theirs, via the GraphQL API.
//!
//! A review thread is a discussion *of* the pull request, not a subject of its
//! own (§FS-007-matters.3): this source reports the pull request carrying its
//! unresolved threads, so a change with three open threads is one row with
//! three discussions rather than three rows (§FS-003-feed-categories.5).

use serde::Deserialize;
use serde_json::{json, Value};

use crate::feed::model::{Item, ItemKind};
use crate::feed::provider::{
    command_exists, run_json, run_said, Fetched, Provider, ProviderContext, ProviderError,
    ProviderResult,
};
use crate::feed::providers::github::MilestoneDue;
use crate::feed::providers::{gh_command, github_login, parse_config, parse_github_time};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    #[allow(dead_code)]
    provider: String,
    repos: Vec<String>,
    /// Which deadline the due date of the milestone a pull request sits in
    /// is, as on `github-prs`: `"hard"`, the default, `"soft"`, or `"off"`
    /// for none, and then no milestone is asked for
    /// (§FS-001-forge-interface.1).
    #[serde(default)]
    milestone_due: MilestoneDue,
    #[serde(default)]
    host: Option<String>,
}

/// What the listing asks of each pull request: the url too, now that the
/// report is of the pull request, since the row has to be openable.
const LISTED: &str = "number,title,url";

pub struct GithubThreads {
    config: Config,
}

const THREADS_QUERY: &str = "query($owner:String!,$repo:String!,$number:Int!){\
repository(owner:$owner,name:$repo){pullRequest(number:$number){\
reviewThreads(first:50){nodes{isResolved comments(last:10){nodes{\
id author{login} body url updatedAt reactions(first:50){nodes{content user{login}}}}}}}}}}";

impl GithubThreads {
    pub fn from_config(config: &Value) -> Result<Self, ProviderError> {
        Ok(GithubThreads {
            config: parse_config(config)?,
        })
    }
}

impl Provider for GithubThreads {
    fn name(&self) -> &'static str {
        "github-threads"
    }

    fn available(&self, _ctx: &ProviderContext) -> bool {
        command_exists("gh")
    }

    fn fetch(&self, ctx: &ProviderContext) -> ProviderResult {
        self.read(ctx, &mut Vec::new())
    }

    /// The answer, with what the forge would not give of it said at refresh
    /// rather than failing the rest (§FS-022-deadlines.2.1).
    fn fetch_histories(&self, ctx: &ProviderContext) -> Fetched {
        let mut notes = Vec::new();
        let answer = self.read(ctx, &mut notes).map_err(|err| err.0);
        Fetched {
            notes,
            ..Fetched::whole(answer)
        }
    }
}

impl GithubThreads {
    /// The reader's open pull requests in `repo`, each with what the listing
    /// asks of it. A listing refused over the milestone alone is asked again
    /// without it, and noted: the pull requests are still the reader's, and
    /// they state no deadline from a milestone (§FS-022-deadlines.2.1).
    fn list(
        &self,
        ctx: &ProviderContext,
        repo: &str,
        notes: &mut Vec<String>,
    ) -> Result<Value, ProviderError> {
        let ask = |fields: &str| {
            let mut list = gh_command(self.config.host.as_deref());
            list.args([
                "pr", "list", "--repo", repo, "--author", "@me", "--json", fields,
            ]);
            list
        };
        let listed = self.config.milestone_due.listed(LISTED);
        let said = run_said(ask(&listed), ctx.timeout)?;
        if said.status.success() {
            return said.json();
        }
        if listed == LISTED || !said.names("milestone") {
            return Err(said.failure());
        }
        notes.push(format!(
            "the milestones of the pull requests in {repo} could not be read ({}); \
             they are listed with no deadline from one",
            said.failure()
        ));
        run_json(ask(LISTED), ctx.timeout, false)
    }

    /// Every pull request of the reader's with a thread waiting on them; what
    /// the forge would not give of one it gave is noted in `notes`.
    fn read(&self, ctx: &ProviderContext, notes: &mut Vec<String>) -> ProviderResult {
        let login = github_login(ctx, self.config.host.as_deref())?;
        let mut items = Vec::new();
        for repo in &self.config.repos {
            let (owner, name) = repo
                .split_once('/')
                .ok_or_else(|| ProviderError(format!("repo '{repo}' is not owner/name")))?;

            let prs = self.list(ctx, repo, notes)?;

            for pr in prs.as_array().cloned().unwrap_or_default() {
                let number = pr.get("number").and_then(Value::as_u64).unwrap_or(0);
                let mut gql = gh_command(self.config.host.as_deref());
                gql.args(["api", "graphql", "-f", &format!("query={THREADS_QUERY}")])
                    .args(["-F", &format!("owner={owner}")])
                    .args(["-F", &format!("repo={name}")])
                    .args(["-F", &format!("number={number}")]);
                let response = run_json(gql, ctx.timeout, false)?;
                let threads = response
                    .pointer("/data/repository/pullRequest/reviewThreads/nodes")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();

                let mut discussions: Vec<Value> = Vec::new();
                let mut latest: Option<Value> = None;
                for thread in threads {
                    if thread
                        .get("isResolved")
                        .and_then(Value::as_bool)
                        .unwrap_or(true)
                    {
                        continue;
                    }
                    let comments = thread
                        .pointer("/comments/nodes")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    let comment = comments.last().cloned().unwrap_or(json!({}));
                    let author = comment
                        .pointer("/author/login")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    // Answered: the user wrote the last message, or reacted
                    // to it.
                    if author == login {
                        continue;
                    }
                    let reacted = comment
                        .pointer("/reactions/nodes")
                        .and_then(Value::as_array)
                        .is_some_and(|nodes| {
                            nodes.iter().any(|node| {
                                node.pointer("/user/login").and_then(Value::as_str)
                                    == Some(login.as_str())
                            })
                        });
                    if reacted {
                        continue;
                    }
                    let messages: Vec<Value> = comments
                        .iter()
                        .map(|c| {
                            let mut message = json!({
                                "author": c.pointer("/author/login").and_then(Value::as_str).unwrap_or(""),
                                "text": c.get("body").and_then(Value::as_str).unwrap_or(""),
                                "when": c.get("updatedAt").and_then(Value::as_str).unwrap_or(""),
                            });
                            let reactions = super::github::reactions_json(c.pointer("/reactions/nodes"));
                            if reactions.as_array().is_some_and(|list| !list.is_empty()) {
                                message["reactions"] = reactions;
                            }
                            if let Some(id) = c.get("id").and_then(Value::as_str) {
                                message["react"] =
                                    super::github::target_json(self.config.host.as_deref(), id);
                            }
                            message
                        })
                        .collect();
                    // The thread's own words label it where a pull request has
                    // several (§FS-007-matters.3).
                    let label: String = comment
                        .get("body")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .lines()
                        .next()
                        .unwrap_or("")
                        .chars()
                        .take(120)
                        .collect();
                    discussions.push(json!({
                        "label": format!("{author}: {label}"),
                        "messages": messages,
                    }));
                    let when = comment.get("updatedAt").cloned().unwrap_or(Value::Null);
                    if latest.is_none() {
                        latest = Some(when);
                    }
                }
                if discussions.is_empty() {
                    continue;
                }
                // One report of the pull request, carrying every thread of it
                // still waiting for an answer.
                items.push(Item {
                    id: format!("github-threads:{repo}#{number}"),
                    project: ctx.project_id.clone(),
                    source: "github-threads".to_string(),
                    kind: ItemKind::Pr,
                    role: None,
                    title: pr
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    url: pr.get("url").and_then(Value::as_str).map(String::from),
                    state: None,
                    needs_response: true,
                    updated_at: parse_github_time(latest.as_ref().unwrap_or(&Value::Null)),
                    raw: report(repo, discussions, &pr, self.config.milestone_due),
                });
            }
        }
        Ok(items)
    }
}

/// The report of one pull request: its repository, its unanswered threads,
/// and the deadline the milestone it sits in states, with the milestone as
/// the reason for it, as `github-prs` reports the same pull request
/// (§FS-022-deadlines.2.1, §FS-022-deadlines.2.5).
fn report(repo: &str, discussions: Vec<Value>, listed: &Value, due: MilestoneDue) -> Value {
    let mut raw = json!({ "repo": repo, "threads": discussions });
    due.said(listed).carry(&mut raw);
    raw
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The listing asks for the milestone unless the block says `off`, and
    /// the report carries its due date as the hard deadline by default, with
    /// the milestone as its reason, as the search's report of the same pull
    /// request does (§FS-001-forge-interface.1, §FS-022-deadlines.2.1).
    #[test]
    fn a_listed_pull_requests_milestone_is_its_deadline_unless_the_block_says_off() {
        let block = |extra: Value| {
            let mut config = json!({ "provider": "github-threads", "repos": ["acme/widget"] });
            for (key, value) in extra.as_object().unwrap() {
                config[key] = value.clone();
            }
            GithubThreads::from_config(&config)
                .unwrap()
                .config
                .milestone_due
        };
        let listed = json!({ "number": 42, "title": "Widen the retry window",
            "milestone": { "title": "v0.9", "dueOn": "2026-12-10T07:00:00Z" } });

        let default = block(json!({}));
        assert_eq!(default.listed(LISTED), "number,title,url,milestone");
        let raw = report("acme/widget", Vec::new(), &listed, default);
        assert_eq!(raw[crate::deadline::HARD], "2026-12-10T07:00:00Z");
        assert_eq!(raw[crate::deadline::HARD_REASON], "milestone v0.9");
        assert!(raw.get(crate::deadline::SOFT).is_none(), "{raw}");
        assert!(raw.get(crate::deadline::SOFT_REASON).is_none(), "{raw}");

        let soft = report(
            "acme/widget",
            Vec::new(),
            &listed,
            block(json!({ "milestone_due": "soft" })),
        );
        assert_eq!(soft[crate::deadline::SOFT], "2026-12-10T07:00:00Z");
        assert_eq!(soft[crate::deadline::SOFT_REASON], "milestone v0.9");
        assert!(soft.get(crate::deadline::HARD).is_none(), "{soft}");
        assert!(soft.get(crate::deadline::HARD_REASON).is_none(), "{soft}");

        let off = block(json!({ "milestone_due": "off" }));
        assert_eq!(off.listed(LISTED), LISTED);
        assert_eq!(
            report("acme/widget", Vec::new(), &listed, off),
            json!({ "repo": "acme/widget", "threads": [] })
        );
        // A pull request in no milestone states nothing.
        assert_eq!(
            report("acme/widget", Vec::new(), &json!({ "number": 42 }), default),
            json!({ "repo": "acme/widget", "threads": [] })
        );
    }
}
