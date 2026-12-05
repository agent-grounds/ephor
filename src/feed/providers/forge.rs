//! Adapts any [`Forge`] to the [`Provider`] contract the feed is built from.
//!
//! This is the whole bridge between the two abstractions: a `Provider` is a
//! source of items, a `Forge` answers questions about a code-review host, and
//! [`policy`](crate::forge::policy) turns the latter into the former. Both
//! transports arrive here — the in-process implementations built in below, and
//! anything else via [`ExternalForge`] — so neither gets its own item-building
//! path.

use serde_json::Value;

use crate::feed::config::ActionConfig;
use crate::feed::gate::{Failure, Gate, Scope};
use crate::feed::model::Item;
use crate::feed::provider::{Fetched, Provider, ProviderContext, ProviderError, ProviderResult};
use crate::forge::external::ExternalForge;
use crate::forge::{policy, Capabilities, Forge, GateSubject, Request, Restarted};

pub struct ForgeProvider {
    forge: Box<dyn Forge>,
    config: Value,
    /// Leaked so `Provider::name` can hand out a `&'static str`; a provider
    /// lives for the whole refresh, and there is one per configured forge.
    name: &'static str,
}

impl ForgeProvider {
    pub fn new(forge: Box<dyn Forge>, config: Value) -> Self {
        let name: &'static str = Box::leak(forge.name().into_boxed_str());
        ForgeProvider {
            forge,
            config,
            name,
        }
    }

    /// Build from a configuration block whose `provider` names no built-in
    /// provider: it names a forge, reached out of process. Only an absent
    /// `command` permits convention; unsupported explicit bindings fail here,
    /// before any probe or invocation (§FS-001-forge-interface.2), and remain
    /// visible source failures (§FS-001-forge-interface.6).
    pub fn external(config: &Value) -> Result<Self, ProviderError> {
        let name = config
            .get("provider")
            .and_then(Value::as_str)
            .ok_or_else(|| ProviderError("provider entry is missing 'provider'".to_string()))?
            .to_string();
        let command = match config.get("command") {
            None => None,
            Some(Value::String(command)) => Some(command.clone()),
            Some(_) => {
                return Err(ProviderError(format!(
                    "source '{name}' field 'command' must be a string naming one literal \
                     executable; use a wrapper executable for fixed arguments"
                )));
            }
        };
        Ok(ForgeProvider::new(
            Box::new(ExternalForge::new(name, command)),
            config.clone(),
        ))
    }

    /// The forge itself, for the calls that are not fetches — the writes a
    /// reader makes on one message (§FS-004-quick-actions.5). Item building
    /// stays here; those go straight to the implementation.
    pub fn into_forge(self) -> Box<dyn Forge> {
        self.forge
    }

    /// The failures action on one item: offered on a gate that is red, on an
    /// item that still names its pull request, and only where the forge can
    /// actually say what failed (§FS-004-quick-actions.2). The capability
    /// probe is what makes the third check honest — a forge that answers
    /// nothing here would give the reader a menu entry that prints only its
    /// own refusal.
    ///
    /// A watched branch's row is asked by its branch rather than a number,
    /// which it has none of (§FS-011-command-line.6).
    fn failures_action(&self, item: &Item, capabilities: &Capabilities) -> Vec<ActionConfig> {
        let red = Gate::of(item).is_some_and(|gate| gate.is_red());
        let Some((_, subject)) = GateSubject::of_item(item) else {
            return Vec::new();
        };
        if !red || !capabilities.failures {
            return Vec::new();
        }
        vec![ActionConfig {
            id: "ci-failures".to_string(),
            icon: "✗".to_string(),
            description: "see the CI failures".to_string(),
            command: failures_command(&subject),
            ..ActionConfig::default()
        }]
    }

