//! Issues on GitHub, split by role (§FS-001-forge-interface.1):
//! - author: issues the user opened (`gh search issues --author @me`)
//! - participant: issues the user is otherwise involved in — commented on,
//!   assigned, or mentioned in (`gh search issues --involves @me`)
//!
//! A source may also follow a label or opt in to every open issue in its named
//! repositories (§FS-001-forge-interface.1). These questions reach work the
//! reader has never touched, under the role its `author.login` establishes.
//! The open answer covers followed labels without redundant searches
//! (§FS-001-forge-interface.8.1).
//!
//! Role and label questions can search the whole forge with no `repos`, so an
//! issue filed against a stranger's project is followed like any other. The
//! open question requires named repositories (§FS-001-forge-interface.1).
//! Role questions include closed issues, with their conversations — which lets a
//! closed issue somebody is still talking on keep its place under Recent, and
//! lets the one nobody is talking on leave (§FS-003-feed-categories.2). What
//! bounds the search instead of a repository list is time:
//! `updated_within_days`.

use std::collections::HashMap;

use chrono::{Duration, Utc};
use serde::Deserialize;
use serde_json::Value;

use crate::feed::model::Item;
use crate::feed::provider::{
    command_exists, run_json, Fetched, Provider, ProviderContext, ProviderError, ProviderResult,
};
use crate::feed::providers::github::{self, MilestoneDue};
use crate::feed::providers::{
    gh_command, github_login, names_under, parse_config, parse_github_time,
};
use crate::forge::{policy, Issue, IssueDependency, Message, Role};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    #[allow(dead_code)]
    provider: String,
    /// Repositories to search, as `owner/name`. Empty — the default — searches
    /// the whole forge for role and label questions. Open coverage requires
    /// named repositories (§FS-001-forge-interface.1).
    #[serde(default)]
    repos: Vec<String>,
    /// Include issues the user opened. On unless switched off — it is the
    /// search this source began as; off is for a block that follows labels or
    /// open issues alone (§FS-001-forge-interface.1).
    #[serde(default = "crate::feed::providers::enabled")]
    authored: bool,
    /// Include issues the user takes part in but did not open.
    #[serde(default = "crate::feed::providers::enabled")]
    participating: bool,
    /// Follow every open issue in the named repositories, whoever opened it
    /// and whatever its labels. Opt-in (§FS-001-forge-interface.1).
    #[serde(default)]
    open: bool,
    /// Labels to follow: the open issues carrying any of them are reported
    /// whoever is in them (§FS-001-forge-interface.1). One search per label
    /// unless covered by `open` (§FS-001-forge-interface.8.1); a full answer
    /// fails rather than answering in part.
    #[serde(default)]
    labels: Vec<String>,
    /// How far back to look. Older issues are not fetched at all, whatever
    /// their state; this is what keeps a forge-wide search bounded. Zero
    /// removes the bound.
    #[serde(default = "default_window_days")]
    updated_within_days: u64,
    /// Maximum issues per search question.
    #[serde(default = "default_limit")]
    limit: u32,
    /// Fetch each issue's comments, for the thread view and for deciding
    /// whether the issue awaits a reply. Distinct issues with comments share
    /// requests in batches of at most 20 (§FS-001-forge-interface.8.3).
    #[serde(default = "crate::feed::providers::enabled")]
    comments: bool,
    /// Count an issue nobody has taken as work awaiting somebody
    /// (§FS-003-feed-categories.4). Off unless asked for: it is the right
    /// reading of a backlog you are answerable for, and the wrong reading of
    /// every repository you have ever commented in.
    #[serde(default)]
    unclaimed: bool,
    /// Which deadline the due date of the milestone an issue sits in is:
    /// `"hard"`, the default, `"soft"`, or `"off"` for none, and then no
    /// milestone is asked for (§FS-001-forge-interface.1).
    #[serde(default)]
    milestone_due: MilestoneDue,
    #[serde(default)]
    host: Option<String>,
}

fn default_window_days() -> u64 {
    30
}

fn default_limit() -> u32 {
    30
}

