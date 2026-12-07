//! §FS-001-forge-interface.2, out-of-process transport: a forge implemented as
//! an executable rather than as Rust.
//!
//! The executable is named for the forge — `ephor-forge-<name>`, resolved on
//! PATH, following the convention `git`, `gh`, and `kubectl` use — or named
//! outright with `"command"`. ephor runs it once per capability:
//!
//! ```text
//!     ephor-forge-<name> capabilities   <<< '{"config":…,"project":…}'
//!     ephor-forge-<name> pull-requests  <<< '{"config":…,"tickets":[…],…}'
//!     ephor-forge-<name> issues         <<< '{"config":…,"tickets":[…],…}'
//!     ephor-forge-<name> notices        <<< '{"config":…,"tickets":[…],…}'
//!     ephor-forge-<name> messages       <<< '{"config":…,"project":…,…}'
//!     ephor-forge-<name> branch-gates   <<< '{"config":…,"project":…,…}'
//!     ephor-forge-<name> failures       <<< '{"config":…,"repo":…,"number":…}'
//!     ephor-forge-<name> restart        <<< '{"config":…,"repo":…,"number":…,"scope":…}'
//!     ephor-forge-<name> react          <<< '{"config":…,"target":…,"emoji":…}'
//!     ephor-forge-<name> resolve-task   <<< '{"config":…,"target":…}'
//!     ephor-forge-<name> reply          <<< '{"config":…,"target":…,"text":…}'
//!     ephor-forge-<name> settle         <<< '{"config":…,"target":"<id>"}'
//! ```
//!
//! The [`Request`] goes in on stdin, the answer comes back as JSON on stdout,
//! and stderr is the implementation's own diagnostics. Calls are coarse on
//! purpose: `pull-requests` returns conversation and gate inline, so a refresh
//! costs two spawns rather than one per pull request. `failures` is the one
//! call a refresh never makes — it is asked when a reader opens a red gate, so
//! it may take as long as the forge needs. A watched branch's gate is asked
//! as `branch-gates`, of an implementation declaring `branch_gate`, and its
//! `failures` and `restart` carry `branch` and `runs` where a pull request's
//! carry `number` (§FS-001-forge-interface.2).

use std::process::Command;

use serde_json::{json, Value};

use super::{
    BranchGate, Capabilities, Conversation, Forge, GateSubject, Issue, Notice, PullRequest,
    Request, Restarted,
};
use crate::feed::gate::Failure;
use crate::feed::provider::{command_exists, run_json_reached, ProviderError, RunError};

/// Every subcommand the transport runs, as the protocol spells it
/// (§FS-001-forge-interface.2). One list, so the published schema can be held
/// to it: a subcommand added here and not described there is a move a gateway
/// author has no way to learn about.
pub const SUBCOMMANDS: [&str; 12] = [
    "capabilities",
    "pull-requests",
    "issues",
    "notices",
    "messages",
    "branch-gates",
    "failures",
    "restart",
    "react",
    "resolve-task",
    "reply",
    "settle",
];

/// One literal executable binding, with its provenance retained for diagnostics
/// (§FS-001-forge-interface.2).
pub struct ExternalForge {
    name: String,
    command: String,
    explicit_command: bool,
}

impl ExternalForge {
    /// `command` names one literal executable; only absence selects the
    /// `ephor-forge-<name>` PATH convention (§FS-001-forge-interface.2).
    pub fn new(name: impl Into<String>, command: Option<String>) -> Self {
        let name = name.into();
        let explicit_command = command.is_some();
        let command = command.unwrap_or_else(|| format!("ephor-forge-{name}"));
        ExternalForge {
            name,
            command,
            explicit_command,
        }
    }

    /// Append the protocol subcommand without splitting or evaluating the
    /// executable string, including paths containing spaces. Transport failures
    /// also identify an explicit binding for calls made without an availability
    /// check, with the remedy only when it never started (§FS-001-forge-interface.2).
    fn call(
        &self,
        subcommand: &str,
        request: &Request,
        extra: Value,
    ) -> Result<Value, ProviderError> {
        debug_assert!(
            SUBCOMMANDS.contains(&subcommand),
            "`{subcommand}` is run and not listed in SUBCOMMANDS"
        );
        let mut payload = serde_json::to_value(request).unwrap_or_else(|_| json!({}));
        if let (Some(target), Some(source)) = (payload.as_object_mut(), extra.as_object()) {
            for (key, value) in source {
                target.insert(key.clone(), value.clone());
            }
        }

        let mut command = Command::new(&self.command);
        command.arg(subcommand);
        // Unprefixed: every failure from the transport already opens with
        // `ephor-forge-<name> <subcommand>`, and naming it again here put the
        // command in the message three times before the reader reached the
        // error itself.
        run_json_reached(
            command,
            Some(serde_json::to_string(&payload).unwrap_or_default()),
            std::time::Duration::from_secs(request.timeout_seconds),
            false,
        )
        .map_err(|err| self.call_failure(err))
    }