    /// The restart entries on one item (§FS-004-quick-actions.9): both where
    /// the gate is red, *restart everything* alone where it is not — that is
    /// the one that still has something to do on a gate that is green,
    /// running, or blocked, and *restart what failed* there would be a key
    /// that reports nothing to restart. An item carrying no gate gets neither.
    /// Gated on the capability for the same reason the failures entry is: a
    /// forge that cannot re-run a check should offer no key rather than one
    /// that prints its own refusal (§FS-004-quick-actions.2).
    fn restart_actions(&self, item: &Item, capabilities: &Capabilities) -> Vec<ActionConfig> {
        let Some(gate) = Gate::of(item) else {
            return Vec::new();
        };
        let Some((_, subject)) = GateSubject::of_item(item) else {
            return Vec::new();
        };
        if !capabilities.restart {
            return Vec::new();
        }
        let mut entries = Vec::new();
        if gate.is_red() {
            entries.push(restart_action(&subject, Scope::Failed));
        }
        entries.push(restart_action(&subject, Scope::All));
        entries
    }
}

/// `ephor failures` on the selected item, paged.
///
/// ephor asks itself rather than the forge: naming this forge's CLI in the
/// command would put a vendor tool back in the menu that
/// §FS-001-forge-interface exists to keep it out of. The binary is named by
/// its own path, so the ephor the reader is looking at is the one that
/// answers.
fn failures_command(subject: &GateSubject) -> String {
    let exe = std::env::current_exe()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "ephor".to_string());
    format!(
        "{} failures --project \"$EPHOR_PROJECT\" --source \"$EPHOR_SOURCE\" \
         --repo \"$EPHOR_REPO\" {} 2>&1 | ${{PAGER:-less -R}}",
        super::shell_quote(&exe),
        fourth_coordinate(subject)
    )
}

/// The fourth coordinate of a gate on the command line
/// (§FS-011-command-line.6): the pull request's number from the environment
/// every entry is run in, or the watched branch, written in, since nothing in
/// that environment names it.
fn fourth_coordinate(subject: &GateSubject) -> String {
    match subject {
        GateSubject::PullRequest { .. } => "--number \"$EPHOR_NUMBER\"".to_string(),
        GateSubject::Branch { branch, .. } => format!("--branch {}", super::shell_quote(branch)),
    }
}

/// One restart entry, run as a job: the gate answers minutes later and asks
/// nothing meanwhile, so taking the interface for it would be paying the
/// screen for a command that never needed it (§FS-005-dispatch.17).
fn restart_action(subject: &GateSubject, scope: Scope) -> ActionConfig {
    let exe = std::env::current_exe()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "ephor".to_string());
    ActionConfig {
        id: match scope {
            Scope::Failed => "restart-failed".to_string(),
            Scope::All => "restart-all".to_string(),
        },
        icon: "⟳".to_string(),
        description: match scope {
            // Named for what the verb actually does rather than for the
            // cheapest thing it might do: a restart at this scope is the
            // failing gate *and every gate downstream of it*
            // (§FS-006-project-interface.6), and on a forge that gates across
            // a tree that is most of the tree. A row reading "what failed"
            // over a hundred rebuilt jobs is the label lying about the cost.
            Scope::Failed => "restart what failed, and downstream".to_string(),
            Scope::All => "restart the whole gate".to_string(),
        },
        // ephor asks itself, and the forge answers through the protocol —
        // naming this forge's CLI here would put a vendor tool back in the
        // menu that §FS-001-forge-interface exists to keep out of it.
        command: format!(
            "{} restart --project \"$EPHOR_PROJECT\" --source \"$EPHOR_SOURCE\" \
             --repo \"$EPHOR_REPO\" {} --scope {}",
            super::shell_quote(&exe),
            fourth_coordinate(subject),
            scope.name()
        ),
        background: true,
        // Restarting the whole gate spends an hour of a shared machine pool,
        // and a keystroke away from a cursor is not a decision
        // (§FS-004-quick-actions.9).
        confirm: matches!(scope, Scope::All),
        ..ActionConfig::default()
    }
}