pub struct GithubIssues {
    config: Config,
}

/// Bound each comment request while filling it before starting another
/// (§FS-001-forge-interface.8.3).
const COMMENTS_BATCH_SIZE: usize = 20;

/// Keep the existing conversation and reaction limits in every alias
/// (§FS-001-forge-interface.8.3).
const COMMENTS_SELECTION: &str = "comments(last:30){nodes{\
id author{login} body createdAt \
reactions(first:50){nodes{content user{login}}}\
}}";

/// A distinct conversation and its destination in the collected issues. Alias
/// positions carry answers back without confusing equal issue numbers across
/// repositories (§FS-001-forge-interface.8.3).
struct CommentRead {
    issue_index: usize,
    repo: String,
    number: u64,
}

/// What a search reports about an issue. `comments.totalCount` is what lets us
/// skip empty conversations, so they consume neither a comment alias nor a
/// follow-up request (§FS-001-forge-interface.8.3).
///
/// `author` is what label and open searches read the role off: they asked about
/// the work, not about the reader, so who opened the issue is the only thing
/// that says whose it is (§FS-001-forge-interface.1).
const SEARCH_SELECTION: &str = "... on Issue{\
number title url updatedAt state repository{nameWithOwner} \
author{login} assignees(first:20){nodes{login}} labels(first:20){nodes{name}} \
comments{totalCount} \
blockedBy(first:50){nodes{number title url state repository{nameWithOwner}}}}";

/// One question a search asks of the forge. The two role questions know the
/// reader's role by construction; label and open questions read the actual
/// author (§FS-001-forge-interface.1).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Question<'a> {
    /// Issues the user opened.
    Authored,
    /// Issues the user takes part in but did not open.
    Involves,
    /// Every open issue in the source's repositories (§FS-001-forge-interface.1).
    Open,
    /// Open issues carrying this label, whoever is in them.
    Labelled(&'a str),
}

impl Question<'_> {
    /// The role the reader holds on an issue this question found. Label and
    /// open searches read it from who opened the issue, so a followed issue lands
    /// where its kind lands (§FS-003-feed-categories.1).
    fn role(&self, found: &Value, login: &str) -> Role {
        match self {
            Question::Authored => Role::Author,
            Question::Involves => Role::Reviewer,
            Question::Open | Question::Labelled(_) => {
                let author = found.pointer("/author/login").and_then(Value::as_str);
                if author == Some(login) {
                    Role::Author
                } else {
                    Role::Reviewer
                }
            }
        }
    }
}

/// A label as a search term: quoted where it has whitespace in it, since the
/// forge's search syntax ends a bare term at the first space.
fn quoted(label: &str) -> String {
    if label.chars().any(char::is_whitespace) {
        format!("\"{}\"", label.replace('"', ""))
    } else {
        label.to_string()
    }
}

/// A search question that returned as many issues as it was allowed to has not
/// answered: it may have delivered a prefix nobody can size, and a queue shown
/// as a fraction of itself reads as the whole queue
/// (§FS-001-forge-interface.1, §FS-001-forge-interface.6).
fn search_is_full(question: Question<'_>, found: usize, limit: u32) -> Result<(), ProviderError> {
    if (found as u64) < u64::from(limit) {
        return Ok(());
    }

    let (answer, remedy) = match question {
        Question::Authored => (
            format!("{found} issues matched the authored question"),
            "raise `limit`, narrow `repos`, or shorten `updated_within_days`",
        ),
        Question::Involves => (
            format!("{found} issues matched the participating question"),
            "raise `limit`, narrow `repos`, or shorten `updated_within_days`",
        ),
        Question::Open => (
            format!("{found} issues matched the open question"),
            "raise `limit`, narrow `repos` or `updated_within_days`, or disable `open` and follow narrower `labels`",
        ),
        Question::Labelled(label) => (
            format!("{found} open issues carry the label `{label}`"),
            "raise `limit`, narrow `repos` or `updated_within_days`, or narrow `labels`",
        ),
    };
    Err(ProviderError(format!(
        "{answer}, which is this source's `limit` of {limit}; matching work may remain — \
         {remedy} to obtain a complete answer"
    )))
}