    /// The remedy is for the `command` string alone: only an explicit binding
    /// that never started gets it, while one that was reached fails as itself
    /// under its source and field (§FS-001-forge-interface.2).
    fn call_failure(&self, err: RunError) -> ProviderError {
        match err {
            _ if !self.explicit_command => err.into(),
            RunError::NotStarted(err) => ProviderError(self.explicit_command_failure(&err.0)),
            RunError::Ran(err) => ProviderError(self.explicit_command_reached(&err.0)),
        }
    }

    /// A reached explicit command's own reason, under the source and field
    /// that bound it and without the remedy (§FS-001-forge-interface.2).
    fn explicit_command_reached(&self, reason: &str) -> String {
        format!("source '{}' field 'command': {reason}", self.name)
    }

    /// Keep the transport's reason beside the explicit source/field binding
    /// and the executable-string remedy (§FS-001-forge-interface.2).
    fn explicit_command_failure(&self, reason: &str) -> String {
        format!(
            "source '{}' field 'command': {reason}; 'command' names one literal executable, \
             inline arguments are unsupported; use a wrapper executable for fixed arguments",
            self.name
        )
    }

    fn decode<T: serde::de::DeserializeOwned>(
        &self,
        subcommand: &str,
        value: Value,
    ) -> Result<T, ProviderError> {
        serde_json::from_value(value).map_err(|err| {
            ProviderError(format!(
                "{} {subcommand}: output does not match the forge interface: {err}",
                self.command
            ))
        })
    }
}

impl Forge for ExternalForge {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn available(&self) -> bool {
        command_exists(&self.command)
    }

    /// An out-of-process forge is missing exactly one thing, and naming it is
    /// the difference between an install command and an afternoon: the
    /// configuration names a forge, so an omitted executable is inferred.
    /// An explicit binding instead names the source's `command` field and the
    /// wrapper remedy for fixed arguments (§FS-001-forge-interface.2).
    fn unavailable_reason(&self) -> Option<String> {
        Some(if self.explicit_command {
            self.explicit_command_failure(&format!(
                "executable `{}` could not be found",
                self.command
            ))
        } else {
            format!("`{}` is not on PATH", self.command)
        })
    }

    /// The probe is a real process launch, so it fails for every reason a
    /// fetch does — the executable crashed, the VPN is down, the host refused
    /// the connection. Each of those is reported as itself; answering
    /// "declared nothing" instead would describe a working extension behind an
    /// unreachable host as a broken one.
    fn capabilities(&self) -> Result<Capabilities, ProviderError> {
        // No source's block is in hand yet, and the probe never depends on
        // one; an empty object keeps `config` the object the schema says it
        // always is (§FS-001-forge-interface.2).
        let probe = Request {
            config: json!({}),
            project: String::new(),
            tickets: Vec::new(),
            user: None,
            timeout_seconds: 15,
            head: None,
        };
        let value = self.call("capabilities", &probe, json!({}))?;
        self.decode("capabilities", value)
    }

    fn pull_requests(&self, request: &Request) -> Result<Vec<PullRequest>, ProviderError> {
        let value = self.call("pull-requests", request, json!({}))?;
        self.decode("pull-requests", value)
    }

    fn issues(&self, request: &Request) -> Result<Vec<Issue>, ProviderError> {
        let value = self.call("issues", request, json!({}))?;
        self.decode("issues", value)
    }

    fn notices(&self, request: &Request) -> Result<Vec<Notice>, ProviderError> {
        let value = self.call("notices", request, json!({}))?;
        self.decode("notices", value)
    }

    fn messages(&self, request: &Request) -> Result<Vec<Conversation>, ProviderError> {
        let value = self.call("messages", request, json!({}))?;
        self.decode("messages", value)
    }

    fn branch_gates(&self, request: &Request) -> Result<Vec<BranchGate>, ProviderError> {
        let value = self.call("branch-gates", request, json!({}))?;
        self.decode("branch-gates", value)
    }

    fn failures(
        &self,
        request: &Request,
        repo: &str,
        subject: &GateSubject,
    ) -> Result<Vec<Failure>, ProviderError> {
        let mut extra = subject.to_wire();
        extra.insert("repo".to_string(), json!(repo));
        let value = self.call("failures", request, Value::Object(extra))?;
        self.decode("failures", value)
    }