impl Provider for ForgeProvider {
    fn name(&self) -> &'static str {
        self.name
    }

    fn available(&self, _ctx: &ProviderContext) -> bool {
        self.forge.available()
    }

    fn unavailable_reason(&self) -> Option<String> {
        self.forge.unavailable_reason()
    }

    fn quick_actions(&self, item: &Item) -> Vec<ActionConfig> {
        if !self.forge.available() {
            return Vec::new();
        }
        // One probe for the whole menu. It is a process launch, and asking it
        // once per entry meant spawning the extension twice for every item the
        // menu opened on.
        let Ok(capabilities) = self.forge.capabilities() else {
            return Vec::new();
        };
        let mut entries = self.failures_action(item, &capabilities);
        entries.extend(self.restart_actions(item, &capabilities));
        entries
    }

    fn failures(&self, ctx: &ProviderContext, item: &Item) -> Result<Vec<Failure>, ProviderError> {
        let Some((repo, subject)) = GateSubject::of_item(item) else {
            return Err(ProviderError(format!(
                "{} does not name a pull request or a branch to ask about",
                item.id
            )));
        };
        let request = Request::new(self.config.clone(), ctx);
        self.forge.failures(&request, &repo, &subject)
    }

    fn restart(
        &self,
        ctx: &ProviderContext,
        item: &Item,
        scope: Scope,
    ) -> Result<Restarted, ProviderError> {
        let Some((repo, subject)) = GateSubject::of_item(item) else {
            return Err(ProviderError(format!(
                "{} does not name a pull request or a branch to restart",
                item.id
            )));
        };
        // Declared or not asked: ephor degrades to the capability set and
        // never calls a subcommand an implementation did not claim
        // (§FS-001-forge-interface.1). Without this the reader gets whatever
        // an unprepared script prints back, read as an answer.
        if !matches!(self.forge.capabilities(), Ok(capabilities) if capabilities.restart) {
            return Err(ProviderError(format!(
                "{} does not restart a gate",
                self.name
            )));
        }
        let request = Request::new(self.config.clone(), ctx);
        self.forge.restart(&request, &repo, &subject, scope)
    }

    /// Every history at once, flattened, failing on the first failure
    /// (§FS-001-forge-interface.6.1).
    fn fetch(&self, ctx: &ProviderContext) -> ProviderResult {
        match self.answer(ctx, None, None, None).contribution() {
            Some(Ok(items)) => Ok(items),
            Some(Err(why)) => Err(ProviderError(why)),
            None => Ok(Vec::new()),
        }
    }

    fn fetch_histories(&self, ctx: &ProviderContext) -> Fetched {
        self.answer(ctx, None, None, None)
    }
}

impl ForgeProvider {
    /// The `capabilities` probe alone, which is not a data call: what a
    /// refresh narrowed to one capability asks before it may refuse
    /// (§FS-011-command-line.9.2 refusal 5). An executable that is not there
    /// fails the probe the way it fails a fetch.
    pub fn probe(&self) -> Result<Capabilities, ProviderError> {
        if !self.forge.available() {
            return Err(ProviderError(
                self.forge
                    .unavailable_reason()
                    .unwrap_or_else(|| "unavailable (missing tool or secret)".to_string()),
            ));
        }
        self.forge.capabilities()
    }