#[cfg(test)]
fn label_search_is_full(label: &str, found: usize, limit: u32) -> Result<(), ProviderError> {
    search_is_full(Question::Labelled(label), found, limit)
}

impl GithubIssues {
    /// Accept enabled issue questions; only opt-in open coverage requires
    /// named repositories (§FS-001-forge-interface.1).
    pub fn from_config(config: &Value) -> Result<Self, ProviderError> {
        let config: Config = parse_config(config)?;
        if config.open && config.repos.is_empty() {
            return Err(ProviderError(
                "github-issues: `open` requires nonempty `repos` naming the repositories to follow"
                    .to_string(),
            ));
        }
        // A source that asks nothing would answer "nothing" forever, and an
        // empty section has to mean there is nothing waiting
        // (§FS-001-forge-interface.6).
        if !config.authored && !config.participating && !config.open && config.labels.is_empty() {
            return Err(ProviderError(
                "github-issues asks nothing: `authored`, `participating`, and `open` are all off and \
                 `labels` is empty — turn one on, name a label to follow, or drop the block"
                    .to_string(),
            ));
        }
        Ok(GithubIssues { config })
    }

    /// What this source asked ephor to make of an issue nobody has taken.
    fn unclaimed(&self) -> policy::Unclaimed {
        if self.config.unclaimed {
            policy::Unclaimed::Awaits
        } else {
            policy::Unclaimed::Ignored
        }
    }

    /// What bounds every one of this source's searches: the kind, the
    /// repositories, and the window. Repository qualifiers are OR'd by the
    /// forge, so a source watching several repositories asks about all of them
    /// in one question rather than one question each. Open coverage shares
    /// the default 30-day window, with zero unbounded (§FS-001-forge-interface.1).
    fn bounds(&self) -> String {
        let mut bounds = String::from("is:issue");
        for repo in &self.config.repos {
            bounds.push_str(&format!(" repo:{repo}"));
        }
        if self.config.updated_within_days > 0 {
            let since = Utc::now() - Duration::days(self.config.updated_within_days as i64);
            bounds.push_str(&format!(" updated:>={}", since.format("%Y-%m-%d")));
        }
        bounds.push_str(" sort:updated-desc");
        bounds
    }

    /// One question as the forge's own search syntax. Open coverage asks for
    /// work without any role or label qualifier (§FS-001-forge-interface.1).
    fn query(&self, question: Question<'_>) -> String {
        let bounds = self.bounds();
        match question {
            Question::Authored => format!("{bounds} author:@me"),
            Question::Involves => format!("{bounds} involves:@me"),
            Question::Open => format!("{bounds} state:open"),
            // Following a label is following work, so only what is open is
            // asked for: the closed would spend the limit on history
            // (§FS-001-forge-interface.1).
            Question::Labelled(label) => {
                format!("{bounds} label:{} state:open", quoted(label))
            }
        }
    }

    /// Every question, asked in one request (§FS-001-forge-interface.8.1), in
    /// the order they were asked in. Check raw answer completeness before
    /// role classification or deduplication (§FS-001-forge-interface.1).
    fn search<'q>(
        &self,
        ctx: &ProviderContext,
        questions: &[Question<'q>],
        notes: &mut Vec<String>,
    ) -> Result<Vec<(Question<'q>, Vec<Value>)>, ProviderError> {
        let searches: Vec<github::Search> = questions
            .iter()
            .enumerate()
            .map(|(index, question)| github::Search {
                alias: format!("q{index}"),
                query: self.query(*question),
            })
            .collect();
        let searched = github::search(
            self.config.host.as_deref(),
            &searches,
            &self.config.milestone_due.selection(SEARCH_SELECTION),
            self.config.limit,
            ctx.timeout,
        )?;
        notes.extend(searched.notes);
        let mut answers = searched.found;
        let mut found = Vec::new();
        for (index, question) in questions.iter().enumerate() {
            let nodes = answers.remove(&format!("q{index}")).unwrap_or_default();
            search_is_full(*question, nodes.len(), self.config.limit)?;
            found.push((*question, nodes));
        }
        Ok(found)
    }

