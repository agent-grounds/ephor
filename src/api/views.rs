//! The view types: what a reading returns, and what a move reports
//! (§AR-009-surfaces.3).
//!
//! Plain data with no IO, so a surface renders a view rather than re-deriving
//! it, and `--json` prints the same answer a screen drew (§REQ-002-parity.3).
//! Each type here has a published schema (§AR-009-surfaces.3); a view added
//! without one fails the build.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;

/// One entry of a subject's menu (§FS-011-command-line.1). What the interface
/// draws as a row and `ephor actions` prints as a line — one shape, so the
/// two cannot disagree about whether something can run.
#[derive(Debug, Clone, Serialize)]
pub struct Offer {
    /// How a command names it: the configured id, or the description where
    /// the entry is anonymous.
    pub id: String,
    pub icon: String,
    pub description: String,
    /// `command`, `agent`, `workflow`, `checkout`, `freehand`, `workflows`.
    pub kind: &'static str,
    /// `ready`, `needs-checkout`, or `blocked`.
    pub gate: &'static str,
    /// Why it cannot run, where it cannot. The ladder's own sentence, never a
    /// second opinion (§FS-006-project-interface.10).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    /// Who the work would go to, on an entry that hands work over
    /// (§FS-005-dispatch.14).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hand: Option<String>,
    /// The authoritative picker choices at this agent entry's branch and
    /// selected root (§FS-005-dispatch.6.1, §FS-005-dispatch.25). Some(empty)
    /// means nobody can be picked; None means this is not an agent entry.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roster: Option<Vec<HandOffer>>,
    /// What it would run, where it runs a command. Printed because a person
    /// deciding whether to run an entry is deciding about this line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// What the ticket would ask for, on an entry that hands work over
    /// (§FS-005-dispatch.7) — the same words the work screen shows under the
    /// row. The `command` of an entry that asks somebody rather than running
    /// something: it is the thing a reader is deciding about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brief: Option<String>,
    /// The branch this entry's work would be made on, where its own `branch`
    /// template named one the matter has not got (§FS-005-dispatch.25).
    /// Absent on every entry that resolves through the matter's own branch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// The workspace that branch belongs in: already there where `gate` is
    /// `ready`, made by the dispatch where it is `needs-checkout`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<std::path::PathBuf>,
    /// The selected work root this entry would hand work into
    /// (§FS-005-dispatch.6.1, §FS-005-dispatch.25).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root: Option<std::path::PathBuf>,
    /// Where it runs — `workspace`, `root`, or `repo:<name>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// It runs beneath the screen as a job rather than taking the terminal
    /// (§FS-005-dispatch.17).
    pub background: bool,
    /// It runs in a window of the reader's own where one is bound, and takes
    /// the terminal where none is (§FS-005-dispatch.22).
    pub window: bool,
    /// It asks before running (§FS-006-project-interface.9), which on the
    /// command line is `--yes`.
    pub confirm: bool,
    /// The capability rungs it named (§FS-006-project-interface.10).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
    /// What is already going about this entry's subject, where anything is
    /// (§FS-005-dispatch.21). A program reading the menu learns it here, so it
    /// cannot start what a person reading it would have opened
    /// (§REQ-002-parity.2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub running: Option<Running>,
}

/// What is going about one entry's subject, and the way in
/// (§FS-005-dispatch.21, §FS-011-command-line.8).
///
/// The way in is printed because the way in is the ability, and spawning the
/// reader's own program on it is not (§REQ-002-parity.1).
#[derive(Debug, Clone, Serialize)]
pub struct Running {
    /// `job`, `run`, `waiting`, `queued`, or `window`.
    pub kind: &'static str,
    /// What it is at right now: the job's own last line, the ticket a run
    /// holds and the state it is in, `waiting on you` where the ticket it
    /// opened is parked, `queued` where the root's run will reach it.
    pub says: String,
    /// How long it has been going, in seconds, where that is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since_seconds: Option<i64>,
    /// The job it is, on a job or a window — what `ephor job log` takes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job: Option<String>,
    /// What the job wrote, followed as it writes. Absent on a window, whose
    /// program's output went to a screen the reader was looking at
    /// (§FS-005-dispatch.22).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log: Option<PathBuf>,
    /// The execution root the run holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root: Option<PathBuf>,
    /// What the run calls itself, where it named itself (§AR-007-runtime.3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// The runner's own attach command, in the runner's own words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attach: Option<String>,
    /// The address of the run's control, while it serves one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control_url: Option<String>,
    /// The window's handle, brought forward by the bound opener
    /// (§FS-005-dispatch.22).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<String>,
    /// The plan a parked question is in — where the answer belongs
    /// (§FS-005-dispatch.9). The way in on a *waiting* row that no run is
    /// still standing at.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<PathBuf>,
}