    /// This block's answer, one history per fetch capability it declares
    /// (§FS-001-forge-interface.6.1). `only` asks that one capability and no
    /// other, and a block that does not declare it is asked nothing
    /// (§FS-011-command-line.9.2); `probed` is the declaration already read,
    /// so a narrowed run probes each block once. `head`, beside `only` of
    /// `pull-requests`, asks one head's pull requests of a block that declared
    /// `pull_requests_by_head`, and a block that did not is asked nothing
    /// (§FS-011-command-line.9.2.1, §FS-001-forge-interface.2).
    ///
    /// The probe's own failure is reported verbatim: it is the first thing
    /// this forge does, so it is where an unreachable host, a crash or a
    /// missing dependency surfaces, and each of those needs its own answer.
    /// Without a declaration the block's answer is one history, its whole one.
    pub fn answer(
        &self,
        ctx: &ProviderContext,
        only: Option<&str>,
        probed: Option<Capabilities>,
        head: Option<&str>,
    ) -> Fetched {
        let capabilities = match probed.map(Ok).unwrap_or_else(|| self.forge.capabilities()) {
            Ok(capabilities) => capabilities,
            Err(err) => return Fetched::whole(Err(err.0)),
        };
        if capabilities == Capabilities::default() {
            // Declaring nothing is indistinguishable from answering nothing, so
            // treat it as the failure it almost always is: the executable ran,
            // but does not speak the protocol.
            return Fetched::whole(Err(format!(
                "{} declared no capabilities — is it answering `capabilities` with JSON?",
                self.name
            )));
        }
        let mut request = Request::new(self.config.clone(), ctx);
        let declared = capabilities.fetches();
        if head.is_some() {
            // Never handed to a block that did not declare it: one that does
            // not know the field would answer for every head
            // (§FS-001-forge-interface.2).
            if !capabilities.pull_requests_by_head || only != Some("pull-requests") {
                return Fetched {
                    samples: None,
                    declared: Some(declared),
                    answers: Vec::new(),
                };
            }
            request.head = head.map(String::from);
        }
        let mut answers = Vec::new();
        // A whole-source probe with no fetch capabilities completed with an
        // empty answer (§FS-001-forge-interface.6.1). Under --only, an empty
        // answers list instead means this block was not asked for any data.
        if only.is_none() && declared.is_empty() {
            answers.push((None, Ok(Vec::new())));
        }
        for fetch in declared.iter().copied() {
            if only.is_some_and(|only| only != fetch) {
                continue;
            }
            let answer = self
                .fetch_one(fetch, &request, ctx, &capabilities)
                .map_err(|err| err.0);
            let failed = answer.is_err();
            answers.push((Some(fetch), answer));
            // A block stops at its first failure, as it always has: the
            // source is then incomplete whatever its later histories say.
            if failed {
                break;
            }
        }
        Fetched {
            samples: None,
            declared: Some(declared),
            answers,
        }
    }

    /// One fetch subcommand, turned into items by policy.
    fn fetch_one(
        &self,
        fetch: &str,
        request: &Request,
        ctx: &ProviderContext,
        capabilities: &Capabilities,
    ) -> ProviderResult {
        let mut items: Vec<Item> = Vec::new();
        match fetch {
            "pull-requests" => {
                let pulls = self.forge.pull_requests(request)?;
                if let Some(head) = &request.head {
                    off_head(head, &pulls)?;
                }
                for pr in pulls {
                    items.push(policy::pull_request_item(self.name, &ctx.project_id, &pr));
                }
            }
            // A watched branch is asked only of a forge that declared it can be
            // (§FS-001-forge-interface.2), and whether it is a row is policy's
            // (§FS-001-forge-interface.3).
            "branch-gates" => {
                for branch in self.forge.branch_gates(request)? {
                    items.extend(policy::branch_gate_item(
                        self.name,
                        &ctx.project_id,
                        &branch,
                    ));
                }
            }
            "issues" => {
                // The same switch the built-in issue source reads, from the
                // same place: a source says whether an issue nobody has taken
                // is work awaiting somebody (§FS-003-feed-categories.4), and an
                // extension is configured no differently from anything else.
                let unclaimed = match self.config.get("unclaimed").and_then(Value::as_bool) {
                    Some(true) => policy::Unclaimed::Awaits,
                    _ => policy::Unclaimed::Ignored,
                };
                for issue in self.forge.issues(request)? {
                    items.push(policy::issue_item(
                        self.name,
                        &ctx.project_id,
                        &issue,
                        unclaimed,
                    ));
                }
            }
            "notices" => {
                for notice in self.forge.notices(request)? {
                    items.push(policy::notice_item(self.name, &ctx.project_id, &notice));
                }
            }
            // The other places people talk, each conversation whole
            // (§FS-001-forge-interface.1).
            _ => {
                for conversation in self.forge.messages(request)? {
                    let mut item =
                        policy::conversation_item(self.name, &ctx.project_id, &conversation);
                    // Offered only where it would work (§FS-004-quick-actions.2):
                    // the probe is the one place the declaration is in hand.
                    if capabilities.settle {
                        crate::matter::offer_settle(&mut item);
                    }
                    items.push(item);
                }
            }
        }
        Ok(items)
    }
}