    /// Hydrate distinct conversations in filled, bounded alias batches
    /// (§FS-001-forge-interface.8.3). Read available aliases even on an
    /// unsuccessful exit: a failed sibling must not discard successful data.
    /// Unavailable conversations stay empty, without per-issue retries, and
    /// later batches are still read.
    fn messages(
        &self,
        ctx: &ProviderContext,
        reads: &[CommentRead],
        issues: &mut [Issue],
        login: &str,
    ) {
        for batch in reads.chunks(COMMENTS_BATCH_SIZE) {
            let mut query = String::from("query{");
            for (alias, read) in batch.iter().enumerate() {
                let Some((owner, name)) = read.repo.split_once('/') else {
                    continue;
                };
                let owner = serde_json::json!(owner);
                let name = serde_json::json!(name);
                let number = read.number;
                query.push_str(&format!(
                    "c{alias}:repository(owner:{owner},name:{name}){{issue(number:{number}){{{COMMENTS_SELECTION}}}}}"
                ));
            }
            query.push('}');
            let mut gql = gh_command(self.config.host.as_deref());
            gql.args(["api", "graphql", "-f", &format!("query={query}")]);
            let Ok(response) = run_json(gql, ctx.timeout, true) else {
                continue;
            };
            for (alias, read) in batch.iter().enumerate() {
                if let Some(nodes) = response
                    .pointer(&format!("/data/c{alias}/issue/comments/nodes"))
                    .and_then(Value::as_array)
                {
                    issues[read.issue_index].messages = nodes
                        .iter()
                        .map(|node| message(node, login, self.config.host.as_deref()))
                        .collect();
                }
            }
        }
    }

    /// Normalize a valid, distinct search result without fetching comments;
    /// conversations are hydrated together (§FS-001-forge-interface.8.3).
    /// The milestone's date is reported under the deadline `due` names, with
    /// the milestone as the reason for it (§FS-001-forge-interface.1).
    fn issue(found: &Value, key: String, role: Role, due: MilestoneDue) -> Issue {
        let url = found.get("url").and_then(Value::as_str).map(String::from);
        let milestone = due.said(found);
        // Who holds it, read once: `assigned` is the same fact counted rather
        // than named (§FS-005-dispatch.31), and deriving it here is what keeps
        // the two from drifting apart on a later change to either read.
        let assignees = names_under(found, "/assignees/nodes", "login");
        Issue {
            key,
            title: found
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            status: found
                .get("state")
                .and_then(Value::as_str)
                .filter(|state| !state.is_empty())
                .map(|state| state.to_lowercase()),
            url,
            updated_at: parse_github_time(found.get("updatedAt").unwrap_or(&Value::Null)),
            role,
            // Reported as a fact whatever the source asked for; what it means
            // is the policy's to decide (§FS-001-forge-interface.3). Absent
            // from the search result is not "nobody has it" — it is a field
            // that did not come back, so it stays unsaid.
            assigned: assignees.as_ref().map(|held| !held.is_empty()),
            assignees,
            labels: names_under(found, "/labels/nodes", "name"),
            blocked_by: found
                .pointer("/blockedBy/nodes")
                .and_then(Value::as_array)
                .map(|nodes| nodes.iter().filter_map(dependency).collect()),
            messages: Vec::new(),
            soft_deadline: milestone.soft,
            hard_deadline: milestone.hard,
            deadline_reason: milestone.reason,
        }
    }
}

/// A dependency node from the same search result as its issue. Kept in the
/// batched selection so a refresh does not make one API call per ticket
/// (§FS-001-forge-interface.8).
fn dependency(found: &Value) -> Option<IssueDependency> {
    let number = found.get("number").and_then(Value::as_u64)?;
    let repo = repo_of(found)?;
    Some(IssueDependency {
        key: format!("{repo}#{number}"),
        title: found
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        status: found
            .get("state")
            .and_then(Value::as_str)
            .filter(|state| !state.is_empty())
            .map(|state| state.to_lowercase()),
        url: found.get("url").and_then(Value::as_str).map(String::from),
    })
}