    fn restart(
        &self,
        request: &Request,
        repo: &str,
        subject: &GateSubject,
        scope: crate::feed::gate::Scope,
    ) -> Result<Restarted, ProviderError> {
        let mut extra = subject.to_wire();
        extra.insert("repo".to_string(), json!(repo));
        extra.insert("scope".to_string(), json!(scope.name()));
        let value = self.call("restart", request, Value::Object(extra))?;
        // A struct deserializes from a sequence as readily as from a map, so
        // an implementation that answered `[]` — the shape every *listing*
        // subcommand returns — would decode into "asked nothing" and read as a
        // restart that found nothing to do. The one answer here that must not
        // be inventable is that one (§FS-001-forge-interface.1).
        if !value.is_object() {
            return Err(ProviderError(format!(
                "{} restart: expected an object saying what it asked for, got {value}",
                self.command
            )));
        }
        self.decode("restart", value)
    }

    fn react(&self, request: &Request, target: &Value, emoji: &str) -> Result<(), ProviderError> {
        self.call(
            "react",
            request,
            json!({ "target": target, "emoji": emoji }),
        )?;
        Ok(())
    }

    fn resolve_task(&self, request: &Request, target: &Value) -> Result<(), ProviderError> {
        self.call("resolve-task", request, json!({ "target": target }))?;
        Ok(())
    }

    // §FS-001-forge-interface.2: typed outcomes, unchanged target/text requests.
    fn reply(
        &self,
        request: &Request,
        target: &Value,
        text: &str,
    ) -> Result<super::ReplyOutcome, ProviderError> {
        super::ReplyOutcome::from_wire(self.call(
            "reply",
            request,
            json!({ "target": target, "text": text }),
        )?)
    }

    /// The conversation's own id goes out as `target`, a string where every
    /// other write hands back an object; the answer carries nothing ephor
    /// reads, and a refusal is the exit and stderr (§FS-001-forge-interface.2).
    fn settle(&self, request: &Request, id: &str) -> Result<(), ProviderError> {
        self.call("settle", request, json!({ "target": id }))?;
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    const REMEDY: &str = "inline arguments are unsupported";

    fn request() -> Request {
        Request {
            config: json!({}),
            project: "demo".into(),
            tickets: Vec::new(),
            user: None,
            timeout_seconds: 10,
            head: None,
        }
    }

    fn script(dir: &std::path::Path, body: &str, mode: u32) -> String {
        let path = dir.join("mail-me");
        std::fs::write(&path, body).expect("write the forge");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode))
            .expect("set the forge's mode");
        path.to_string_lossy().into_owned()
    }

    /// A file the availability check finds but the system refuses to start
    /// fails inside `call`, where the `command` string may still be at fault,
    /// so it keeps the remedy (§FS-001-forge-interface.2).
    #[test]
    fn an_explicit_command_that_cannot_be_started_keeps_the_remedy() {
        let dir = tempfile::tempdir().expect("a scratch directory");
        let command = script(dir.path(), "#!/bin/sh\necho '{}'\n", 0o644);
        let forge = ExternalForge::new("mail-me", Some(command));
        let err = forge
            .issues(&request())
            .expect_err("a file that is not executable");
        assert!(
            err.0.starts_with("source 'mail-me' field 'command': "),
            "{}",
            err.0
        );
        assert!(err.0.contains("failed to spawn"), "{}", err.0);
        assert!(err.0.contains(REMEDY), "{}", err.0);
    }

    /// One that started and failed is reported as itself, under its source and
    /// field, with nothing about how `command` is spelled
    /// (§FS-001-forge-interface.2).
    #[test]
    fn an_explicit_command_that_ran_and_failed_drops_the_remedy() {
        let dir = tempfile::tempdir().expect("a scratch directory");
        let command = script(
            dir.path(),
            "#!/bin/sh\ncat >/dev/null\necho 'mail-me: cannot vouch' >&2\nexit 1\n",
            0o755,
        );
        let forge = ExternalForge::new("mail-me", Some(command));
        let err = forge.issues(&request()).expect_err("the forge exits 1");
        assert!(
            err.0.starts_with("source 'mail-me' field 'command': "),
            "{}",
            err.0
        );
        assert!(err.0.ends_with("mail-me: cannot vouch"), "{}", err.0);
        assert!(!err.0.contains(REMEDY), "{}", err.0);
    }

    /// The conventional binding names no field, so neither case adds one.
    #[test]
    fn a_conventional_binding_reports_the_transport_reason_alone() {
        let forge = ExternalForge::new("no-such-forge-291", None);
        let err = forge.issues(&request()).expect_err("not on PATH");
        assert!(err.0.starts_with("failed to spawn"), "{}", err.0);
        assert!(!err.0.contains("field 'command'"), "{}", err.0);
    }
}