/// An answer asked by head holds only that head's pull requests: one on any
/// other head, or naming none, fails the whole answer as a malformed field
/// does, so a forge that ignores `head` cannot pass its whole listing off as
/// one branch's (§FS-001-forge-interface.2).
fn off_head(head: &str, pulls: &[crate::forge::PullRequest]) -> Result<(), ProviderError> {
    match pulls
        .iter()
        .find(|pull| pull.branch.as_deref() != Some(head))
    {
        None => Ok(()),
        Some(pull) => Err(ProviderError(format!(
            "asked for {head}'s pull requests, it answered {} {}",
            pull.id,
            match &pull.branch {
                Some(branch) => format!("on {branch}"),
                None => "with no branch".to_string(),
            }
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feed::gate::RepoGate;
    use crate::feed::model::ItemKind;
    use serde_json::json;

    /// A forge that declares exactly what a test needs it to.
    struct Stub {
        capabilities: Capabilities,
    }

    impl Forge for Stub {
        fn name(&self) -> String {
            "stub".to_string()
        }

        fn capabilities(&self) -> Result<Capabilities, ProviderError> {
            Ok(self.capabilities)
        }

        fn failures(
            &self,
            _request: &Request,
            repo: &str,
            subject: &GateSubject,
        ) -> Result<Vec<Failure>, ProviderError> {
            Ok(vec![Failure {
                job: subject.named_in(repo),
                url: None,
                trace: "error: boom".to_string(),
            }])
        }
    }

    fn provider(failures: bool) -> ForgeProvider {
        ForgeProvider::new(
            Box::new(Stub {
                capabilities: Capabilities {
                    pull_requests: true,
                    gate: true,
                    failures,
                    ..Capabilities::default()
                },
            }),
            json!({ "provider": "stub" }),
        )
    }

    /// A forge that can also re-run its gate (§FS-004-quick-actions.9).
    fn restarting() -> ForgeProvider {
        ForgeProvider::new(
            Box::new(Stub {
                capabilities: Capabilities {
                    pull_requests: true,
                    gate: true,
                    failures: true,
                    restart: true,
                    ..Capabilities::default()
                },
            }),
            json!({ "provider": "stub" }),
        )
    }

    fn described(provider: &ForgeProvider, item: &Item) -> Vec<String> {
        provider
            .quick_actions(item)
            .into_iter()
            .map(|action| action.description)
            .collect()
    }

    fn item(gate: Option<Gate>) -> Item {
        // `repo` in raw is what policy records for a forge item; the number
        // comes out of the id.
        let raw = match gate {
            Some(gate) => json!({ "repo": "app", "gate": gate.to_value() }),
            None => json!({ "repo": "app" }),
        };
        Item {
            id: "stub:app/101".to_string(),
            project: "widget".to_string(),
            source: "stub".to_string(),
            kind: ItemKind::Pr,
            role: None,
            title: "Widen the retry window".to_string(),
            url: None,
            state: Some("open".to_string()),
            needs_response: false,
            updated_at: chrono::Utc::now(),
            raw,
        }
    }

    fn gate(passed: u64, failed: u64, blocked: bool) -> Gate {
        Gate {
            repos: vec![RepoGate {
                repo: "app".to_string(),
                passed,
                failed,
                running: 0,
            }],
            blocked,
            blockers: Vec::new(),
        }
    }

    #[test]
    fn the_condition_is_a_red_gate_not_a_kind_of_item() {
        let provider = provider(true);
        let offered = |item: &Item| provider.quick_actions(item).len();

        // Failed jobs, and an all-green gate the forge still refuses: both are
        // red, and both are what a reader opens (§FS-004-quick-actions.4).
        assert_eq!(offered(&item(Some(gate(40, 6, false)))), 1);
        assert_eq!(offered(&item(Some(gate(118, 0, true)))), 1);

        // A green gate has nothing to explain, and neither has an item with no
        // gate at all.
        assert_eq!(offered(&item(Some(gate(40, 0, false)))), 0);
        assert_eq!(offered(&item(None)), 0);

        // An item that no longer names its pull request cannot be asked about.
        let mut anonymous = item(Some(gate(40, 6, false)));
        anonymous.id = "stub:app".to_string();
        assert_eq!(offered(&anonymous), 0);
    }

    #[test]
    fn a_forge_that_cannot_say_what_failed_offers_nothing() {
        // Rather than a menu entry that would only print its own refusal
        // (§FS-004-quick-actions.2).
        assert_eq!(
            provider(false)
                .quick_actions(&item(Some(gate(40, 6, false))))
                .len(),
            0
        );
    }

    #[test]
    fn the_action_asks_ephor_rather_than_naming_the_forges_cli() {
        let command = provider(true).quick_actions(&item(Some(gate(40, 6, false))))[0]
            .command
            .clone();
        assert!(
            command.contains("failures --project \"$EPHOR_PROJECT\""),
            "{command}"
        );
        assert!(command.contains("--source \"$EPHOR_SOURCE\""), "{command}");
        assert!(command.contains("${PAGER:-less -R}"), "{command}");
        // Nothing in it names this forge or a vendor tool (§FS-001-forge-interface).
        assert!(!command.contains("stub"), "{command}");
    }

    /// Which restart is offered follows what it can do
    /// (§FS-004-quick-actions.9): a red gate has both moves available, and a
    /// gate that is not red keeps only the one that still has something to
    /// run — *restart what failed* there would be a key that reports there was
    /// nothing to restart (§FS-004-quick-actions.2).
    #[test]
    fn a_red_gate_is_offered_both_restarts_and_a_gate_that_is_not_only_the_whole_one() {
        let provider = restarting();
        assert_eq!(
            described(&provider, &item(Some(gate(40, 6, false)))),
            [
                "see the CI failures",
                "restart what failed, and downstream",
                "restart the whole gate"
            ]
        );
        // Green jobs under a forge that refuses the merge is red too, and both
        // moves still apply to it.
        assert_eq!(
            described(&provider, &item(Some(gate(118, 0, true)))),
            [
                "see the CI failures",
                "restart what failed, and downstream",
                "restart the whole gate"
            ]
        );
        // A green gate: nothing failed to read and nothing failed to re-run,
        // and the whole gate is still worth running when the merge commit
        // itself is what is suspect.
        assert_eq!(
            described(&provider, &item(Some(gate(40, 0, false)))),
            ["restart the whole gate"]
        );
        // No gate is no restart: the fact is the item's, not the project's.
        assert!(described(&provider, &item(None)).is_empty());
    }

    /// A forge that reports a gate it cannot re-run is an ordinary
    /// implementation, and gets no restart key (§FS-004-quick-actions.2).
    #[test]
    fn a_forge_that_cannot_restart_is_offered_no_restart() {
        assert_eq!(
            described(&provider(true), &item(Some(gate(40, 6, false)))),
            ["see the CI failures"]
        );
    }

    /// The expensive move asks first, and both run beneath the screen: a gate
    /// answers minutes later and asks nothing meanwhile
    /// (§FS-004-quick-actions.9, §FS-005-dispatch.17).
    #[test]
    fn restarting_everything_is_confirmed_and_both_run_as_jobs() {
        let provider = restarting();
        let entries = provider.quick_actions(&item(Some(gate(40, 6, false))));
        let failed = entries
            .iter()
            .find(|entry| entry.id == "restart-failed")
            .expect("the cheap one");
        let all = entries
            .iter()
            .find(|entry| entry.id == "restart-all")
            .expect("the expensive one");
        assert!(failed.background && all.background);
        assert!(!failed.confirm, "the ordinary case is one keystroke");
        assert!(
            all.confirm,
            "an hour of a shared machine pool is a decision"
        );
        // ephor asks itself and the forge answers through the protocol; naming
        // this forge's CLI here would put a vendor tool back in the menu.
        assert!(
            failed.command.contains("restart --project"),
            "{}",
            failed.command
        );
        assert!(
            failed.command.ends_with("--scope failed"),
            "{}",
            failed.command
        );
        assert!(all.command.ends_with("--scope all"), "{}", all.command);
    }
}