/// `owner/name` for a search result: from `repository.nameWithOwner`, or from
/// the issue url for a host that does not fill it in.
fn repo_of(found: &Value) -> Option<String> {
    if let Some(name) = found
        .pointer("/repository/nameWithOwner")
        .and_then(Value::as_str)
        .filter(|name| name.contains('/'))
    {
        return Some(name.to_string());
    }
    let url = found.get("url").and_then(Value::as_str)?;
    let path = url.split("://").nth(1)?;
    let mut segments = path.split('/').skip(1);
    let owner = segments.next().filter(|part| !part.is_empty())?;
    let name = segments.next().filter(|part| !part.is_empty())?;
    Some(format!("{owner}/{name}"))
}

/// One GraphQL comment node as an interface message. Whether it is the user's
/// own is decided here — policy stays identity-agnostic
/// (§FS-001-forge-interface.3).
fn message(node: &Value, login: &str, host: Option<&str>) -> Message {
    let author = node
        .pointer("/author/login")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let reactions = super::github::reactions_json(node.pointer("/reactions/nodes"));
    Message {
        mine: author == login,
        author,
        text: node
            .get("body")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        when: node
            .get("createdAt")
            .and_then(Value::as_str)
            .and_then(|when| chrono::DateTime::parse_from_rfc3339(when).ok())
            .map(|when| when.with_timezone(&Utc)),
        reactions: serde_json::from_value(reactions)
            .map(|list: Vec<crate::forge::Reaction>| {
                list.into_iter()
                    .map(|mut reaction| {
                        reaction.mine = reaction.users.iter().any(|user| user == login);
                        reaction
                    })
                    .collect()
            })
            .unwrap_or_default(),
        react: node
            .get("id")
            .and_then(Value::as_str)
            .map(|id| super::github::target_json(host, id))
            .unwrap_or(Value::Null),
        // GitHub tracks no task on an issue comment; a checklist there is
        // prose in the body, not something the forge holds a state for.
        task: Value::Null,
        // GitHub puts an upload in the body as a link, which the text already
        // carries, so it reports no list: not reported, rather than none
        // (§FS-001-forge-interface.1).
        attachments: None,
    }
}