/// A hand the roster offers, and the efforts it declares (§FS-005-dispatch.14).
#[derive(Debug, Clone, Serialize)]
pub struct HandOffer {
    pub id: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub efforts: Vec<String>,
    /// Why it cannot be asked right now. Listed with its reason rather than
    /// hidden (§DA-004-roster-is-asked-not-configured).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<String>,
}

/// Everything `ephor actions` answers about one subject (§FS-011-command-line.1).
#[derive(Debug, Clone, Serialize)]
pub struct Actions {
    pub project: String,
    /// `item` or `branch`.
    pub subject: &'static str,
    /// The feed id, or the branch name.
    pub id: String,
    pub title: String,
    pub root: PathBuf,
    /// Where an entry runs: the branch workspace where there is one, the root
    /// otherwise (§AR-004-forest.3).
    pub workspace: PathBuf,
    /// `ready`, `missing`, or `unmatched`.
    pub workspace_state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    pub offers: Vec<Offer>,
    /// Legacy menu-wide roster, retained for compatibility. Each agent
    /// offer's roster answers for its own dispatch (§FS-005-dispatch.6.1).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub roster: Vec<HandOffer>,
}

/// A distance and how fresh the comparison behind it is (§FS-004-quick-actions.6).
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Distance {
    pub behind: u64,
    /// The day the local copy of what it was measured against last moved
    /// here. Nothing is invented to fill it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub as_of: Option<DateTime<Utc>>,
}

impl Distance {
    /// The sentence a reader is told a distance in: the count, what it trails,
    /// and the day the local copy of that last moved here
    /// (§FS-004-quick-actions.6).
    ///
    /// One renderer, because two surfaces state this about the same directory
    /// — the branch row, and the checkout that reused the workspace the row is
    /// about (§FS-004-quick-actions.7.1) — and two wordings of one fact
    /// eventually say different things about it. A distance with no day on it
    /// says the count alone: a day nothing recorded is not invented to fill
    /// the sentence out.
    pub fn says(&self, base: &str) -> String {
        match self.as_of {
            Some(seen) => format!(
                "{} behind {base} (as of {})",
                self.behind,
                seen.format("%b %-d")
            ),
            None => format!("{} behind {base}", self.behind),
        }
    }
}

impl From<crate::forest::Trail> for Distance {
    fn from(trail: crate::forest::Trail) -> Distance {
        Distance {
            behind: trail.behind,
            as_of: trail.seen,
        }
    }
}

/// One branch of a project, and where it stands (§FS-011-command-line.2).
#[derive(Debug, Clone, Serialize)]
pub struct Branch {
    pub project: String,
    pub branch: String,
    /// Whether the registry row names it, or ephor found it on disk
    /// (§FS-008-attribution.1).
    pub declared: bool,
    pub active: bool,
    pub is_release: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
    /// Where its workspace goes. None for a project that keeps one checkout
    /// at its root.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<PathBuf>,
    pub checked_out: bool,
    /// How far it trails the project's main branch, summed over the forest.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub behind: Option<Distance>,
    /// How far it trails its own published copy — a different fact, never
    /// summed with the one above (§DA-003-upstream-is-the-published-copy).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub behind_upstream: Option<Distance>,
    /// The ref every counted repository names, where they all name one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_branch: Option<String>,
    /// How many of the project's matters are on it.
    pub items: usize,
    /// The most urgent matching matter's link, which is what the row opens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// One row of the operations board (§FS-011-command-line.3): what the runtime
/// is at, and what ephor is running itself — one list, because "what is going
/// on" has one answer.
#[derive(Debug, Clone, Serialize)]
pub struct Operation {
    /// `job` for one of ephor's own (§FS-005-dispatch.17), `root` for an
    /// execution root the runtime holds (§FS-005-dispatch.15).
    pub kind: &'static str,
    pub id: String,
    pub project: String,
    pub says: String,
    /// Running, waiting, claimed, queued, over — what the row's state is
    /// called.
    pub state: String,
    pub live: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<PathBuf>,
    /// The log a job wrote, read with `ephor job log`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log: Option<PathBuf>,
    /// Published only while a live run serves one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dashboard: Option<String>,
    /// What the live run on this root calls itself, read from the descriptor it
    /// publishes beside its lock (§FS-005-dispatch.20). Absent where the runner
    /// left none: the row is live from the lock alone then
    /// (§AR-007-runtime.3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// The address of the run's control, while it serves one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control_url: Option<String>,
    /// The runner's own command for watching this run, in the runner's own
    /// words — the way in (§FS-011-command-line.8).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attach: Option<String>,
    /// The runner's own command for stopping this run, in the runner's own
    /// words. **Shown, never run** (§FS-005-dispatch.20): the board starts
    /// nothing and stops nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop: Option<String>,
    /// The tickets this root holds, in the order the board puts them: what
    /// asks something of the reader first (§FS-005-dispatch.15).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tickets: Vec<OperationTicket>,
    /// What a paused live run waits on, and when it next looks; absent on a
    /// run taking turns and on every row that is no live run
    /// (§FS-019-waiting.1.3.1). `state` is `paused` beside it, and `live`
    /// stays true.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paused: Option<Paused>,
}

/// One ticket under an execution root (§FS-005-dispatch.15).
#[derive(Debug, Clone, Serialize)]
pub struct OperationTicket {
    pub id: String,
    pub says: String,
    pub state: String,
    /// Running, queued, claimed, waiting on a person.
    pub doing: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
}

/// The whole board, with the reason there is nothing on it where a runtime
/// cannot run any (§FS-005-dispatch.15).
#[derive(Debug, Clone, Serialize)]
pub struct Operations {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    pub operations: Vec<Operation>,
}

/// One message of a matter's conversation (§FS-011-command-line.4).
#[derive(Debug, Clone, Serialize)]
pub struct Message {
    /// Which conversation of the matter it belongs to (§FS-007-matters.4).
    pub thread: usize,
    pub author: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<DateTime<Utc>>,
    pub text: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reactions: Vec<Reaction>,
    /// Whether a reaction can be posted on it — the source said how
    /// (§FS-004-quick-actions).
    pub can_react: bool,
    /// The task the source reported on it, where it reported one
    /// (§FS-004-quick-actions.5).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<MessageTask>,
    /// The files its source named on it (§FS-011-command-line.4). No key is a
    /// source that did not report files, `[]` one that reported none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<Attachment>>,
}

/// A file on a message as a reading carries it (§FS-011-command-line.4):
/// everything the source said about it but its id, which is the source's to
/// be handed back, just as a reading carries `can_react` rather than the
/// descriptor a reaction is posted with. The name is as the source wrote it;
/// [`Attachment::shown`] is the one line a person reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Attachment {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
}

