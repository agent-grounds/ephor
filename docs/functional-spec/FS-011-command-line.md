# FS-011-command-line: every ability is a command, and every answer has a JSON form

The interface is one way to reach the watch; the command line is the other,
and neither is a subset of the other ([§REQ-002-parity](../requirements/REQ-002-parity.md#req-002-parity-every-ability-is-reachable-without-the-screen-and-every-answer-has-a-machine-form)). What follows is the
command-line half of abilities that were reachable only by keystroke, and
the rule that governs the machine form of every answer.

## 1. What may be done here, listed and run

`ephor actions` prints the menu a matter carries: the source's own offers,
ephor's, the project's, the person's, the work that can be handed over, and
the workflows laid down beside it — one list, in provenance order, exactly
the list the interface shows ([§FS-006-project-interface.9](FS-006-project-interface.md#9-offers-the-projects-actions),
[§FS-005-dispatch.1](FS-005-dispatch.md#1-a-recipe-decides-which-items-deserve-work-and-what-to-ask-for)). Each row says its id, what it is, whether it can run,
and where it cannot, the sentence that says why — the ladder's own, never a
second opinion ([§FS-006-project-interface.10](FS-006-project-interface.md#10-capability-rung-by-rung)). A
branch is asked the same question and answers with ephor's own offers about
it ([§FS-004-quick-actions.6](FS-004-quick-actions.md#6-a-branch-that-trails-its-main-branch-is-offered-the-rebase)).

`ephor actions run <id>` runs one. It resolves the same working directory,
exports the same context as `EPHOR_*` ([§FS-004-quick-actions.1](FS-004-quick-actions.md#1-a-quick-action-belongs-to-the-source-that-found-the-problem)), honours the
same `confirm` ([§FS-006-project-interface.9](FS-006-project-interface.md#9-offers-the-projects-actions)) —
which on the command line is `--yes`, since a second keystroke has no meaning
where there is no first one — and checks out the branch workspace first where
the entry needs one and it is not there ([§FS-004-quick-actions.7](FS-004-quick-actions.md#7-a-workspace-that-is-not-there-is-offered-the-checkout)). An entry
that hands work over dispatches it, with `--hand` picking who for this
dispatch alone ([§FS-005-dispatch.14](FS-005-dispatch.md#14-who-does-the-work-is-chosen-and-defaulted-per-project)); one that lays a workflow down lays it,
with `--set` answering its inputs ([§FS-005-dispatch.19](FS-005-dispatch.md#19-a-workflow-the-runtime-offers-is-an-action-and-its-inputs-are-answered-here)). `--command` is the
freehand row: whatever the reader wants to run once, in the resolved place,
with the dossier already exported ([§FS-005-dispatch.10](FS-005-dispatch.md#10-what-ephor-offers-is-not-a-limit-on-what-can-be-asked)).

Repeating a workflow entry for the same unchanged matter refuses when that
entry's newest recorded plan is still laid ([§FS-005-dispatch.19](FS-005-dispatch.md#19-a-workflow-the-runtime-offers-is-an-action-and-its-inputs-are-answered-here)). The prose
answer is written to standard error and the command exits `1`:
`<entry> already laid <plan> for <id>; start that work with
\`ephor work run --item <id>\` (use
\`ephor work lay <entry> --item <id>\` to lay another plan)`.
In machine form standard output is the existing refusal outcome
`{"ok":false,"says":"<the same sentence>"}`; the screen receives that same
outcome from the shared move. No plan path is returned as a newly written
plan, because nothing was written.

## 2. Branches, and where each one stands

`ephor branches` prints what the registry knows about a project's branches
and what the disk says about them: whether the workspace is there, how far
each trails its main branch and how far it stands from its own published
copy ([§DA-003-upstream-is-the-published-copy](../decisions/architectural/DA-003-upstream-is-the-published-copy.md#da-003-upstream-is-the-published-copy-a-branchs-upstream-is-its-published-copy-not-its-tracking-config)), how fresh that comparison is,
and how many of the project's matters are on it. This is the reading behind
every branch row, and it is what makes `rebase` and `checkout` usable without
first opening a screen to learn which branch to name.

The first screen and the command's branch table carry complete measured
readings over their selected scope. A branch's distance from main and from its
own published copy describe the same local comparison, against the refs last
fetched; opening either surface does not fetch to make that comparison newer.
Completing a screen refresh updates its branch readings as well as the view of
newly cached matters. Unknown, unpublished and missing checkouts keep their distinct
meanings, and measurement completion order does not reorder the branch table.

## 3. The board is answerable without the screen

`ephor operations` prints the operations board ([§FS-005-dispatch.15](FS-005-dispatch.md#15-every-operation-is-visible-in-one-place)): every
execution root found by looking, each live run, each claim, each queued
ticket, each parked question, and the jobs ephor is running itself
([§FS-005-dispatch.17](FS-005-dispatch.md#17-a-move-that-needs-nobody-runs-beneath-the-screen)). `ephor job list` remains the jobs alone; this is both
halves in the order the board puts them, because "what is going on" has one
answer and a reader should not have to know which half of the machine is
doing it.

## 4. A conversation, and the moves inside it

`ephor thread <item>` prints a matter's recorded conversation — every
message, its author, when it arrived, what is on it, and the reply a run
drafted where one is waiting ([§FS-005-dispatch.13](FS-005-dispatch.md#13-a-communication-is-work-too-and-its-answer-comes-back-as-a-proposal)).

What is on a message includes the files its source named on it
([§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)), every one of them, each on a line of its own
under the message's words: `attached: IMG_2041.jpg (image/jpeg, 1.8 MB)`.
Whatever the source did not report is left out, so the line may read
`attached: scan.pdf (application/pdf)` or just `attached: Photo`. A size is
written in decimal units, with one decimal place below ten: `512 B`, `15 kB`,
`1.8 MB`. A name is the source's and is not trusted. It is shown on one line,
with every run of whitespace, newlines included, collapsed to one space and
control characters dropped, and an empty name reads `unnamed file`. A message
whose source reported no files, or reported `[]`, shows no such line, and a
message that is a file with no words shows its `attached:` line alone. The
thread screen shows the same lines on each card
([§REQ-002-parity.2](../requirements/REQ-002-parity.md#2-parity-runs-both-ways)).

`--json` carries each message's `attachments` as its source reported them:
`name` as the source wrote it, and `media_type` and `size` where the source gave
them. It never carries the source's `id`, just as it carries `can_react` rather
than the descriptor a reaction is posted with. The id is the source's to be
handed back, and it rides only in what the source reported, which is the matter
`ephor feed --json` prints. A message whose source reported no list carries no
`attachments` key, and one whose source reported none carries `[]`.

The moves inside a conversation are commands as well as keys: `ephor react`
posts a reaction, `ephor tick` resolves a task the source reported
([§FS-004-quick-actions.5](FS-004-quick-actions.md#5-a-task-is-ticked-where-it-is-read)), `ephor reply` sends the drafted reply, or a
reply given in words, where the channel declares that it can carry one
([§FS-007-matters.4](FS-007-matters.md#4-a-channel-says-what-it-can-do)), and `ephor settle` puts the conversation away at its
source where the source declares that it can
([§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)). Each refuses by name where the source cannot carry the
move, which is the same sentence the key answers with.

The thread reading shows a proposal at its bound message and target, together
with a stale or unbound refusal reason where it cannot post. An uncertain send
shows its saved prepared words and target independently of edited draft words:
the offered move is either “retry saved send” or “check channel and resolve”,
under [§FS-005-dispatch.13](FS-005-dispatch.md#13-a-communication-is-work-too-and-its-answer-comes-back-as-a-proposal). `p` and the shared reply API perform that same
move. `ephor reply ID --resolve sent|not-sent` and matching menu choices record
a checked held outcome, accept no words and do not send. They can address a
saved row absent from the feed. Dry-run rehearses sending, replay and resolution
with the same refusals, displays the actual opaque target and prepared words,
and creates neither state nor lock files and posts nothing.

A stale draft is shown against what moved since it was drafted
([§FS-005-dispatch.13.2](FS-005-dispatch.md#132-a-stale-draft-is-shown-against-what-moved-since-it-was-drafted)). Under `Since the draft:` the reading prints one line per change,
in order. An edit reads `<author> edited [<n>]`, with its words before and after
on the two lines beneath it, marked `-` and `+`. An arrival is named by its
author and position, and the person's own as theirs. A message no longer shown
is called no longer shown, never edited or deleted. Beneath the review stand
both ways on: the command that drafts it again, or why no new draft is offered,
and `ephor reply <id> '<words>'`, with the path where the old words stay. The
`ephor reply` refusal prints the same lines under its stale reason. On the
thread screen the draft card carries them: `n` drafts it again where that is
offered, `r` starts a typed reply from nothing, `e` on a stale draft starts one
from the draft's words, and `p` still refuses.

`ephor settle <item>` takes `--dry-run` and `--json`, and the key `s` carries
the same move on a conversation row and in its thread, offered only where it
would work ([§FS-004-quick-actions.2](FS-004-quick-actions.md#2-offered-only-where-it-would-work)). It acts on a conversation its source
reported under Messages by reason, and sends that source the conversation's
own `id`. Where the source did not declare the
capability — every built-in source among them, and whatever else it declared
instead — it refuses with `<source> cannot settle a conversation at its
source`, whatever the row is, and sends nothing; a row of a declaring source
that is not such a conversation is refused by name as well. A dry run refuses
wherever the move would ([§FS-001-forge-interface.9](FS-001-forge-interface.md#9-a-source-is-bound-to-one-project-or-to-the-site-and-every-move-goes-back-to-the-source)) and otherwise says
which source it would ask to settle which conversation. Once the source
accepts, the row is marked done ([§FS-003-feed-categories.4](FS-003-feed-categories.md#4-a-conversation-is-answered-in-whatever-form-the-forge-recorded-it)); a refusal
or a dry run changes nothing. Nothing else settles: not reading, marking done
or `mark-read`, not `reply`, and not dispatch, sync or autorun. A runtime may
run `ephor settle` deliberately, as a person would.

## 5. What can be done about a matter, before anything has been

`ephor work offers` prints what could be handed over about one matter and
what already has been: the recipes that match it, the workflows that could
be laid beside it, the tickets that exist with their states and verdicts, and
what ephor has run about it itself. `ephor work list` remains the ledger
across everything; this is one matter's work screen ([§FS-005-dispatch.4](FS-005-dispatch.md#4-the-ledger-is-ephors-record-and-never-the-truth-about-the-work)).

## 6. The gate, spelled out

`ephor failures` answers about a matter by its feed id as well as by the four
coordinates a quick action passes it, and prints the forge's own reasons for
refusing the merge beside what failed ([§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)). The
fourth coordinate is `--number` for a pull request and `--branch` for a watched
branch, which has no number to give. `ephor restart` takes the same id and the
same coordinates.

## 7. `--json` is the same answer, not a second one

Every command that prints a reading takes `--json` ([§REQ-002-parity.3](../requirements/REQ-002-parity.md#3-every-reading-answers-a-program)).

Conversation readings and reply outcomes add the binding position/target,
stale reason, pending payload, retry versus hold and resolution facts exposed
by the human reading. `assets/ephor-views.schema.json` describes these additive
facts, and parity entries cover the shared API, CLI and thread-menu moves.
A stale draft's review ([§FS-005-dispatch.13.2](FS-005-dispatch.md#132-a-stale-draft-is-shown-against-what-moved-since-it-was-drafted)) is `since`, on the draft and on
the reply outcome that refuses it. It has one entry per change, in order. Each
entry carries its `change` (`new`, `yours`, `edited` or `no-longer-shown`), the
`message` position the reading prints wherever the message is still shown, its
`author` and `at` where they are known, and its `text`. An edit also carries
the `before` it replaced. Where a new draft is offered, the draft adds
`redraft`, with the `recipe` and the `command` that drafts it again. Where the
draft is stale and none is offered, the draft adds `redraft_refused`, which is
the reason. `stale_reason` stays, and it is still the one line. Every one of
these fields is additive ([§REQ-002-parity.4](../requirements/REQ-002-parity.md#4-the-machine-form-is-a-contract-not-a-dump)).
Under it, standard output carries the reading alone: notes, progress and
provider failures go to the error stream, so what a program parses is never
interleaved with what a person reads.

A command that changes something prints its outcome under `--json` too —
what was dispatched, what was rebased and how each repository ended, what a
restart asked for and what it skipped, which tickets were cancelled and which
were left waiting, which managed workspaces were rewritten. The exit code
keeps saying what it said; the JSON says what happened.

A command that is **refused** answers the same way. Under `--json` the reason
lands on standard output as an outcome with `ok` false, whatever that command
would have printed had it worked, and the exit code is unchanged. A refusal
narrated only to the error stream leaves standard output empty, which is what a
move that worked and had nothing to say also looks like — so a program acting
on the reading alone would act on a move that never happened
([§GRUND-001-overseer.2](../grund.md#2-what-this-project-does-about-it)). A reply the carrier refused
([§FS-005-dispatch.13.3](FS-005-dispatch.md#133-a-send-the-carrier-refused-is-ended-not-held)) is one of these: its outcome has `ok` false and its
`says` carries the carrier's note, and the exit code is the nonzero one its
prose has.

Each shape is declared, and `ephor schema views` prints the document holding
every one of them ([§FS-006-project-interface.11](FS-006-project-interface.md#11-the-interface-is-versioned)) — every reading, and every
outcome a move reports. A field is added freely; renaming or removing one is a
release note ([§REQ-002-parity.4](../requirements/REQ-002-parity.md#4-the-machine-form-is-a-contract-not-a-dump)). The declaration is held to what the commands
actually print rather than to what they are named: a shape published as one
thing while its command prints another is a contract nobody can hold, and it
fails the build like any other untruth.

`refresh --json` says which histories a **narrowed** run asked
([§FS-011-command-line.9.2](FS-011-command-line.md#92-a-refresh-narrowed-to-one-source-or-one-capability)): each project it reports carries `answers`, one
entry per history the run asked, with its `source`, its `capability` (the fetch
subcommand, or null for a source whose answer is one history) and `ok`. A
run narrowed to one branch ([§FS-011-command-line.9.2.1](FS-011-command-line.md#921-a-refresh-narrowed-to-one-branchs-pull-requests)) adds `head` to each
entry, the branch whose pull requests it asked; no other run prints `head`. A
history not listed was not asked and was kept as it was. The top-level `skipped`
field is an array of project ids selected by the run but skipped because neither
their own configuration nor the site binds the named source. Both `answers` and
`skipped` appear only on narrowed runs. A plain refresh prints
exactly the fields it printed before, with neither field, so a parser of today's
document meets the new field only on a run that is itself new
([§REQ-002-parity.4](../requirements/REQ-002-parity.md#4-the-machine-form-is-a-contract-not-a-dump)).

Three commands print a document that is somebody else's rather than ephor's:
`ephor feed` and `ephor status` print the matters a source reported, and
`ephor list` prints the registry's own rows. Those shapes are declared where
they belong — the forge answer schema and the registry schema — and named
here as pointing there, because one document described twice is two
descriptions to keep true and only one of them will be.

`ephor work states` prints a fourth such document — the site's state machine,
or with `--project <id>` the one that project's new work roots get, which is the
runtime's own language ([§FS-005-dispatch.6](FS-005-dispatch.md#6-dispatch-is-offered-where-it-would-work-and-refuses-where-it-would-not)). It names what ephor installs, not what
every root runs: an existing root keeps its own `states.yaml`. With `--project`,
the machine is resolved in the order a new root of that project receives it —
the project's `work.states`, else the site's, else the shipped one — so what the
verb prints is byte for byte what ephor would install there. An id that is
neither registered nor configured is refused, naming it. `--project` names one
project's configuration rather than a set of projects, so it is not a scope
selector and the verb still refuses every selector ([§FS-011-command-line.9](FS-011-command-line.md#9-a-scope-selector-is-honoured-or-refused)).
Without `--project`, the answer is the site's `work.states`, or the shipped
machine when the site sets none — never one project's machine passed off as
everyone's.

It is not declared by reference, because ephor knows something about it the
document does not say: *which* machine is in force, and for whom. So the machine
rides in a field of a shape of ephor's own, beside where it came from: `source`
(`configured` or `shipped`) and `path` as before, `project` (the id asked for, or
null), `tier` (`project`, `site` or `shipped` — which rung answered), and
`overrides`, every project whose own `work.states` is set, as `{project, path}`
sorted by id and present as `[]` when there is none. A reader who got only the
document could not tell these apart, and they are different answers to "what
states can a ticket be in". In prose, standard output stays exactly the machine,
because that stream is what a reader redirects into a root's `states.yaml`. When
no `--project` was given and some project overrides the answer, one `note:` line
on standard error names those projects and the `--project` form that prints each.

Where ephor itself tells a reader to install a machine — a work root that holds
plans of its own and no `states.yaml`, or a root whose machine will not read —
the remedy it prints is `ephor work states --project <id> > <root>/states.yaml`
whenever the root belongs to one project, so following it installs the machine
ephor would have installed there; the bare form is left for a root of no single
project.


## 8. What is going is said, and the way in is printed

`ephor actions` marks every entry that has work going about its subject
([§FS-005-dispatch.21](FS-005-dispatch.md#21-what-is-already-going-is-shown-where-it-could-be-started-again)) with the same facts the screen sets apart: what is
running — the job, the run, or the window — since when, and what it is at. And
it prints **the way in**, because the way in is the ability and spawning the
reader's own program on it is not ([§REQ-002-parity.1](../requirements/REQ-002-parity.md#1-an-ability-is-a-key-that-reveals-a-fact-or-changes-the-world)): a job's log path, a
run's id and the runner's own attach command in the runner's own words, its
control address while it serves one, a window's handle. `ephor operations`
prints the same for every live root, beside the runner's own command for
stopping it ([§FS-005-dispatch.20](FS-005-dispatch.md#20-a-run-of-the-runtime-starts-beneath-the-screen-and-is-watched-by-attaching)) — shown, never run.

`ephor actions open <id>` is the key on a running row
([§FS-005-dispatch.21](FS-005-dispatch.md#21-what-is-already-going-is-shown-where-it-could-be-started-again)) as a command: it follows the log, attaches to the run,
or brings the window forward, by the same binding the key uses
([§FS-005-dispatch.22](FS-005-dispatch.md#22-a-window-of-the-readers-own-where-one-is-bound)), and refuses by name where the entry has nothing going.
`ephor operations attach <run>` is the same move from the board's side, where
the row is an execution root and not an entry ([§FS-005-dispatch.15](FS-005-dispatch.md#15-every-operation-is-visible-in-one-place)): every key
the board holds is a command too ([§REQ-002-parity.2](../requirements/REQ-002-parity.md#2-parity-runs-both-ways)), and a run somebody
started in another terminal is reachable by its id alone.

`ephor work run` starts the runtime detached and prints the run's id
([§FS-005-dispatch.20](FS-005-dispatch.md#20-a-run-of-the-runtime-starts-beneath-the-screen-and-is-watched-by-attaching)); `--watch` keeps the terminal and watches the run as
before, which is also what a runner that cannot detach does unasked, saying so.
It refuses a plan whose checkout a live run already holds, naming that run, and
`--force` starts it anyway
([§FS-005-dispatch.24](FS-005-dispatch.md#24-work-nobody-has-to-start-starts-itself)).

`ephor work dispatch -- <RUNNER_ARGS>...` and
`ephor work sync -- <RUNNER_ARGS>...` accept the same trailing command line
shape and pass that vector, in order and without interpretation, to every run
the invocation's own sweep starts. Each command's help advertises the trailing
arguments. Their lifetime is that one invocation only: they are not stored for
interface actions or later sweeps, and omitting them keeps each verb's existing
behaviour
([§FS-005-dispatch.24](FS-005-dispatch.md#24-work-nobody-has-to-start-starts-itself)).


## 9. A scope selector is honoured or refused

`--workspace`, `--tag` and `--org` are declared once and carried by every
command, so every command's help advertises all three. A command therefore
either **honours** the selector it was given or **refuses** it by name and
exits non-zero, and a command that refuses them says so in that same help
([§FS-011-command-line.9.1](FS-011-command-line.md#91-a-help-that-lists-a-selector-says-whether-the-verb-takes-it)). A flag that parses, prints in its help and changes
nothing is worse than one that errors, because the caller cannot tell the two
apart from the output: a sweep that believes it is scoped to one organization
runs over the whole site and nothing in what it prints says so
([§GRUND-001-overseer.2](../grund.md#2-what-this-project-does-about-it)).

The three project selectors — `--workspace`, `--tag`, `--org` — name a set of
projects, read from the registry. The verbs that read a set of projects honour
them: `list`, `status`, `feed`, `monitors`, `refresh`, `mark-read`, `branches`, the screen,
`work list`, `work dispatch`, `work sync`, `work run`, `work process`, and the managed-workspace
verbs `validate`, `ensure-agents` and `update` — and `rebase`, on the condition
below. Every other verb refuses each
selector it was given, naming itself and the flag and saying which selectors it
does take. Most of them refuse because they are about what they are given — one
item, one checkout, one file — and have no set of projects for a selector to
narrow. `doctor`, `capabilities` and `operations` refuse for the other reason:
they *do* read every project the site is configured with, but they answer for
the site itself rather than for a group the registry names, and their refusal
says so instead of denying the project set their own output prints. The
classification is total: every verb is on one side of it or the other.

`rebase` is in that enumeration on a condition, and it is the only verb that
is. Given a selector it sweeps every branch checkout of the projects the
selector names
([§FS-004-quick-actions.6.1](FS-004-quick-actions.md#61-the-same-replay-over-every-checkout-nobody-is-holding));
given none it is the one-checkout verb it has always been — the working
directory, `--checkout`, or `--item` — and a bare invocation inside a checkout
is unchanged. Both halves are this rule rather than an exception to it: a
selector that is there is honoured, and a selector that is not there is nothing
given, which is the distinction the rest of this section turns on. What changes
for a caller is the three wide forms: `--workspace`, `--tag` and `--org` on
`rebase` exit 2 today and sweep after, so anyone reading that exit code as a
permanent refusal is answered differently.

`--project` on `rebase` keeps the meaning it has — *which project the one
checkout belongs to* — and does not become a fourth selector: making it one
would silently change what `ephor rebase --project X` already does. Beside a
selector it is refused by name and exits 2, because it names one checkout's
project and a sweep has no one checkout. So is every other flag that names one
checkout or one matter: `--checkout`, `--item`, `--dispatch`, `--hand`,
`--onto` and `--upstream`, the last because a project declares its own main
branch and one base named across a sweep would be wrong for most of it. Every
one of those command lines exits 2 today for the selector alone, so no
invocation that works now gains a refusal. `--report` is the exception and
needs none: it writes the sweep's own report, one file, the same contract it
has for one checkout.

The registry and the site's watch list are two different files, and the
selectors name rows of the first while `status`, `feed`, `monitors`,
`refresh`, `mark-read`, `branches` and the screen pick their projects from the
second. A
selector is therefore resolved against the registry and then intersected with
what the site watches, and the intersection is applied where each verb picks
its projects rather than in a helper beside them.

`refresh` also takes direct project names, either as repeatable `--project
PROJECT` selectors or as the compatible positional `[PROJECTS]...` form. The
two spellings form one direct-project set: mixed input is their union, no name
from either spelling is dropped, and a project repeated within or across the
spellings is refreshed once. The direct set is then held to `--workspace`,
`--tag` and `--org` like every other project restriction: those selectors
intersect it, and a directly named project outside their scope is refused by
name rather than silently removed. A direct name that has no watched project
is likewise refused explicitly; it never falls back to refreshing every
watched project.

What a selector narrows is which projects a verb **reads**, not everything the
run does behind them. The sources that ask about no project in particular are
fetched once for the whole site and placed by ephor's own engine rather than by
the source ([§FS-008-attribution.2](FS-008-attribution.md#2-two-stages-one-engine)), so a scoped `refresh` still fetches
them and still writes their slot in every watched project's file — the projects
the selector left out included. Placing them inside the scope alone would file
what one of them found about a project outside it under what nothing claimed
([§FS-008-attribution.4](FS-008-attribution.md#4-unattributed-is-a-place-not-a-fate)), which is a wrong answer written to disk rather
than a narrower one.

A selection that comes out empty is **said**, never left looking like a quiet
site: a mistyped organization and an organization with nothing in it otherwise
print the same empty table, and that table is the failure this rule exists to
end. The verbs that read the watched projects refuse it, naming which end came
out empty — no such project in the registry, or none of the selected ones
watched here — and `ephor list`, whose whole reading is the rows, says in words
that no project matched.

`--all` is not one of them, and that is the second half of this rule: a flag
belongs to the verbs that read it. It was global, it meant **every branch
entry rather than only the active ones** to `validate`, `ensure-agents` and
`update`, and it meant "every project" to `mark-read` — one flag, two
meanings, and no way to tell from the output which one a run had used. It is
now declared by each verb that reads it and says there what that verb means by
it: the three managed-workspace verbs keep the branch-entry meaning, and
`mark-read --all` sweeps every watched project the way `work offers --all`
shows the tickets that are over. A verb that would ignore it does not declare
it, so it is refused before ephor is asked rather than advertised in help that
has nothing behind it.

A refusal is an answer like any other: under `--json` it lands on standard
output as an outcome with `ok` false ([§FS-011-command-line.7](FS-011-command-line.md#7---json-is-the-same-answer-not-a-second-one),
[§REQ-002-parity.3](../requirements/REQ-002-parity.md#3-every-reading-answers-a-program)). It is decided before any registry is read, so the
verbs that need no registry — `schema`, `check`, `validate --manifest` — still
need none in order to refuse. Both halves of the rule exit **2**, the code this
command line gives a configuration refusal: a refused selector and a refused
empty project scope are one rule answering, and a caller learns "the scope was
refused" from one comparison rather than two. An accepted scope yielding zero
managed branch entries is a successful outcome instead
([§FS-011-command-line.9.3](FS-011-command-line.md#93-an-empty-managed-branch-selection-is-said)).

The selectors are the first case of this rule rather than the whole of it.
Every value a command takes arrives in one of two spellings — the flag a reader
types, and the name a program state sets in the environment for that flag,
which are one input said two ways because the key and the command line are one
operation ([§FS-005-dispatch.12](FS-005-dispatch.md#12-work-an-algorithm-can-finish-does-not-start-with-a-model))
— and every one of them is **honoured, or refused naming the input it came in
on**. None of them is quietly dropped into the path the command would have
taken without it. A caller who passed `--branch` and is told that nothing said
which branch to check out has been given an answer about a command they did not
run, and the two are indistinguishable from the output, which is the failure
this rule opens with.

What counts as *given* is the distinction the rule turns on, and it is not
"valid". An argument that was not passed, and an environment variable unset or
empty once trimmed, are **nothing given**: the command falls through to
whatever it does without one, and that is not a refusal — a state machine
handing a program `BRANCH: "{meta.branch}"` about a matter that has no branch
depends on it. A value that *is* there and is not one the command can act on is
refused, naming the flag or the variable and quoting what it held: an unfilled
placeholder arriving as itself, a branch name git will not take, a name whose
workspace would land outside the project's own workspace area or on its work
root ([§FS-004-quick-actions.7.3](FS-004-quick-actions.md#73-where-the-workspace-goes-is-decided-before-anything-is-made)).
Refusing exits **2** and prints as every other refusal does, which is what lets
a caller tell "you gave me something I cannot use" from "you gave me nothing"
by the exit code alone. Every value is read before the command acts on anything
a caller would have to undo, so a refusal happens **instead of** the work
rather than after it: a report path nothing filled that is noticed only once
the branch has been replayed has left the replay standing and taken the exit
code the replay's own outcome needed.

### 9.1 A help that lists a selector says whether the verb takes it

The selectors stay global — where one may stand on the line, what a refusal
says and the exit code it takes are unchanged — so every command's help keeps
listing all three, under the one description they share. That description is
true of the verbs that honour them and false of the rest, and a reader who
steers by the help spends an attempt on a flag the verb was never going to
take. So the help of every verb that refuses the selectors **says so**, in the
words its refusal gives as its reason: `<verb> takes no scope selector:`
followed by *it is about what it is given, not about a set of projects*, or,
for `doctor`, `capabilities`, `operations` and `burn`, *it reads every project
the site is configured with and answers for the site itself, not for a group
the registry names*. A verb with commands of its own — `job`, `actions`,
`operations` — says it on its own help and on each of theirs, since each one
prints the selectors.

The sentence is derived from the one classification this section's refusal
reads, never written beside it, so a verb cannot be moved from one side of the
rule to the other while its help goes on saying the old thing. A verb that
honours the selectors carries no such sentence, and its help is what it was.

Four forms share their help with a form that honours them: `validate
--manifest` and `validate --schema-only` with `validate`, `ensure-agents
--type` with `ensure-agents`, and `feed --unattributed` with `feed`. Hiding
the flags could not have told those apart, and the sentence does: the shared
help names the form that refuses, as its refusal does — `validate --manifest
takes no scope selector: …` — and says nothing of the kind about the verb
without it.

### 9.2 A refresh narrowed to one source or one capability

The project selectors narrow which projects a `refresh` reads. Below them,
`--source NAME` narrows which source it asks, and `--only CAP`, which needs
`--source`, narrows that source to one capability. A ticket registered on a
branch a moment ago is then one `issues` call away from the feed rather than a
whole refresh of every pull request's threads and gates away from it
([§GOAL-004-handover](../goals.md#goal-004-handover-routine-moves-leave-the-persons-hands), [§FS-001-forge-interface.8](FS-001-forge-interface.md#8-a-refresh-is-asked-in-the-cheapest-form-the-forge-offers)): the cost of the refresh is
bounded by the question asked.

**Resolution.** `--source NAME` resolves the way `failures --source` and
`restart --source` do: each selected project uses its own binding of that name
where it has one, and otherwise the site's
([§FS-001-forge-interface.9](FS-001-forge-interface.md#9-a-source-is-bound-to-one-project-or-to-the-site-and-every-move-goes-back-to-the-source)). A site binding is fetched once and placed as a
plain refresh places it — in every project and in the unattributed bucket —
and in each place only that source's histories change. A selected project with
no binding of that name, where the site has none either, is skipped and named
in the output. A name that nothing in scope binds is refused. Discovered task
stores cannot be selected by `--source`, with or without `--only`; a plain
refresh reads them. A configured native source can still be selected by
`--source` alone. A refusal for a task store recommends the supported plain
refresh.

**Refusals.** Each of these exits **2** with its reason on the error stream (and
under `--json` as an outcome with `ok` false, [§FS-011-command-line.7](FS-011-command-line.md#7---json-is-the-same-answer-not-a-second-one)), and each
is decided **before any data call** — no `pull-requests`, `branch-gates`,
`issues`, `notices` or `messages` reaches any source:

1. `--only` without `--source`.
2. `--only` naming anything but one of the five fetch subcommands —
   `pull-requests`, `branch-gates`, `issues`, `notices`, `messages` — including
   the other subcommands of the protocol, `capabilities`, `failures` and
   `restart`.
3. `--only` on a source that is not a forge reached out of process: a native
   provider or a task store has one history, its whole answer, and nothing
   finer to ask.
4. `--only` on a source that resolves to the site's binding, for any selected
   project. A site source's subject is placed on the combined evidence of
   every capability's reports — a pull request's threads carry the ticket keys
   and authors a bare notice lacks — so one capability alone could file under
   the unattributed bucket what a full answer places on a project.
   `--source NAME` alone still refreshes a site source whole.
5. `--only` naming a capability none of the source's blocks declares. Knowing
   that takes the source's `capabilities` probe, which is not a data call; a
   probe that fails is a fetch failure (exit 3 or 4), not a refusal.
6. `--source` naming nothing any selected project or the site binds. The
   `monitor` source is ephor's own reading and nothing binds it, so it is
   refused here too ([§FS-021-monitors.17.4](FS-021-monitors.md#174-a-narrowed-refresh-reads-no-monitor)).
7. `--monitors-now` beside `--source` or `--only`: a narrowed run reads no
   monitor, so there is nothing for it to read now.

**What a narrowed run asks.** `--source NAME` asks every capability of that
source and commits it whole; `--only CAP` asks that one capability of every
block that declares it — a block that does not declare it is not called for it
— and commits that one history ([§FS-001-forge-interface.6.1](FS-001-forge-interface.md#61-every-contribution-to-one-provider-answer-counts)). Nothing else is
asked: no other configured source, no task store, no other site source, no
monitor, and no headroom probe ([§FS-005-dispatch.29](FS-005-dispatch.md#29-headroom-is-reported-to-ephor-and-vetoes-a-member-it-never-reorders)). Every history the run did not ask keeps
its reports and its times, so it reads exactly as old as it is
([§FS-011-command-line.12](FS-011-command-line.md#12-a-feed-read-from-a-cache-past-its-ttl-says-so)).

Exit codes count the contributions the run asked, as a plain refresh's do. A
plain `ephor refresh`, with neither flag, asks every source it asked before
these flags existed, and reads each refreshed project's due monitors besides
([§FS-021-monitors.6.4](FS-021-monitors.md#64-a-refresh-reads-the-monitors-that-are-due-and-no-others)). `ephor refresh [<project>...] --monitors-now` is a
plain refresh that reads every monitor of every project it refreshes, now and
out of cadence, and with no project named that is every watched project
([§FS-021-monitors.21.4](FS-021-monitors.md#214-reading-is-refresh)). Neither adds a field to what `refresh --json`
prints.

**The screen.** On the feed screen, `R` opens a picker for a source, then its
whole answer or one capability, using the CLI's resolution and refusals for the
same request. On a row placed on a branch, the picker also offers that branch's
pull requests, their threads and gate ([§FS-011-command-line.9.2.1](FS-011-command-line.md#921-a-refresh-narrowed-to-one-branchs-pull-requests)). Plain `r`
is unchanged, as is `R` on the work and burn screens.

#### 9.2.1 A refresh narrowed to one branch's pull requests

`ephor refresh <project> --branch <b>` asks for the pull requests whose head is
`<b>`, with their threads and gate, and nothing else. A status line that shows
the pull request of the branch it is on, refreshed every few minutes, then
costs one branch's question rather than the reader's whole workload
([§FS-001-forge-interface.8](FS-001-forge-interface.md#8-a-refresh-is-asked-in-the-cheapest-form-the-forge-offers), [§GOAL-002-glance](../goals.md#goal-002-glance-one-glance-answers-what-needs-me-now)). It asks out-of-process forges
that declared **Pull requests by head** ([§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)), handing
each declaring block `head` on one `pull-requests` call
([§FS-001-forge-interface.2](FS-001-forge-interface.md#2-two-transports-one-interface)), and commits each answer to that source's branch
history for `<b>` ([§FS-001-forge-interface.6.1.1](FS-001-forge-interface.md#611-one-heads-pull-requests-are-a-history-of-their-own)).

It needs exactly one selected project, and composes with `--source`, which
chooses the forge asked and resolves as in [§FS-011-command-line.9.2](FS-011-command-line.md#92-a-refresh-narrowed-to-one-source-or-one-capability). Without
`--source`, every out-of-process forge the project binds itself and whose every
block answering `pull-requests` declared `pull_requests_by_head` is asked; each
other forge the project binds is named in a `note:` and not asked. What is
asked is each such block's `capabilities` probe and its one `pull-requests`
call carrying `head`, and nothing else: no other capability, no other source,
no site source, no task store, no monitor and no headroom probe. An issue keyed
to the branch's ticket is not refreshed by it, and attribution still places
every pull request in the answer by its own evidence
([§FS-008-attribution.2.1](FS-008-attribution.md#21-a-matters-branch-is-one-it-names-never-one-its-conversation-quotes)).

**Refusals.** Each exits **2** before any data call, with its reason on the
error stream and under `--json` as an outcome with `ok` false
([§FS-011-command-line.7](FS-011-command-line.md#7---json-is-the-same-answer-not-a-second-one)), the way the refusals of [§FS-011-command-line.9.2](FS-011-command-line.md#92-a-refresh-narrowed-to-one-source-or-one-capability) do,
whose sixth (a `--source` nothing in scope binds) applies here too:

1. The run selects anything but exactly one project.
2. `--only` or `--monitors-now` beside `--branch`: `--branch` already names the
   one capability it asks, and a narrowed run reads no monitor.
3. `--source` resolves to the site's binding.
4. `--source` names a native provider or a task store.
5. `--source` names a forge with a block that answers `pull-requests` without
   declaring `pull_requests_by_head`, a forge none of whose blocks declares it
   included: otherwise one block's answer would pass for the source's. Knowing
   that takes the `capabilities` probe, which is not a data call; a probe that
   fails is a fetch failure (exit 3 or 4), not a refusal.
6. No `--source`, and no forge the project binds itself declares the
   capability.

A forge that has not declared the capability is refused with a reason and is
never asked for everything in its place.

**Exit codes** count the contributions the run asked, as a narrowed run's do:
0 when every block answered, 3 when every one failed, 4 when some did.

**What it says.** The help, the output, `refresh --json` and the screen call
what was asked "this branch's pull requests, their threads and gate" — never
"the branch's stream" or "the branch", since nothing else keyed to the branch
is asked. A run prints, per source asked,
``graal: asked gdev for fix/foo's pull requests, their threads and gate: 1 pull request``.
Under `--json` each `answers` entry carries `head` ([§FS-011-command-line.7](FS-011-command-line.md#7---json-is-the-same-answer-not-a-second-one)).

**What it leaves as it was.** Every declared history keeps its reports and its
times, so the project, and every other branch's pull requests, read exactly as
old as they are ([§FS-011-command-line.12](FS-011-command-line.md#12-a-feed-read-from-a-cache-past-its-ttl-says-so)), and an unheld rebase sweep still
refetches the project before it reads ([§FS-004-quick-actions.6.1](FS-004-quick-actions.md#61-the-same-replay-over-every-checkout-nobody-is-holding)).

**The screen.** On the feed screen, `R` on a row placed on a branch offers
"`<b>`'s pull requests, their threads and gate" for each out-of-process forge
the project binds, and the request it makes goes through this resolution and
these refusals. The cache records only a source's fetch capabilities, so the
entry is offered without knowing whether the source declared
`pull_requests_by_head`, and a source that did not is refused when the entry
is chosen, with the refusal's reason shown, as the picker already does for a
source with no recorded declaration ([§REQ-002-parity.2](../requirements/REQ-002-parity.md#2-parity-runs-both-ways)).

### 9.3 An empty managed branch selection is said

When `update` or registry-mode `ensure-agents` accepts the scope but selects
zero managed branch entries, its human outcome names the command, says that
zero managed branch entries were selected, and explains the selection's
branch-entry scope. A project with no `release_branches` or `branches` entries
contributes no workspace: its main checkout is not an implicit entry, and
`update` does not update it. `--all` widens to every branch entry, not to every
project or its implicit main checkout; the explanation makes that limit clear
both with and without `--all`.

The explanation must remain true when entries exist but inactive entries or
scope filters leave none selected. It may describe the selection rules without
claiming that no project declares branches; a claim about missing declarations
must be supported by the selected scope.

This accepted empty outcome retains exit 0. Under `--json` it remains exactly
one structured outcome: `count: 0` and `updated: []` for `update`, or
`count: 0` and `written: []` for `ensure-agents`, with no human prose in JSON
standard output ([§FS-011-command-line.7](FS-011-command-line.md#7---json-is-the-same-answer-not-a-second-one)). Successful nonempty writes add no prose outcome;
existing repository and hook progress is unchanged.
Existing selector and explicit project/workspace-ID refusals retain their
reasons and exit codes; an unresolved explicit ID does not become an accepted
zero result. Validation, including schema-only validation, and ad-hoc
`ensure-agents --type` keep their existing behavior.

## 10. A mutating verb above one project reports, and acts under `--act`

A selector that is honoured decides which projects a verb **reads**
([§FS-011-command-line.9](FS-011-command-line.md#9-a-scope-selector-is-honoured-or-refused)); it says nothing about what the verb then does to them, and
those are two questions rather than one. Reading at any width is free: a
summary of two projects and a summary of forty are the same act, larger.
Writing is not. A verb that hands work over, reopens it, or starts the runtime
changes a work root in every project the scope reaches, so the first invocation
that reaches a whole organization is a different kind of act from the one that
reaches a single checkout — not a bigger one
([§GRUND-001-overseer.2](../grund.md#2-what-this-project-does-about-it)).

The rule is that asymmetry: **a mutating verb whose resolved scope names more
than one project reports what it would do and writes nothing, and acts only
when the caller says `--act`.** The report is the verb's own dry run rather
than a second rendering beside it — `work dispatch` and `work sync` have one
already, and a dry run resolves everything and writes nothing
([§FS-005-dispatch.26](FS-005-dispatch.md#26-an-ordering-already-made-can-be-read-and-a-limit-bounds-what-runs)) — while `work run`, which had none, prints the work roots
and the tickets it would run. Every gated report names `--act` in what it
prints, because a reader who meant to act needs the word that does it and not
only the news that something was withheld.

The width is the **resolved** project set, counted after `--project` and
`--item` have narrowed it. One project resolved is what this command line did
before the rule, byte for byte, and so is one matter: `--item` names a matter
and not a sweep. A bare invocation at a site watching one project is therefore
unchanged, and a bare invocation at a site watching four is a sweep over four
whether or not a selector said so — which is why the shipped work-sync unit,
whose whole purpose is to sweep with nobody watching, passes `--act` on the
verbs it runs.

`--item` narrows the width only where the verb it was given to honours it, and
`work run --due` is the one place that does not: the sweep walks every project
the scope reaches whatever matter was named, so counting it as one matter there
would let a site-wide sweep write the ledger unheld. The exception is the
sweep's, not the flag's — `work run --item` without `--due` is one matter and is
counted as one, exactly as `work dispatch --item` is.

**An exclusion is not a narrowing, and never counts as one.** `work run --due
--except <root|item>` leaves named work roots out of the sweep
([§FS-005-dispatch.24](FS-005-dispatch.md#24-work-nobody-has-to-start-starts-itself)), and the width is resolved and counted **before** any
exclusion is applied: a sweep reaching four projects that excludes every root
but one is still a sweep over four, and still reports rather than acting without
`--act`. Otherwise the flag that says *skip this one* would also be the flag
that walks past this gate, which is the wider act disguising itself as the
narrower one that this rule exists to prevent. The gated report says what the
sweep would have said, exclusions and rests included — a root that would be
passed over is reported as passed over rather than as `would-run` — and it still
writes nothing, the ledger included.

**A verb whose pre-rule unit was narrower than one project is above the gate
the moment it sweeps, and its width is not counted.** The count above is in
projects because one project resolved is what those command lines did before
the rule, byte for byte — and that reason does not carry to a verb whose
byte-for-byte was one *checkout*. `ephor rebase --workspace <one project>`
resolves to one project and would replay every branch checkout in it, which is
not the act the count was protecting. So `rebase` reports and writes only under
`--act` whenever it sweeps at all, at any width
([§FS-004-quick-actions.6.1](FS-004-quick-actions.md#61-the-same-replay-over-every-checkout-nobody-is-holding)),
and the project count is not asked there. Where it sweeps nothing it is the
one-checkout verb it was, outside this rule entirely. The clause is written as
the general one rather than as `rebase`'s own, because the next verb whose unit
is smaller than a project belongs on the same side of it.

`--act` is global, declared beside the selectors and for their reason: a flag
each verb had to remember is a flag the next mutating verb forgets, and in the
selector forgetting is impossible. It is accepted exactly where the gate can
fire — `work dispatch`, `work sync`, `work run`, `work process`, `clean`, and `rebase` where a
selector makes it sweep — and refused **by name** everywhere else, exiting **2** like a
refused selector. A `rebase` that sweeps nothing is one of those elsewheres: the
gate cannot fire on one checkout, so the flag would parse and change nothing,
which is the fault [§FS-011-command-line.9](FS-011-command-line.md#9-a-scope-selector-is-honoured-or-refused) exists to
end. A flag that parses,
prints in its help and changes nothing is the fault [§FS-011-command-line.9](FS-011-command-line.md#9-a-scope-selector-is-honoured-or-refused) exists to end, and it
does not become acceptable one rule later.

`work retire` is one of those elsewheres by construction. It is about one
matter, named by its item, its branch or the checkout it runs in, and it sweeps
nothing ([§FS-005-dispatch.36.6](FS-005-dispatch.md#366-it-is-one-command-about-one-matter-an-action-and-an-answer-a-program-reads)), so `--act` is refused there by name
with exit 2, and the selectors are refused as `work cancel` refuses them. When a
verb that retires many matters at once comes, it is a sweep and is held to this
gate; this one is not that verb.

The classification is total on the command tree, as [§FS-011-command-line.9](FS-011-command-line.md#9-a-scope-selector-is-honoured-or-refused)'s is: every verb
says whether it sweeps, and a variant added without a line does not compile.
`update` and `ensure-agents` rewrite files in every managed workspace their
scope reaches and are deliberately **not** gated here; they are recorded as the
sweep they are, outside the gate, so joining it later is one word on a line
that already exists rather than a rediscovery of the whole rule.

A gated report is an answer like any other: under `--json` it is the dry run's
own reading with the gate named in it, and a refused `--act` lands on standard
output as an outcome with `ok` false ([§FS-011-command-line.7](FS-011-command-line.md#7---json-is-the-same-answer-not-a-second-one),
[§REQ-002-parity.3](../requirements/REQ-002-parity.md#3-every-reading-answers-a-program)).

### 10.1 A help that lists `--act` says whether the verb takes it

`--act` is global for the selectors' reason, and its help is the selectors'
case again: every verb's help lists it, and most verbs refuse it. So the help
of every verb that refuses `--act` says so in the terms its refusal uses —
`<verb> does not take --act.` and why: that it sweeps no set of projects, or,
for `update` and `ensure-agents`, that it is not held to the gate and acts at
every width. A form whose answer differs from its verb's is named there as it
is under [§FS-011-command-line.9.1](FS-011-command-line.md#91-a-help-that-lists-a-selector-says-whether-the-verb-takes-it):
`ensure-agents --type` sweeps no set of projects where `ensure-agents` is
ungated, and says so on the help they share.
`rebase`, which takes `--act` only where a selector makes it sweep, says that
condition — with no selector it is about the one checkout it was given — rather
than either half alone. `work retire` says `work retire does not take --act.`
and that it sweeps no set of projects, exactly as `work cancel` does, and its
help says it takes no scope selector. The five verbs the gate can fire on, `work dispatch`,
`work sync`, `work run`, `work process` and `clean`, carry no such sentence. As with the
selectors, the sentence is derived from the classification the refusal reads.

## 11. A report reaches a terminal as prose and a file as markdown

Some answers are a line and some are a **report**: what a checkout made of
every repository under it, what a replay did to every branch it replayed. A
report has more readers than a line does — a person watching a command run, a
file a state machine opens, a field a program parses — and the fault this rule
ends is writing it once, for whichever of them was thought of first, and
handing that one form to all of them.

### 11.1 What a terminal is handed carries no markup it does not render

**What a command prints to a terminal carries no markup a terminal does not
render**: no line-initial heading marker, no fence. A terminal renders none of
it, so a heading arrives as a `#` and a fenced message arrives between two rows
of backticks, and a reader looking for what a command could not do has to read
past the syntax to find it. Worse where the report travels inside another
line — the dispatch that could not make the workspace a recipe named says so as
a note beside the item it was for ([§FS-005-dispatch.25](FS-005-dispatch.md#25-work-about-a-matter-with-no-branch-can-mint-the-branch-it-needs)) — because the report's
first heading folds onto that line's prefix, and what is left reads as a fault
in ephor rather than as the news it is carrying.

The markdown form is not lost, because it was never the terminal's: it is what
`--report <path>` writes and what the `report` field of `--json` carries, both
declared as markdown and both for a reader that renders or stores it
([§FS-011-command-line.7](FS-011-command-line.md#7---json-is-the-same-answer-not-a-second-one)). So
one outcome is told twice, and a caller who wants the document has a flag that
hands it over unchanged. Neither telling may know something the other does not
([§REQ-002-parity.3](../requirements/REQ-002-parity.md#3-every-reading-answers-a-program)): they differ in their frame — a heading and a fence in one,
a sentence and an indent in the other — and in nothing else.

The rule is about **reports** and not about any one command. Whichever command
built it, a report reaching a terminal is prose and a report reaching a file or
a JSON field is markdown; a report embedded in a plan body is neither, and is
flattened by the rule the plan language has for it ([§FS-005-dispatch.3](FS-005-dispatch.md#3-one-rhei-per-item-one-ticket-per-dispatch)).

**A report carried inside another report takes the form of the document
carrying it**, not the form its own first reader would have asked for. A sweep
printing to a terminal nests each replay it made as prose, and the same sweep
writing a file nests each as markdown — because the nested report's reader is
the document it arrived in, and a form chosen from anything else would put a
fence in the middle of a page of prose.

#### 11.1.1 git's words are fenced in a run they cannot close

**The markdown form fences git's message in a backtick run longer than any
backtick run the message holds, and never shorter than three.** The message is
everything git printed, so it carries whatever a hook or the far side of a
fetch chose to print — and a hook guarding a plan prints fences of its own, a
gate's log the code it failed on. A fixed run of three is closed by the first
bare three-backtick line inside the message: the lines after it stand outside
every fence and read as the report's own prose, a heading among them reads as
one of the report's own sections, and a longer run inside opens a fence the
report's closing line is too short to close, which swallows whatever the
report says next. Carried into a plan body, that same message has its headings
flattened, so ephor rewrites the words it promised to carry whole.

The rule is the plan language's, not a second one: a longer fence holds shorter
ones ([§FS-005-dispatch.3.2](FS-005-dispatch.md#32-what-is-already-fenced-is-what-the-plan-language-fences)). So **every line of git's message lies inside the
report's fence, and the report ends with no fence open**, whatever the message
holds — in the `--report` file, in the `report` field of `--json`, and in the
plan body a recipe embeds the report in. This holds for every report that
quotes git, the replay's and the checkout's alike, and they reach for one rule
rather than each keeping its own.

### 11.2 A report names a repository for its reader

A report about a forest says something per repository, and what it calls each
one is a name a person reads rather than the directory a program opens. **A
report names a repository by its role, failing that by the handle its
declaration gave it — the registry row's id, the manifest's name
([§FS-006-project-interface.1](FS-006-project-interface.md#1-the-three-homes)) — and only failing that by its path.** Where the
forest has more than one repository the path is kept beside the name, because
the role says what a repository is and the path says where it is; where it has
one, the name stands alone.

A path is not a name. A project whose one repository is the root of its
checkout declares that repository's path as `.`, and a report headed by a full
stop reads as a fault in the writing rather than as the repository it means —
it sends the first reader of a refusal looking for a missing name in the
registry, which is the one place the answer is not. So **`.` is the one path a
report never puts beside a name**: a repository whose path is `.` is named by
its name alone, however many repositories the forest holds.

Where nothing declares the layout there is no name to reach for: the forest is
probed from disk, and no repository of it carries a role or a handle. The root
repository of such a forest is named **the checkout itself**, which is what it
is rather than a name invented for it; any other is named by its path, which is
a real name there.

The machine form goes on carrying the path. The `repo` field a reading gives
per repository is what a program opens a directory with, and a person's word
for it would open nothing ([§FS-011-command-line.7](FS-011-command-line.md#7---json-is-the-same-answer-not-a-second-one),
[§REQ-002-parity.4](../requirements/REQ-002-parity.md#4-the-machine-form-is-a-contract-not-a-dump)) — so naming is the prose
form's, and the two forms stay the same answer because the path is still in the
one that is parsed.

## 12. A feed read from a cache past its TTL says so

`ephor feed` prints from the cache and never fetches, so the rows it prints are
as old as the last refresh of each project they came from. A cache days old
reads exactly like a current one, and a matter that arrived since is absent
from it in the same way a matter that does not exist is — the reader cannot
tell "nothing new" from "not looked at", and the watch is trusted only while
that difference shows ([§GOAL-003-nothing-lost](../goals.md#goal-003-nothing-lost-the-watch-is-trusted-enough-to-retire-the-sweep)).

**For every project it selects, `feed` names on the error stream a cache older
than `defaults.ttl_seconds`, and a project it has no cache for at all.** The
line names the project, how long ago its cache was fetched, the TTL it is past,
and the command that cures it — ``demo fetched 5d ago, past its 10m TTL; run
`ephor refresh demo` `` — or, with no cache, that it was never fetched and the
same command. The judgement is the one `ephor status` makes when it decides to
refetch: a cache is past its TTL by the same rule, never a second one.

**A project's age is the oldest `asked_at` over its own declared histories**
([§FS-001-forge-interface.6.1](FS-001-forge-interface.md#61-every-contribution-to-one-provider-answer-counts)): every capability each source the project binds
declared, and its task stores. The site's sources do not count — `status`
refetches only a project's own sources, so an old site history would make every
`status` call refetch a project its own refresh can never make fresh — and a
capability a source did not declare does not count either. A history never
asked makes the project read *never fetched*, and "never asked" is judged from
the project's **bindings**, not from what the cache holds: a bound source with
no history in the cache counts as never asked, so a cache rebuilt by a model
change and then refreshed for one source still reads not fresh until every
bound source has been asked. A source that keeps failing is still asked on
every plain refresh and stamped asked, so it never holds a project past its
TTL; its failure stays visible through `stale` and `error`.

A project whose refresh asks nothing — no source of its own and no task store,
a legal configuration — has no history to be aged by, and takes its age from
the last refresh run that asked it, which is when `fetched_at` was stamped
([the cache model](../architecture/AR-006-matters.md#4-the-cache-is-a-cache)). Otherwise it would read never fetched forever, `status`
would refetch it on every call, and the command this line prints would cure
nothing.

Only what a run asked is re-stamped. The site sources' write at the end of a
refresh puts their histories into every project's file, but stamps `fetched_at`
only on the projects the run asked: `ephor refresh graal` no longer makes every
other project read as just fetched, and each reads as old as it is. A refresh
narrowed by [§FS-011-command-line.9.2](FS-011-command-line.md#92-a-refresh-narrowed-to-one-source-or-one-capability) stamps the histories it asked and no
other, so after `ephor refresh graal --source gdev --only issues` the project
still reads as old as its pull-request history, and `feed` still prints this
line for it.
A branch history ([§FS-001-forge-interface.6.1.1](FS-001-forge-interface.md#611-one-heads-pull-requests-are-a-history-of-their-own)) is not a declared history,
so `ephor refresh graal --branch fix/foo` makes neither the project nor any
other branch read fresh, and this line still prints after it.

Every cached row is still printed, standard output does not change — the prose
rows, and the `feed --json` document a program parses
([§FS-011-command-line.7](FS-011-command-line.md#7---json-is-the-same-answer-not-a-second-one), [§REQ-002-parity.4](../requirements/REQ-002-parity.md#4-the-machine-form-is-a-contract-not-a-dump)) — the exit code does not change,
and `feed` still does not refetch. A project whose cache is younger than its
TTL draws no line.

## 13. The monitors, as a table and one by one

`ephor monitors` prints the Monitors page as a table, and `ephor monitors show
<project>/<id>` one monitor's detail view, each with `--window` and `--json`
([§FS-021-monitors.21](FS-021-monitors.md#21-the-commands)). `monitors` reads a set of projects and honours the scope
selectors ([§FS-011-command-line.9](FS-011-command-line.md#9-a-scope-selector-is-honoured-or-refused)); `monitors show` is about the one monitor it is given and
refuses them. Both read the store and the cache, and neither fetches, runs a
monitor or writes. `ephor monitors --check` exits `4` when a status it prints
is down or unknown, as `status --check` does on unread needs-response items
([§FS-021-monitors.21.2](FS-021-monitors.md#212---check-turns-down-and-unknown-into-an-exit-code)).