impl Provider for GithubIssues {
    fn name(&self) -> &'static str {
        "github-issues"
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

impl GithubIssues {
    /// Reuse open coverage for labels, retain closed-inclusive role questions,
    /// and deduplicate with author precedence (§FS-001-forge-interface.8.1)
    /// before hydrating distinct conversations (§FS-001-forge-interface.8.3).
    /// What the forge would not give of a row it gave is noted in `notes`.
    fn read(&self, ctx: &ProviderContext, notes: &mut Vec<String>) -> ProviderResult {
        let login = github_login(ctx, self.config.host.as_deref())?;
        let mut issues: Vec<Issue> = Vec::new();
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut comments = Vec::new();

        // Authored and actual-role open answers precede involves, preserving
        // author precedence even with authored off (§FS-001-forge-interface.8.1).
        let mut questions: Vec<Question> = Vec::new();
        if self.config.authored {
            questions.push(Question::Authored);
        }
        if self.config.open {
            questions.push(Question::Open);
        }
        if self.config.participating {
            questions.push(Question::Involves);
        }
        // Open covers every label under the same bounds without filtering its
        // other issues or repeating label searches (§FS-001-forge-interface.8.1).
        if !self.config.open {
            questions.extend(self.config.labels.iter().map(|l| Question::Labelled(l)));
        }
        for (question, nodes) in self.search(ctx, &questions, notes)? {
            for found in nodes {
                let Some(number) = found.get("number").and_then(Value::as_u64) else {
                    continue;
                };
                let Some(repo) = repo_of(&found) else {
                    continue;
                };
                let key = format!("{repo}#{number}");
                let role = question.role(&found, &login);
                // Merge roles before hydration; each canonical issue is read
                // at most once (§FS-001-forge-interface.8.3).
                if let Some(&index) = seen.get(&key) {
                    if role == Role::Author {
                        issues[index].role = role;
                    }
                    continue;
                }
                let issue_index = issues.len();
                seen.insert(key.clone(), issue_index);
                issues.push(Self::issue(&found, key, role, self.config.milestone_due));
                if self.config.comments
                    && found
                        .pointer("/comments/totalCount")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                        > 0
                {
                    comments.push(CommentRead {
                        issue_index,
                        repo,
                        number,
                    });
                }
            }
        }
        self.messages(ctx, &comments, &mut issues, &login);
        let items: Vec<Item> = issues
            .iter()
            .map(|issue| {
                policy::issue_item("github-issues", &ctx.project_id, issue, self.unclaimed())
            })
            .collect();
        Ok(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_repository_comes_from_the_field_or_falls_back_to_the_url() {
        let named = json!({ "repository": { "nameWithOwner": "acme/widget" } });
        assert_eq!(repo_of(&named).as_deref(), Some("acme/widget"));

        let from_url = json!({ "url": "https://github.com/earendil-works/pi/issues/7951" });
        assert_eq!(repo_of(&from_url).as_deref(), Some("earendil-works/pi"));

        // An enterprise host has extra path depth in the origin, not the path.
        let enterprise = json!({ "url": "https://git.example.com/team/app/issues/3" });
        assert_eq!(repo_of(&enterprise).as_deref(), Some("team/app"));

        assert_eq!(repo_of(&json!({})), None);
    }

    #[test]
    fn a_blocking_issue_keeps_its_identity_and_state() {
        let node = json!({
            "number": 225,
            "title": "Keep coordinates inside declaration bodies",
            "url": "https://github.com/agent-grounds/grund/issues/225",
            "state": "CLOSED",
            "repository": { "nameWithOwner": "agent-grounds/grund" }
        });
        let dependency = dependency(&node).unwrap();
        assert_eq!(dependency.key, "agent-grounds/grund#225");
        assert_eq!(dependency.status.as_deref(), Some("closed"));
        assert_eq!(
            dependency.url.as_deref(),
            Some("https://github.com/agent-grounds/grund/issues/225")
        );
        assert!(SEARCH_SELECTION.contains("blockedBy(first:50)"));
    }

    #[test]
    fn a_comment_node_becomes_a_message_that_knows_whose_it_is() {
        let node = json!({
            "id": "IC_1",
            "author": { "login": "me" },
            "body": "on it",
            "createdAt": "2026-08-01T10:00:00Z",
            "reactions": { "nodes": [
                { "content": "THUMBS_UP", "user": { "login": "me" } },
                { "content": "ROCKET", "user": { "login": "them" } }
            ] }
        });
        let message = message(&node, "me", None);
        assert!(message.mine);
        assert_eq!(message.text, "on it");
        assert_eq!(message.reactions[0].emoji, "👍");
        assert!(message.reactions[0].mine);
        assert!(!message.reactions[1].mine);
        assert_eq!(message.react["subject_id"], "IC_1");

        let theirs = message_of("them");
        assert!(!theirs.mine);
    }

    fn message_of(author: &str) -> Message {
        message(
            &json!({ "author": { "login": author }, "body": "" }),
            "me",
            None,
        )
    }

    #[test]
    fn a_closed_issue_is_still_reported_and_lands_under_recent() {
        let config = json!({ "provider": "github-issues" });
        let provider = GithubIssues::from_config(&config).unwrap();
        // No repos: the whole forge. No state filter: closed included.
        assert!(provider.config.repos.is_empty());
        assert_eq!(provider.config.updated_within_days, 30);
        assert!(provider.config.participating);

        let issue = Issue {
            key: "earendil-works/pi#7951".to_string(),
            title: "OSC 8 hyperlinks disabled on VTE terminals".to_string(),
            status: Some("closed".to_string()),
            url: None,
            updated_at: Utc::now(),
            role: Role::Author,
            assigned: None,
            assignees: None,
            labels: None,
            blocked_by: None,
            messages: Vec::new(),
            soft_deadline: None,
            hard_deadline: None,
            deadline_reason: None,
        };
        let item = policy::issue_item("github-issues", "hub", &issue, policy::Unclaimed::Ignored);
        assert_eq!(item.id, "github-issues:earendil-works/pi#7951");
        assert!(item.is_finished());
        assert!(item.within_recent_window(Utc::now(), 7));
    }

    /// A milestone's due date is the hard deadline unless the block says
    /// `soft` or `off` (§FS-001-forge-interface.1): asked for with the
    /// milestone's title, reported under the deadline named with the
    /// milestone as its reason, and with `off` neither asked for nor read,
    /// whatever the row carries (§FS-022-deadlines.2.1).
    #[test]
    fn a_milestone_date_is_the_hard_deadline_unless_the_block_says_otherwise() {
        let node = json!({
            "number": 7,
            "title": "Ship the release notes",
            "repository": { "nameWithOwner": "acme/widget" },
            "milestone": { "title": "v0.9", "dueOn": "2026-12-10T07:00:00Z" }
        });
        let due = |config: Value| {
            GithubIssues::from_config(&config)
                .map(|provider| provider.config.milestone_due)
                .map_err(|err| err.0)
        };
        let read = |milestone_due| {
            let issue = GithubIssues::issue(
                &node,
                "acme/widget#7".to_string(),
                Role::Author,
                milestone_due,
            );
            (
                issue.soft_deadline,
                issue.hard_deadline,
                issue.deadline_reason,
            )
        };
        let at = Some("2026-12-10T07:00:00Z".to_string());
        let why = Some("milestone v0.9".to_string());

        // Left out, it is the hard deadline, and the search asks for it.
        let default = due(json!({ "provider": "github-issues" })).unwrap();
        assert_eq!(default, MilestoneDue::Hard);
        assert!(default
            .selection(SEARCH_SELECTION)
            .ends_with(" milestone{title dueOn}}"));
        assert_eq!(read(default), (None, at.clone(), why.clone()));
        let hard = due(json!({ "provider": "github-issues", "milestone_due": "hard" })).unwrap();
        assert_eq!(hard, default);

        let soft = due(json!({ "provider": "github-issues", "milestone_due": "soft" })).unwrap();
        assert_eq!(read(soft), (at, None, why));

        // Off: the selection is what it was before milestones were read, and
        // a row that carries a milestone anyway states no deadline.
        let off = due(json!({ "provider": "github-issues", "milestone_due": "off" })).unwrap();
        assert_eq!(off.selection(SEARCH_SELECTION), SEARCH_SELECTION);
        assert_eq!(read(off), (None, None, None));
        // A row in a milestone with no date says nothing either.
        let undated = GithubIssues::issue(
            &json!({ "number": 7, "milestone": { "title": "someday", "dueOn": null } }),
            "acme/widget#7".to_string(),
            Role::Author,
            hard,
        );
        assert_eq!(
            (undated.hard_deadline, undated.deadline_reason),
            (None, None)
        );

        // Any other word is refused when the block loads, naming the key.
        let refused = due(json!({ "provider": "github-issues", "milestone_due": "firm" }))
            .expect_err("only hard, soft and off are read");
        assert!(refused.contains("`milestone_due` 'firm'"), "{refused}");
        assert!(refused.contains(r#""hard", "soft", or "off""#), "{refused}");
    }

    /// The search that had no switch gets one, and it is on
    /// (§FS-001-forge-interface.1): a block written before labels existed asks
    /// exactly what it asked before.
    #[test]
    fn a_block_that_names_no_label_still_asks_both_role_questions() {
        let provider = GithubIssues::from_config(&json!({ "provider": "github-issues" })).unwrap();
        assert!(provider.config.authored);
        assert!(provider.config.participating);
        assert!(provider.config.labels.is_empty());
    }

    /// A source that asks nothing would answer "nothing" forever, and an empty
    /// section has to mean there is nothing waiting (§FS-001-forge-interface.6).
    #[test]
    fn a_source_that_asks_nothing_is_refused_rather_than_run() {
        let err = GithubIssues::from_config(&json!({
            "provider": "github-issues",
            "authored": false,
            "participating": false
        }))
        .err()
        .expect("a block asking nothing is refused");
        assert!(err.0.contains("asks nothing"), "{}", err.0);
        assert!(err.0.contains("labels"), "{}", err.0);

        // One label is enough to be a question.
        assert!(GithubIssues::from_config(&json!({
            "provider": "github-issues",
            "authored": false,
            "participating": false,
            "labels": ["priority"]
        }))
        .is_ok());
    }

    #[test]
    fn each_question_asks_for_itself_and_carries_the_same_bounds() {
        let provider = GithubIssues::from_config(&json!({
            "provider": "github-issues",
            "repos": ["oracle/graalvm-reachability-metadata"],
            "updated_within_days": 0,
            "limit": 40,
            "labels": ["high priority"]
        }))
        .unwrap();

        let authored = provider.query(Question::Authored);
        assert!(authored.contains("author:@me"));
        let involves = provider.query(Question::Involves);
        assert!(involves.contains("involves:@me"));

        // A label search names the label and asks for the open only; no role
        // qualifier, since it asks about the work rather than about the reader
        // (§FS-001-forge-interface.1). A label with a space in it is quoted, or
        // the search would end the term at the space and follow the wrong one.
        let labelled = provider.query(Question::Labelled("high priority"));
        assert!(labelled.contains("label:\"high priority\" state:open"));
        assert!(!labelled.contains("author:@me") && !labelled.contains("involves:@me"));
        // A label without one is left alone, so the common case reads as it is
        // written.
        assert!(provider
            .query(Question::Labelled("priority"))
            .contains("label:priority "));

        // The bounds every question carries are the same ones.
        for query in [&authored, &involves, &labelled] {
            assert!(query.contains("is:issue"));
            assert!(query.contains("repo:oracle/graalvm-reachability-metadata"));
            assert!(query.contains("sort:updated-desc"));
            // `updated_within_days: 0` removes the bound for all of them.
            assert!(!query.contains("updated:>="));
        }

        // The window, where it is asked for, is on every question too.
        let bounded = GithubIssues::from_config(&json!({
            "provider": "github-issues",
            "labels": ["priority"]
        }))
        .unwrap();
        assert!(bounded
            .query(Question::Labelled("priority"))
            .contains("updated:>="));
    }

    /// A label search asked about the work, so whose the issue is comes from
    /// who opened it (§FS-001-forge-interface.1).
    #[test]
    fn a_followed_issue_takes_the_role_of_whoever_opened_it() {
        let mine = json!({ "author": { "login": "me" } });
        let theirs = json!({ "author": { "login": "them" } });
        assert_eq!(
            Question::Labelled("priority").role(&mine, "me"),
            Role::Author
        );
        assert_eq!(
            Question::Labelled("priority").role(&theirs, "me"),
            Role::Reviewer
        );
        // An issue whose author did not come back is nobody's but the
        // participant's — never silently the reader's.
        assert_eq!(
            Question::Labelled("priority").role(&json!({}), "me"),
            Role::Reviewer
        );
        // The role questions still know their answer by construction.
        assert_eq!(Question::Authored.role(&theirs, "me"), Role::Author);
        assert_eq!(Question::Involves.role(&mine, "me"), Role::Reviewer);
    }

    /// A label search as full as it was allowed to be has not answered
    /// (§FS-001-forge-interface.6).
    #[test]
    fn a_label_search_that_fills_its_limit_fails_rather_than_answers_in_part() {
        assert!(label_search_is_full("priority", 16, 30).is_ok());
        let err = label_search_is_full("priority", 30, 30)
            .err()
            .expect("a full page is not an answer");
        assert!(err.0.contains("30 open issues"), "{}", err.0);
        assert!(err.0.contains("priority"), "{}", err.0);
        assert!(err.0.contains("raise `limit`"), "{}", err.0);
        assert!(err.0.contains("narrow `labels`"), "{}", err.0);
    }
}