impl Attachment {
    /// `IMG_2041.jpg (image/jpeg, 1.8 MB)`, on one line whatever the name
    /// holds (§FS-011-command-line.4).
    pub fn shown(&self) -> String {
        crate::matter::shown_file(
            &self.name,
            self.media_type.as_deref(),
            self.size,
            usize::MAX,
        )
    }
}

impl From<&crate::matter::Attachment> for Attachment {
    fn from(file: &crate::matter::Attachment) -> Self {
        Attachment {
            name: file.name.clone(),
            media_type: file.media_type.clone(),
            size: file.size,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Reaction {
    pub emoji: String,
    pub users: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MessageTask {
    pub text: String,
    pub resolved: bool,
    pub source: String,
}

/// The reply a run drafted, waiting under the conversation it answers
/// (§FS-005-dispatch.13). It is a file until a person sends it, which is why
/// the path is here wherever the channel cannot carry it.
#[derive(Debug, Clone, Serialize)]
pub struct Draft {
    pub text: String,
    pub path: PathBuf,
    pub thread: usize,
    /// Whether the channel declared that it can carry a reply
    /// (§FS-007-matters.4).
    pub sendable: bool,
    /// Bound target and refusal are additive machine facts (§FS-011-command-line.7).
    pub target: Option<Value>,
    pub stale_reason: Option<String>,
    /// What moved in the bound thread since hand-off, where its binding
    /// refuses the draft: the review, in the order of the conversation
    /// (§FS-005-dispatch.13.2, §FS-011-command-line.7).
    pub since: Vec<crate::replies::Since>,
    /// The new draft a stale one offers, where its recipe still applies
    /// (§FS-005-dispatch.13.2).
    pub redraft: Option<Redraft>,
    /// Why a stale draft offers no new draft, in so many words
    /// (§FS-005-dispatch.13.2, §REQ-001-boundary.1).
    pub redraft_refused: Option<String>,
}

/// §FS-005-dispatch.5's reopen under the recipe that laid a stale draft, as
/// the command that asks for it (§FS-005-dispatch.13.2). Offered, never taken.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Redraft {
    pub recipe: String,
    pub command: String,
}

/// The saved operation, separate from any edited or superseding proposal
/// (§FS-011-command-line.4, §FS-011-command-line.7).
#[derive(Debug, Clone, Serialize)]
pub struct PendingReply {
    pub thread: usize,
    pub target: Option<Value>,
    pub text: String,
    pub status: String,
    pub retry: bool,
    pub note: Option<String>,
    pub reason: Option<String>,
    pub resolutions: Vec<String>,
}

/// A matter's recorded conversation (§FS-011-command-line.4).
#[derive(Debug, Clone, Serialize)]
pub struct Thread {
    pub item: String,
    pub project: String,
    pub source: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub messages: Vec<Message>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft: Option<Draft>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pending_reply: Option<PendingReply>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_error: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reply_diagnostics: Vec<String>,
}

/// A recipe considered for this matter whose selector or branch template
/// refused it, and which field refused (§FS-005-dispatch.27). Additive beside
/// `offers`: naming a refused recipe is a different fact from offering
/// nothing, and a reader — or a program — told only the second cannot tell
/// "nothing is configured for this" from "something is, and this matter did
/// not fit it".
#[derive(Debug, Clone, Serialize)]
pub struct Exclusion {
    /// The recipe's own id, the same one an offer for it would carry.
    pub recipe: String,
    /// Which selector field refused, and what it found instead of what it
    /// asked for — the role-less case worded plainly: the matter carries no
    /// role, the selector asks for one.
    pub reason: String,
}

/// What is being done about one matter, and what could be
/// (§FS-011-command-line.5).
#[derive(Debug, Clone, Serialize)]
pub struct Work {
    pub item: String,
    pub project: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Why nothing here can be run, where a runtime cannot run it. Everything
    /// else on this reading goes on working with nothing bound — the plan is
    /// written, read and reopened either way (§FS-005-dispatch).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    /// Why there is nothing to offer *at all* — the menu the offers come from
    /// could not be assembled, because the project is not placed
    /// (§AR-004-forest.3). A different fact from `refusal`, which is about
    /// running a plan: a matter can have offers nothing can run, and a matter
    /// nothing can even be asked about. Stated rather than left as an empty
    /// list, which reads exactly like an oversight (§REQ-001-boundary.1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<String>,
    /// What could be handed over about it: the recipes that match and the
    /// workflows that could be laid beside it.
    pub offers: Vec<Offer>,
    /// Recipes considered for this matter and refused, and why
    /// (§FS-005-dispatch.27). Empty means nothing was refused, not that
    /// nothing was considered — `offers` being empty too is what says that.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub excluded: Vec<Exclusion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<WorkStatus>,
    /// What ephor has run about it itself (§FS-005-dispatch.17).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub jobs: Vec<Operation>,
}

/// The tickets that exist about a matter, and where its plan is
/// (§FS-005-dispatch.4).
#[derive(Debug, Clone, Serialize)]
pub struct WorkStatus {
    pub plan: PathBuf,
    pub plan_id: String,
    pub root: PathBuf,
    pub checkout: PathBuf,
    /// Every committed placement of this matter's recipe plan. The singular
    /// fields above remain the latest placement for compatible readers
    /// (§FS-005-dispatch.4, §FS-005-dispatch.15.1).
    pub plans: Vec<WorkPlan>,
    /// The item moved since the work was asked for (§FS-005-dispatch.5).
    pub stale: bool,
    /// A plan the record names could not be read: one it placed that is gone
    /// or will not read, or a laid plan it could not place at all
    /// (§FS-005-dispatch.35).
    pub missing: bool,
    /// How many laid plans the record names that nobody could read — the one
    /// fact `plans` and `missing` cannot say between them, since such a plan
    /// is placed nowhere (§FS-005-dispatch.35.1, §REQ-002-parity.3).
    pub unread: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<String>,
    /// Minutes of silence on the live run holding this work, where that is
    /// long enough to note (§FS-005-dispatch.23). A badge, never a verdict.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quiet: Option<u64>,
    /// The placements a retirement took, said where they went
    /// (§FS-005-dispatch.4). Absent where nothing was retired.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub retired: Vec<RetiredPlan>,
    pub tickets: Vec<Ticket>,
}

/// One committed recipe-plan placement in a work reading
/// (§FS-005-dispatch.4).
/// One retired placement (§FS-005-dispatch.4): where the plan was, where it
/// went, the retirement's archive and record, and whether the archive is gone.
#[derive(Debug, Clone, Serialize)]
pub struct RetiredPlan {
    pub plan: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<PathBuf>,
    pub archive: PathBuf,
    pub record: PathBuf,
    pub archive_missing: bool,
    pub said: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorkPlan {
    pub plan: PathBuf,
    pub plan_id: String,
    pub root: PathBuf,
    pub checkout: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Ticket {
    pub id: String,
    pub recipe: String,
    /// The state the plan says it is in. None where the plan does not say,
    /// which is not the same fact as a state called "unknown".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    pub finished: bool,
    pub cancelled: bool,
    /// A live run has this ticket in hand right now, read from the run's own
    /// record of itself (§FS-005-dispatch.15.2). Open and being worked on are
    /// different facts and a reading says which, exactly as a row does
    /// (§FS-005-dispatch.23).
    pub running: bool,
    /// A run is live on this ticket's root and has not reached it yet: it
    /// gets its turn without anyone doing anything (§FS-005-dispatch.15).
    pub queued: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verdict: Option<String>,
    /// The files a finished blocked outcome left, its verdict then its result;
    /// absent for every other ticket (§FS-005-dispatch.23).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outcome_files: Vec<crate::work::runtime::human_gate::Artifact>,
}

/// What one move changed (§REQ-002-parity.3): the same outcome the prose
/// describes, in the shape a program can act on.
#[derive(Debug, Clone, Serialize)]
pub struct Outcome {
    pub ok: bool,
    /// One line saying what happened — the same sentence the interface puts
    /// in its status line.
    pub says: String,
    /// What ran, in order, where the move ran steps.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Step>,
    /// The job it was started as, where it went beneath the screen
    /// (§FS-005-dispatch.17).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job: Option<String>,
    /// What it wrote, where it wrote a plan.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<PathBuf>,
    /// The tickets it opened, where it opened any.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tickets: Vec<String>,
    /// What moved under the draft it refused as stale: the draft's own review
    /// (§FS-005-dispatch.13.2, §FS-011-command-line.7).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub since: Vec<crate::replies::Since>,
}

impl Outcome {
    pub fn ok(says: impl Into<String>) -> Outcome {
        Outcome {
            ok: true,
            says: says.into(),
            steps: Vec::new(),
            job: None,
            plan: None,
            tickets: Vec::new(),
            since: Vec::new(),
        }
    }

    pub fn refused(says: impl Into<String>) -> Outcome {
        Outcome {
            ok: false,
            ..Outcome::ok(says)
        }
    }
}

/// One step of a move that ran several (§AR-002-summons.1).
#[derive(Debug, Clone, Serialize)]
pub struct Step {
    pub icon: String,
    pub description: String,
    pub command: String,
    pub cwd: PathBuf,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
}

/// `ephor burn --json` (§FS-013-burn.8): what this machine spent, over one
/// window, grouped one way.
///
/// `groups` and `totals` belong to one lens and one lens only — the two are
/// never added together (§FS-013-burn.1) — while `now` is always the machine
/// lens, because "what is going on right now" has one answer.
#[derive(Debug, Clone, Serialize)]
pub struct Burn {
    /// `1h`, `6h`, `24h`, `7d`.
    pub window: String,
    /// `project`, `model`, `session`, `plan`, `matter`.
    pub by: String,
    /// Which record the groups were built from: `machine` or `work`.
    pub lens: String,
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub totals: Spend,
    pub groups: Vec<BurnGroup>,
    /// What is going on right now, whichever lens the groups are
    /// (§FS-013-burn.6).
    pub now: BurnNow,
    /// What this lens could not measure, where it could not
    /// (§FS-013-burn.2) — and what is not there at all, where the store has
    /// nothing yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub says: Option<String>,
}

/// Four counters, their sum, and dollars where anything knew them.
///
/// `cost_usd` is null where nothing priced it, and `priced` says which of the
/// two a zero is: unknown and nothing are different facts and stay different
/// (§FS-013-burn.7).
#[derive(Debug, Clone, Serialize)]
pub struct Spend {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub tokens: u64,
    pub cost_usd: Option<f64>,
    pub priced: bool,
}

/// One row of a grouped reading (§FS-013-burn.6).
#[derive(Debug, Clone, Serialize)]
pub struct BurnGroup {
    /// A project id, a model, a session id, a plan, or a matter.
    pub key: String,
    /// The second thing worth knowing about it, where there is one: a
    /// model's provider, a session's project, a matter's title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(flatten)]
    pub spend: Spend,
}

/// The machine's own now: the current rate, what is still going, and the
/// window drawn as its five-minute spans (§FS-013-burn.6).
#[derive(Debug, Clone, Serialize)]
pub struct BurnNow {
    /// Tokens a minute.
    pub rate: u64,
    pub live: Vec<BurnLive>,
    pub spans: Vec<BurnSpan>,
}

/// One session that is still going.
#[derive(Debug, Clone, Serialize)]
pub struct BurnLive {
    pub session: String,
    pub project: String,
    pub model: String,
    /// Which agent tool is writing it.
    pub source: String,
    /// It is a sub-agent's rather than a session's own (§FS-013-burn.3).
    pub subagent: bool,
    pub tokens: u64,
    /// Tokens a minute over the spans it has been seen in.
    pub rate: u64,
}

/// One five-minute span of the window. Empty spans are present: a gap is a
/// fact about the window (§FS-013-burn.5).
#[derive(Debug, Clone, Serialize)]
pub struct BurnSpan {
    pub at: DateTime<Utc>,
    pub tokens: u64,
}

/// What `ephor work retire` did, or would do, about one matter
/// (§FS-005-dispatch.36.6): the `work-retire` shape. A refusal is an answer in
/// the same shape, with the guard that refused.
#[derive(Debug, Clone, Default, Serialize)]
pub struct WorkRetire {
    pub item: String,
    pub project: String,
    pub dry_run: bool,
    /// Whether anything was retired: false on a dry run and on a refusal.
    pub retired: bool,
    /// One sentence saying what happened.
    pub says: String,
    /// The guard that refused, or null.
    pub refused: Option<RetireRefusal>,
    pub eligibility: RetireEligibility,
    pub plans: Vec<RetirePlan>,
    /// Every artifact of a moved plan that stays where the runtime put it
    /// (§FS-005-dispatch.36.5).
    pub left: Vec<PathBuf>,
    /// The retirement's directory: where it went, or would go.
    pub archive: Option<PathBuf>,
    /// The record written beside it; null where none was written.
    pub record: Option<PathBuf>,
    /// What a half-done earlier retirement of this matter came to before this
    /// one read anything (§FS-005-dispatch.36.5).
    pub recovered: Vec<String>,
}

/// Why nothing moved: the guard, from a closed vocabulary, its sentence, and
/// the paths it names (§FS-005-dispatch.36.6).
#[derive(Debug, Clone, Serialize)]
pub struct RetireRefusal {
    pub guard: &'static str,
    pub says: String,
    pub paths: Vec<PathBuf>,
}

/// The forge's word as it was read, and the branches it was asked about
/// (§FS-005-dispatch.36.1).
#[derive(Debug, Clone, Default, Serialize)]
pub struct RetireEligibility {
    /// The issue's state and when it closed — or the pull request's, for a
    /// pull-request matter. Null where the forge was not read.
    pub issue: Option<RetireState>,
    pub merged: Vec<RetireMerged>,
    pub branches: Vec<RetireBranch>,
    pub discarded: Vec<RetireDiscarded>,
    pub open: Vec<RetireOpen>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RetireState {
    pub state: &'static str,
    pub closed_at: Option<String>,
}

/// A merged pull request, its head branch, and how it is tied to the matter.
#[derive(Debug, Clone, Serialize)]
pub struct RetireMerged {
    pub pr: u64,
    pub head: String,
    pub merged_at: Option<String>,
    pub via: &'static str,
}

/// One candidate branch and where it came from: `worktree`, `ledger`,
/// `plan`, `lay record`, `closing pr`, `caller`.
#[derive(Debug, Clone, Serialize)]
pub struct RetireBranch {
    pub name: String,
    pub from: Vec<&'static str>,
}

/// A recorded branch that is not one: a placeholder, and why.
#[derive(Debug, Clone, Serialize)]
pub struct RetireDiscarded {
    pub name: String,
    pub why: String,
}

/// A pull request still open from a candidate, or linked to the issue.
#[derive(Debug, Clone, Serialize)]
pub struct RetireOpen {
    pub pr: u64,
    pub owner: Option<String>,
    pub branch: String,
}

/// One plan: where it is, what became of it — `moved`, `would-move`,
/// `left-final` or `absent` — where it went, the tasks still open in it, and
/// whether the caller admitted it (§FS-005-dispatch.36.2).
#[derive(Debug, Clone, Serialize)]
pub struct RetirePlan {
    pub plan: PathBuf,
    pub outcome: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<PathBuf>,
    pub open: Vec<RetireTask>,
    pub admitted_by_caller: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RetireTask {
    pub task: String,
    pub state: String,
}

/// What waits on the reader, what nothing has been done about, and what is
/// running: the first screen, and `ephor waiting` (§FS-019-waiting.6). A field
/// the runtime does not report is absent rather than guessed
/// (§FS-019-waiting.1.1).
#[derive(Debug, Clone, Serialize)]
pub struct Waiting {
    /// The workable rung's sentence, where the runtime cannot run anything
    /// (§FS-019-waiting.2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    pub on_you: Vec<OnYou>,
    pub new: Vec<NewMatter>,
    pub held: Vec<HeldMatter>,
    pub running: Vec<RunningRoot>,
    /// The work processing laid and asked to start that has not started
    /// (§FS-019-waiting.7.6).
    pub queued: Vec<QueuedMatter>,
    /// The sentence naming the setting a repeated confirmation would make
    /// automatic, where there is one (§FS-019-waiting.7.7).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adopt: Option<String>,
    /// What the reader decided today (§FS-019-waiting.2).
    pub decided: Decided,
    pub overview: Overview,
}

/// A gate, or a poll that names the reader (§FS-019-waiting.1.1).
#[derive(Debug, Clone, Serialize)]
pub struct OnYou {
    /// `gate` or `poll`.
    pub kind: &'static str,
    /// `<plan>.<ticket>`.
    pub ticket: String,
    /// The ticket's own heading, and the plan's title only where the ticket
    /// has none; on a gate the runtime lists, the title its brief gives
    /// (§FS-019-waiting.1.1.1).
    pub title: String,
    pub state: String,
    pub project: String,
    pub root: PathBuf,
    pub plan: PathBuf,
    /// The matter the plan is about, where the ledger names one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    /// That matter's title, where the feed still carries it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matter: Option<String>,
    /// On a poll: the person it declares it awaits, in the machine's words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waiting_on: Option<String>,
    /// Whether the reader moves it here: a gate is, a poll moves itself.
    pub movable: bool,
    /// On a gate: the feed id `ephor work review --item` reviews it by,
    /// where the feed carries one (§FS-019-waiting.4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review: Option<String>,
    /// On a gate the runtime lists: when the ticket began waiting, and `null`
    /// where the runtime listed it and does not know. Absent where the
    /// runtime listed nothing about it (§FS-019-waiting.1.1.1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<Option<DateTime<Utc>>>,
    /// On a gate the runtime lists: how many unfinished tasks cannot move
    /// until it does (§FS-019-waiting.1.1.1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holds: Option<u64>,
}

/// A matter nothing has been done about yet (§FS-019-waiting.1.2).
#[derive(Debug, Clone, Serialize)]
pub struct NewMatter {
    pub id: String,
    pub project: String,
    pub kind: crate::feed::model::ItemKind,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The matter's state, where its source reports one (§FS-019-waiting.1.2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// Whether the matter needs a response; on every row, `false` where none
    /// is needed (§FS-019-waiting.1.2, §FS-019-waiting.6).
    pub needs_response: bool,
    pub updated_at: DateTime<Utc>,
    pub unread: bool,
    /// The rhei ephor would assign it (§FS-019-waiting.7.1).
    pub proposal: Proposal,
}

/// The rhei a new matter would be assigned: the first entry `ephor actions`
/// offers that hands work over, or the runtime's `triage` workflow where none
/// does (§FS-019-waiting.7.1). Every field is the menu's.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Proposal {
    /// The entry, by the name `ephor actions` prints — or the workflow's own
    /// id, where the proposal is the runtime's `triage`.
    pub entry: String,
    /// `agent` or `workflow`.
    pub kind: &'static str,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    pub description: String,
    /// `ready`, or `needs-checkout` where the dispatch makes the workspace
    /// first.
    pub gate: &'static str,
    /// Who the work would go to: the menu's hand on a recipe, and on a
    /// workflow the hand its laying would resolve (§FS-019-waiting.7.1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hand: Option<String>,
    /// The branch the entry's own template would mint (§FS-005-dispatch.25).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// The workspace that branch belongs in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<PathBuf>,
    /// The work root it would hand the work into (§FS-005-dispatch.6.1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root: Option<PathBuf>,
    /// How many other entries would also hand the matter over: what `a`
    /// chooses among.
    pub others: usize,
    /// No entry hands the matter over, so the runtime's `triage` workflow is
    /// proposed in their place.
    pub fallback: bool,
    /// Available and ready to hand work over: what `A` processes.
    pub unambiguous: bool,
    /// Why it cannot be processed as it stands, where it cannot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
}

/// Work processing laid and asked to start that has not started
/// (§FS-019-waiting.7.6).
#[derive(Debug, Clone, Serialize)]
pub struct QueuedMatter {
    pub id: String,
    pub project: String,
    pub title: String,
    /// When it was processed.
    pub at: DateTime<Utc>,
    /// Why it was not started then, in the admission's own words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub says: Option<String>,
}

/// What processing one matter, or every unambiguous one, came to
/// (§FS-019-waiting.7.2, §FS-019-waiting.7.5): `ephor work process`.
#[derive(Debug, Clone, Serialize)]
pub struct Processing {
    pub dry_run: bool,
    /// One row per matter processed, or that would be.
    pub processed: Vec<ProcessRow>,
    /// The new matters `--all` left for the reader, and why.
    pub left: Vec<LeftMatter>,
    /// A sweep above one project reported rather than wrote
    /// (§FS-011-command-line.10).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub gated: bool,
    /// Why, naming `--act`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub says: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProcessRow {
    pub item: String,
    pub title: String,
    /// The entry it was processed with; empty where none could be chosen.
    pub entry: String,
    /// `agent` or `workflow`; empty where none could be chosen.
    pub kind: &'static str,
    pub ok: bool,
    /// The move's own sentence, and what the start came to.
    pub says: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<PathBuf>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tickets: Vec<String>,
    /// `started` or `queued`, where it was laid. Absent on a dry run and on
    /// a refusal.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<&'static str>,
    /// Who holds the matter on the forge, as the feed reports it: empty where
    /// nobody does, absent where the source does not say
    /// (§FS-019-waiting.7.2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assignees: Option<Vec<String>>,
    /// The matter's labels, as the feed reports them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
    /// What the inputs were answered with, on a workflow
    /// (§FS-005-dispatch.19).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<Answered>,
}

/// One input of a workflow and what answered it.
#[derive(Debug, Clone, Serialize)]
pub struct Answered {
    pub input: String,
    pub shown: String,
    pub from: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LeftMatter {
    pub item: String,
    pub title: String,
    pub says: String,
}

/// A matter a site selector excludes by one of its labels, listed apart and
/// offered nothing (§FS-019-waiting.1.2).
#[derive(Debug, Clone, Serialize)]
pub struct HeldMatter {
    pub id: String,
    pub project: String,
    pub kind: crate::feed::model::ItemKind,
    pub title: String,
    /// The label that holds it.
    pub label: String,
}

/// One live run (§FS-019-waiting.1.3).
#[derive(Debug, Clone, Serialize)]
pub struct RunningRoot {
    pub root: PathBuf,
    pub project: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<PathBuf>,
    /// The entry the ledger says the work was handed over with, where it
    /// records one (§FS-019-waiting.1.3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<String>,
    /// The branch the ledger says the work is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// The tickets the run holds right now, each in its state. Empty between
    /// two turns, which the row says (§FS-019-waiting.1.3).
    pub tickets: Vec<RunningTicket>,
    /// What the run calls itself (§FS-005-dispatch.20).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// When the run began, as the run published it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<DateTime<Utc>>,
    /// The runner's own command for watching it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attach: Option<String>,
    /// What the run waits on and when it next looks, where it is paused; absent
    /// on a run taking turns (§FS-019-waiting.1.3.1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paused: Option<Paused>,
}

/// A live run with nothing it can do until a person or the world answers
/// (§FS-019-waiting.1.3.1): the one reading the Waiting row, the board's row
/// and both commands say it from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Paused {
    /// The row's sentence as it read when the view was taken:
    /// `paused · waiting on a release tag (ship) · next look 23:13`.
    pub says: String,
    /// Each waiting ticket, the gates first.
    pub waits: Vec<PausedWait>,
    /// The earliest next attempt among the polls; absent where the run waits
    /// on gates alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_look_at: Option<DateTime<Utc>>,
}

/// One ticket a paused run waits on (§FS-019-waiting.1.3.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PausedWait {
    /// `<plan>.<ticket>`.
    pub ticket: String,
    /// The ticket's own name, the last part of its id.
    pub task: String,
    pub state: String,
    /// `gate` or `poll`.
    pub kind: &'static str,
    /// On a poll: whose answer it declares it awaits, in the machine's own
    /// words. Absent on a gate, and on a poll that declares nobody.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waiting_on: Option<String>,
    /// On a poll: when the runtime will try it again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_attempt_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunningTicket {
    /// `<plan>.<ticket>`.
    pub ticket: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

/// How much the overview holds, and how old the feed under it is
/// (§FS-019-waiting.3).
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Overview {
    pub matters: usize,
    /// How many of them changed since the reader last looked.
    pub unread: usize,
    /// The newest fetch the feed's cache records; absent where it was never
    /// fetched.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refreshed_at: Option<DateTime<Utc>>,
    /// The watched projects' statuses, where any has one
    /// (§FS-021-monitors.20.1, §FS-019-waiting.6).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monitors: Option<crate::monitors::counts::Counts>,
}

/// What the reader decided today, from ephor's own records of processing
/// (§FS-019-waiting.2).
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Decided {
    /// Matters processed since local midnight.
    pub laid: usize,
    /// Matters recorded as needing no rhei since local midnight.
    pub dismissed: usize,
}

/// `ephor guide` (§FS-020-guide.4): the topics, and for a named topic its
/// text. For `gate`, the runtime's own request and answer schemas, or the
/// sentence saying why there are none.
#[derive(Debug, Clone, Serialize)]
pub struct Guide {
    /// The topic asked for; absent where none was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
    pub topics: Vec<GuideTopic>,
    /// What the text form prints: the list of topics, or the topic's text.
    pub text: String,
    /// On `gate`: the schemas the bound runtime printed, carried unchanged.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schemas: Option<GuideSchemas>,
    /// On `gate`: why there are no schemas, where there are none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schemas_unavailable: Option<String>,
}

/// One topic `ephor guide` explains (§FS-020-guide.1).
#[derive(Debug, Clone, Serialize)]
pub struct GuideTopic {
    pub name: String,
    /// The one line that says what it explains.
    pub summary: String,
}

/// The bound runtime's own schemas for a gate's request and its answer; ephor
/// keeps no copy of either (§FS-020-guide.4).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GuideSchemas {
    pub request: Value,
    pub answer: Value,
}
