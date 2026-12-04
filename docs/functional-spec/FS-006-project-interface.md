# FS-006-project-interface: a project and ephor meet over one interface, in three homes

ephor requires capabilities of a project, never artifacts in it
([§REQ-001-boundary.3](../requirements/REQ-001-boundary.md#3-requirements-on-a-project-are-capabilities-never-artifacts)): a project is fully watchable exactly as it stands, and
everything beyond watching is something the project *can do* or *chooses to
offer*. This section is the whole of how a project and ephor speak — where
each fact lives, how a command is invoked, what it may answer, and what its
absence degrades to — so that tracking a new project costs minutes and
touches nothing in it ([§GOAL-005-costless](../goals.md#goal-005-costless-watching-costs-the-watched-nothing)). Whatever crosses this interface
in structure is validated against a published schema; nothing crosses it as
linked code.

## 1. The three homes

Every fact the interface carries lives in exactly one of three places.
**Description and identity** live in the registry row: where the forest is,
how a branch becomes a workspace, and the signals by which the project's
matters are recognized ([§FS-008-attribution.1](FS-008-attribution.md#1-identity-is-declared-and-the-row-has-the-last-word)). **Operational bindings**
live in site configuration: which command fills which verb, which runtime
runs work, the person's own actions and recipes. **Conventions** are probed
in the checkout: well-known names a project carries for its own sake. One
precedence resolves them all — *site configuration over manifest over
probe* ([§REQ-001-boundary.2](../requirements/REQ-001-boundary.md#2-three-homes-one-resolution-order)) — so a probe is a default, a manifest is a
declaration, and the person always has the last word.

## 2. The manifest is offered, never required

A project that chooses to speak places one file, `ephor.json`, at its forest
root (decided in [§DF-001-manifest-offered](../decisions/functional/DF-001-manifest-offered.md#df-001-manifest-offered-the-manifest-is-offered-never-required)). It may declare identity hints,
the forest's own layout, check verbs, gate verbs, task stores, offers, and
monitors ([§FS-021-monitors.4.1](FS-021-monitors.md#41-the-manifest)) — every field optional, an empty
manifest valid, and nothing in it able to gate a capability that probing or
site configuration could not establish alone. Monitors are about the project
rather than one branch of it, so ephor reads them from the manifest in the
project's checkout of its default branch where one resolves, and from the
forest root's otherwise; every other field is read at the forest root. Identity fields are hints the
registry row adopts unless it overrides: **the row is authoritative, because
attribution keys must not be forgeable by a checkout.** Manifest commands
run with exactly the trust a person extends to running the project's own
build, and the row can narrow it — honoring the manifest fully, reading only
its descriptions, or ignoring it — for checkouts trusted less. A row that
reads only descriptions still reads a monitor from a file, which is data, and
runs no monitor command ([§FS-021-monitors.4.5](FS-021-monitors.md#45-a-row-that-trusts-only-descriptions-reads-files-and-runs-no-command)). Offers are
menu entries a person invokes; what spends agent time on its own match (a
recipe) is site configuration only, because a repository does not get to
spend it.

## 3. A summons: environment in, exit code and answer out

Every command the interface names — a check verb, a gate verb, a checkout, a
task store's CLI, an offer, a monitor's command — is invoked one way. It runs
in the resolved place: the item's branch workspace where one resolves, the
forest root otherwise, a manifest-designated repository of the forest where
the entry says so. A monitor is about no item, so its command runs in the
project's default branch's workspace where one resolves, and at the forest
root otherwise ([§FS-021-monitors.5.3](FS-021-monitors.md#53-the-place)). It receives the dossier as `EPHOR_*` environment — one
vocabulary, identical to what a shell action and a state-machine script receive
([§FS-005-dispatch.8](FS-005-dispatch.md#8-the-ticket-carries-the-item-as-data-not-only-as-prose)). It answers first with its exit code — `0` for done,
non-zero for failed, `75` for *parked*: not applicable now, ask again later —
and optionally in structure, written to the file named by `$EPHOR_ANSWER`. A
monitor's command receives every item variable empty, and `EPHOR_MONITORS`
naming the monitors it reads ([§FS-021-monitors.5.4](FS-021-monitors.md#54-the-environment)).
Standard output and error remain the command's own, streamed to the person
or the log; a contract that parsed them would make every honest build log a
protocol violation.

**Paths in that environment are spelled so the shell can read them.** The
command is invoked through a shell, so `$EPHOR_ANSWER` and the rest are
strings that shell parses before anything opens them — and where a platform's
native spelling separates directories with the shell's own escape character, a
path handed over verbatim stops being a path: the redirect lands somewhere
else, or nowhere, and the answer comes back empty with nothing saying why,
which is the silence [§REQ-001-boundary.1](../requirements/REQ-001-boundary.md#1-the-anatomy) refuses. Path-valued variables use
`/` between their segments on every platform. This costs nothing where the two
spellings already agree, and a command that only passes a path on to another
program sees no difference either way; the place the command runs in is set by
ephor rather than spelled to the shell, so it is not involved.

**What the matter's own source said about it reaches the command by name.** A
matter carries `meta`, the bounded map of what its source said about that
matter ([§FS-005-dispatch.8](FS-005-dispatch.md#8-the-ticket-carries-the-item-as-data-not-only-as-prose)), and each key it carries becomes one variable:
**`EPHOR_META_<KEY>`**, the key upper-cased in ASCII with `-` written `_`. So
`context` arrives as `EPHOR_META_CONTEXT` and `roll-out` as
`EPHOR_META_ROLL_OUT`. The spelling is contracted here because this is where
the environment is contracted, and it is one direction only: the variable is
derived from the key, never the key from the variable. **Two keys that fold to
one name set no variable at all**, and the fold is reported like a dropped key
— a variable that could be either key's is a fact about neither — while both
keys stay in `meta`, where a selector ([§FS-005-dispatch.31.1](FS-005-dispatch.md#311-and-it-can-ask-what-the-matters-own-source-said-about-it)) and a template
name them unambiguously.

**`EPHOR_META_*` is the one part of this vocabulary a state-machine script does
not receive**, and the *one vocabulary* above is to be read with that
exception. The reason is the map's own direction: `meta` is read-only inward
([§FS-005-dispatch.8](FS-005-dispatch.md#8-the-ticket-carries-the-item-as-data-not-only-as-prose)), so what a source said about a matter reaches neither
road into a runtime's own process — not the summons ephor hands the runtime,
and not the ticket metadata a state machine renders its `{meta.*}` from, which
is the closed list of identifiers and never these keys. The enumeration is what
keeps that honest rather than dangerous: in such a process `EPHOR_META_KEYS` is
unset, so a script reading the contract above finds no key listed and treats
nothing as this matter's, which is the right answer. A runtime that wants these
facts asks for them in the brief, where a template names them.

**And one fixed name says which of them are this matter's.** A summons does not
start from a cleared environment, so every name a matter can answer is also set
— empty — on a summons about something that is not a matter; otherwise a
command about a branch would read some other matter's title as this branch's.
An open namespace
cannot be emptied that way: ephor cannot blank an `EPHOR_META_CONTEXT` it has
never heard of, and a script reading one would be reading whatever launched
ephor. So **`EPHOR_META_KEYS`** carries the enumeration — the keys this matter
carries, one per line, always set and empty where there are none — and the
contract is that an `EPHOR_META_*` variable is this matter's **only if its key
is listed there**. That is the one fixed name the open namespace needs, which is
what keeps the vocabulary enumerable and lets a summons about anything else
answer the whole of it.

**The matter's deadlines in force reach the command by two fixed names.**
`EPHOR_SOFT_DEADLINE` and `EPHOR_HARD_DEADLINE` each carry the instant in RFC
3339, in UTC, whoever said it ([§FS-022-deadlines.2.3](FS-022-deadlines.md#23-the-readers-word-stands-deadline-by-deadline)), and are empty where no
such deadline is in force ([§FS-005-dispatch.8.2](FS-005-dispatch.md#82-the-deadline-in-force-is-carried-too)). Like every name a matter can
answer, both are set, empty, on a summons about a branch or a project, so a
command never reads another matter's deadline as this one's.

## 4. The answer envelope

Structured answers share one envelope, speaking the model's nouns
([§FS-007-matters](FS-007-matters.md#fs-007-matters-the-feed-is-made-of-matters-and-a-matter-knows-why-it-is-there)): `matters`, `discussions`, and `events` for sources with
something to report; `summary`, `url`, and `needs_response` for the common
one-line cases; `failures` and `features` as verb-level conveniences that
ephor normalizes into events and facts; `data` as free passthrough that
returns wherever the dossier's metadata goes, save five names: a matter's
`soft_deadline` and `hard_deadline` are read as the source's word on its
deadlines, `soft_deadline_reason` and `hard_deadline_reason` as its word on
why it states each ([§FS-022-deadlines.2.1](FS-022-deadlines.md#21-a-source-states-it-under-two-keys)), and `deadline` is ephor's own, where it says
what is in force, so a source's key of that name is not carried; and `monitors`, the samples of
a project's monitors ([§FS-021-monitors.8.1](FS-021-monitors.md#81-a-sample)), which a custom-status answer may
carry beside its matters ([§FS-021-monitors.8.3](FS-021-monitors.md#83-a-custom-status-answer-may-carry-samples-too)). Each verb's contract names the
fields it reads and ignores the rest, and unknown fields are ignored
everywhere — the envelope evolves by addition, and an incompatible change is
a version bump with a changelog entry ([§FS-006-project-interface.11](FS-006-project-interface.md#11-the-interface-is-versioned)). Paths in an answer resolve
against the summons's working directory.

For a `custom-status` binding using `format: "answer"`, each reported
`matters[]` row keeps the source's account of its activity. A supplied `time`
is the row's `updated_at`; it is authoritative on every observation. When the
source omits `time`, ephor reuses the activity time retained for the same
provider slot and source-stated matter key — including a time the source
supplied on an earlier observation — or establishes the time the key was first
seen when there is no retained observation. A successful answer that omits the
key ends that observation, so a later reappearance establishes a new
first-seen time. A failed refresh instead keeps the stale last-good slot and
its activity times. Thus refreshing an unchanged answer is not activity, while
a later supplied time or an independently changed state remains movement
([§FS-005-dispatch.5](FS-005-dispatch.md#5-an-item-that-moved-reopens-its-work)).

The row also keeps its typed envelope metadata alongside `data`, with a typed
field winning a same-named conflict and unrelated passthrough surviving.
Presence matters for `terminal`: an explicit `true` or `false` is kept as
source-stated finality, while omission leaves finality to the ordinary state
inference. A `terminal` value inside `data` is passthrough, not an explicit
envelope field, and cannot decide finality. These rules apply only to
`custom-status` answer-envelope matter rows. An answer carrying only `summary`
still becomes one refresh-timed status line, and the legacy stdout `text` and
`json` formats keep their refresh-time behavior.

## 5. Checks are verbs, and every script is self-contained

A project's checks are three well-known names probed at the forest root —
`./check.sh` the aggregate, `./check-style.sh` the fast style pass,
`./smoke-test.sh` the smoke — or the same three declared in the manifest
under whatever paths the project prefers. Each is self-contained: a smoke
test that needs a build performs its build, because how a project builds is
the project's knowledge and stays there. Smoke may enumerate **features** —
`--list` printing one id per line, or a static list in the manifest — and a
feature id given as an argument runs that feature's smoke alone; without
enumeration, smoke is one opaque verb and that is a complete
implementation. Which verbs run, and in what order, is policy above the
interface: a verify step sequences them from site configuration, one
summons each.

## 6. The gate is the project's, in three verbs

How to ask a project's CI what it is doing is project truth — the same for
every person who works on it — so its home is the manifest, with site
configuration overriding where credentials or variants demand. Three verbs:
**status** answers the gate's counts per repository of the forest;
**failures** answers what actually failed, as the failing job, its log, and
the error where it can be had — the expensive question, asked on demand
([§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)); **restart** re-runs the gate,
committing nothing, at the scope it is asked for — everything the gate covers,
or only what is not green
([§FS-004-quick-actions.9](FS-004-quick-actions.md#9-a-gate-is-offered-the-restart-in-two-shapes)) —
and, where only what is not green is asked for, that means the failing gate
and every gate downstream of it, under the semantics of [§FS-005-dispatch.11](FS-005-dispatch.md#11-a-failure-that-is-not-the-changes-fault-is-restarted-not-fixed).
The scope crosses the seam as part of the ask, because the cheap re-run and
the expensive one are different questions and only the caller knows which was
meant. A forge-hosted gate needs no manifest at all: the
provider's own gate capability is the shipped default binding. A project
with an internal gate binds three commands, and nothing above the seam can
tell the difference.

## 7. The project's own tasks are read where they live

A project may keep its own work in its checkout — a plan directory, a
git-backed issue store — and a **task store** ephor recognizes is read
through the store's own files and CLI, as matters with their discussions
([§FS-007-matters](FS-007-matters.md#fs-007-matters-the-feed-is-made-of-matters-and-a-matter-knows-why-it-is-there)), into the same feed under the same rules as anything a
forge reported. Recognition is by probed convention or manifest
declaration; attribution is the checkout's own project; and the stores are
project-native things that exist without ephor — a store's presence is a
capability rung, never an obligation.

The word is **task**, and it is one name for one thing
([§FS-001-forge-interface.3](FS-001-forge-interface.md#3-policy-lives-above-the-interface-never-in-an-implementation)): a *ticket* is what a remote tracker keys, an
*issue* is what a forge files, and these are neither — they are the
project's own work, written down in the project's own checkout. So the row
they land on is **Tasks** ([§FS-003-feed-categories.1](FS-003-feed-categories.md#1-the-categories)), the rung is *tasks*
([§FS-006-project-interface.10](FS-006-project-interface.md#10-capability-rung-by-rung)), and the manifest key is `tasks`. What is not one of these keeps its
own name: the ticket ephor writes to dispatch work ([§FS-005-dispatch.3](FS-005-dispatch.md#3-one-rhei-per-item-one-ticket-per-dispatch)) and
the ticket keys a forge is asked for ([§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)) are other
things and are called what they are.

**Every plan shape the runtime recognizes is read.** In the shipped binding
that is both a plan file directly in the store (`*.rhei.md`, and the existing
`*.panta.md` compatibility spelling) and a direct, non-hidden directory
workspace containing `index.rhei.md`, with its tasks in the Markdown files
under `tasks/`. The workspace directory is the plan id: two sibling workspaces
may use the same task id and still produce distinct matter ids, and repeated
reads produce the same ids and retain the path of the plan each matter came
from. The shape is the runtime binding's grammar; recognizing it requires no
ephor-specific manifest or other project artifact.

**A task in a final state is not read.** Final is the store's own word: what
its applicable state machine declares final. A directory workspace's declared
machine answers for that workspace; where it declares none, the store root's
declared machine answers, and where the store root declares none the runtime's
built-in default answers, since those are the machines the tasks actually run
under. An existing machine is authoritative
([§FS-005-dispatch.6](FS-005-dispatch.md#6-dispatch-is-offered-where-it-would-work-and-refuses-where-it-would-not)):
a state that is final only at the root remains open under a workspace machine,
and one final only in the workspace is not read. Such a task is history the
store keeps, not news the feed carries: it has no activity time of its own
beyond its file's, so under [§FS-003-feed-categories.2](FS-003-feed-categories.md#2-recent) every finished task in a plan would resurface each
time the plan was touched, and a store that is the record of a project's work
would drown the feed in its record. The store keeps the finished work and
answers for it; the feed shows what is open. A declared machine that cannot be
read is a store that did not answer, never permission to substitute another
machine, exactly like a plan that cannot be read
([§FS-001-forge-interface.6](FS-001-forge-interface.md#6-a-source-that-did-not-answer-says-so-and-says-which-kind-of-not)).

**A human gate waits on the reader.** A store task whose effective machine
marks its current state as gating needs the reader's response. Refreshing the
store remains read-only; the explicit review and transition described by
[§FS-005-dispatch.9.1](FS-005-dispatch.md#91-a-human-gate-is-reviewed-and-moved-where-its-matter-is-read)
asks the runtime to make the owner's declared move. A plan ephor laid is
reviewed through the matter it belongs to rather than reintroduced as fresh
work by the store.

**A plan ephor caused to exist is not read.** The store holds the project's
work, and a plan ephor put there to *do* some of that work is ephor's own
filing rather than a second piece of it. So the seam yields no matter for such
a plan and none for any of its tasks. This is absolute: no depth, no recipe
key, nothing that relaxes it. Without it the seam closes a loop — a recipe
selecting this source and minting a checkout per task
([§FS-005-dispatch.25](FS-005-dispatch.md#25-work-about-a-matter-with-no-branch-can-mint-the-branch-it-needs))
gets a store in every checkout it mints, writes its plan inside that store, and
is offered its own plans back as fresh work on the next read, each one minting
again.

**Which plans those are is read from what ephor wrote on disk beside them,
never from the ledger** ([§FS-005-dispatch.4](FS-005-dispatch.md#4-the-ledger-is-ephors-record-and-never-the-truth-about-the-work)): the record of what ephor did is not
the truth about what is on disk, and a plan moved, copied or restored under a
ledger that never heard of it must still read the same. There are two marks,
because ephor stands in two relations to the two plan shapes:

- A plan ephor **authored** carries ephor's own dossier block. Every verb that
  authors a plan authors it through the one writer that emits that block, so
  the rule tests the mark and never enumerates verbs — a writer added later is
  covered the day it is written.
- A plan ephor **asked the runtime to render** is not ephor's to write
  ([§REQ-001-boundary.1](../requirements/REQ-001-boundary.md#1-the-anatomy)), so it carries no block of ephor's. It is named instead by
  ephor's own hidden corner beside it in the same work root, keyed by the
  plan's id — the place ephor already puts what it carries for that plan
  ([§FS-005-dispatch.15](FS-005-dispatch.md#15-every-operation-is-visible-in-one-place)).

**And one case is deliberately outside the rule: a plan the project wrote that
a dispatch merely appended a ticket to stays a matter, with all its tasks —
including the one ephor appended.** It carries no block and has no corner, and
appending to somebody's plan is not causing it to exist. Authorship is what
decides, because the other reading would delete a project's own tasks from its
own feed the first time ephor dispatched into their plan. A reader's habit
expects the opposite, which is why it is said here.

The consequence of putting the fact on disk is that deleting the mark restores
the matter: a rendered plan whose hidden corner somebody removed is read again,
because everything ephor writes into a checkout must be deletable
([§REQ-001-boundary.4](../requirements/REQ-001-boundary.md#4-the-footprint-rule)) and the one store that could not be deleted that way —
the ledger — is forbidden this job. An authored plan carries its mark inside
the plan file and cannot lose it without losing the plan, which is the shape
the loop above is made of.

**This narrows the feed and nothing else.** Ephor's own work stays as visible
as it was: every plan a work root holds is still watched whoever wrote it
([§FS-005-dispatch.15](FS-005-dispatch.md#15-every-operation-is-visible-in-one-place)), and the rows work stands on are read from ephor's record
beneath the matter it is about. One directory, two readers, and only the
feed-facing one applies this test.

**Where they live is per branch, where a project has branch workspaces.**
Work about a change belongs in that change's working tree
([§FS-005-dispatch.3](FS-005-dispatch.md#3-one-rhei-per-item-one-ticket-per-dispatch)), so a branch-addressable project keeps a store per
workspace rather than one at the forest root. Both places are read: the root,
for a project whose checkout is its root, and every branch workspace on disk
that holds one, for a project whose branches have trees of their own. Reading
only the root leaves such a project writing its work into a place it never
looks again — work dispatched, plans on disk, and a feed that shows none of
it.

Verified on disk rather than derived from the registry row. The row names the
branches somebody wrote down; the stores are wherever branches were actually
checked out, and the two are not the same list.

**What the store says about one of its own tasks is read with it.** A plan may
carry a block about a task — which slice of the project's work it belongs to,
which customer or environment it is about — in the store's own grammar, keyed by
the task's own id, and it is there for the project's sake whether or not ephor
ever runs. Where the store's grammar has such a place, ephor reads it and
carries it on the matter as `meta`, bounded and subtracted exactly as
[§FS-005-dispatch.8](FS-005-dispatch.md#8-the-ticket-carries-the-item-as-data-not-only-as-prose) requires, so a selector ([§FS-005-dispatch.31.1](FS-005-dispatch.md#311-and-it-can-ask-what-the-matters-own-source-said-about-it)), a brief and
a summoned program ([§FS-006-project-interface.3](FS-006-project-interface.md#3-a-summons-environment-in-exit-code-and-answer-out)) can each key off it instead of re-opening and re-parsing
the file ephor has already parsed ([§GOAL-001-fewest-moves](../goals.md#goal-001-fewest-moves-the-most-frequent-response-is-the-cheapest-one)).

**The documented key is the task's own id** — the id the store uses for that
task in the same file, and the one ephor's own tickets are recorded under. A
plan-qualified spelling, the plan's id and the task's id joined by a dot, is
**accepted as an alias** so that a store already writing it keeps working; it is
accepted rather than documented, and where a plan somehow writes both the bare
id wins. Reading a key the store keeps for itself is probing a convention, not
requiring an artifact ([§REQ-001-boundary.2](../requirements/REQ-001-boundary.md#2-three-homes-one-resolution-order)): this is a convention a project may
already have and never one it should adopt ([§REQ-001-boundary.3](../requirements/REQ-001-boundary.md#3-requirements-on-a-project-are-capabilities-never-artifacts)), so a store
that says nothing has said nothing, and a selector asking about it refuses
rather than matching. A block that will not parse is the store failing to answer
for that plan, by the rule above, and is reported as such — never read as a plan
that said nothing about its tasks.

**A task states its deadlines in that same block, under two names.** Where the
block about a task says `soft_deadline` or `hard_deadline`, the value is also
the source's word on that deadline ([§FS-022-deadlines.2.1](FS-022-deadlines.md#21-a-source-states-it-under-two-keys)): an RFC 3339 instant,
or a bare date read as the end of that day in UTC. It stays in `meta` as well,
so a selector already keying off it keeps matching. A value that does not read
as a time is not carried as a deadline, and is noted with the store's answer,
naming the task, the key and the text, as a dropped key is.

**A workspace ephor makes gets a store.** Where ephor creates a branch
workspace ([§FS-004-quick-actions.7](FS-004-quick-actions.md#7-a-workspace-that-is-not-there-is-offered-the-checkout)) it initializes one there, so the first
dispatch into that branch has somewhere to land and what is under way is
visible from the moment the tree exists. This is not an artifact required of
the project and does not bend [§REQ-001-boundary.3](../requirements/REQ-001-boundary.md#3-requirements-on-a-project-are-capabilities-never-artifacts): the store ignores itself,
so what it holds is ephor's own planning state that happens to live in a
checkout, never content the project carries. A project cloned without ephor
is byte-for-byte what it was. That promise is about **version control and
nothing else** — it says the checkout is unchanged, and it never said the seam
declined to read what the store holds. The seam does decline a plan ephor
caused to exist, by the rule above, which says so rather than leaving it to be
inferred from this sentence.

**The runtime makes its own project; ephor says where.** What a runtime
project consists of is the runtime's answer, so ephor asks the runner for one
rather than writing the runner's files out of a copy of that answer compiled
into ephor — two answers to one question drift the first time the runner
changes its mind, and the reader who then runs the runner by hand is the one
who finds out. What ephor supplies is the directory: the work root it already
resolves for this workspace, so a person who moved the work root gets the
project there rather than wherever the runner would have put it left to
itself. Ephor's own state machine ([§FS-005-dispatch.6](FS-005-dispatch.md#6-dispatch-is-offered-where-it-would-work-and-refuses-where-it-would-not)) is installed beside
what the runner wrote, and the self-ignore above stays ephor's whatever the
runner's project would say about version control — the paragraph above is a
promise about the checkout, and the runner has made none. For the same reason
the runner is asked not to leave its own discovery note beside the project: a
note in the checkout's `AGENTS.md` is a change to the branch, tracked or
untracked, and ephor said there would be none. Where the runner is not on the
machine, ephor writes the store it can and says what it could not do: a
checkout that failed because a convenience did is a checkout that did not need
to fail.

## 8. The checkout contract

A project may bind one **checkout** command; its contract is to make
`$EPHOR_WORKSPACE` exist, and ephor verifies the directory afterwards
rather than trusting the exit code alone. Where none is bound, ephor
supplies the git checkout itself ([§FS-004-quick-actions.7](FS-004-quick-actions.md#7-a-workspace-that-is-not-there-is-offered-the-checkout)). Everything that
needs a workspace — offers marked as requiring one, work whose recipe edits
the change — is gated on this contract and degrades by naming it.

**The binding is the maker, on every path that makes a branch workspace.** The
key a reader presses, `ephor checkout` typed by name, the command a program
state runs, and the dispatch that mints the workspace a `branch` template named
([§FS-005-dispatch.25](FS-005-dispatch.md#25-work-about-a-matter-with-no-branch-can-mint-the-branch-it-needs)) all summon the bound command; ephor's own git
is what makes the workspace where none is bound, and never a second maker
standing beside one that is ([§FS-004-quick-actions.7](FS-004-quick-actions.md#7-a-workspace-that-is-not-there-is-offered-the-checkout)). A binding
honoured on some of the paths that cross a seam and not the others is a seam
that is not done ([§REQ-001-boundary.1](../requirements/REQ-001-boundary.md#1-the-anatomy)), and the site that bound a
sparse slice would get a whole tree from every path but one — silently, since a
directory is there either way. So the command is asked about branches nobody has
cut and with no matter behind it at all, which is what the vocabulary below has
to answer for.

**What the command is guaranteed.** `EPHOR_PROJECT`, `EPHOR_ROOT` and
`EPHOR_WORKSPACE` always. `EPHOR_BRANCH` is **the branch this checkout is
making** — for a minted workspace the rendered name nobody has cut yet, not
whatever the matter carries, because the matter's answer would be empty exactly
where the command needs one. The matter's own names — `EPHOR_ITEM_ID`,
`EPHOR_TITLE`, `EPHOR_NUMBER` and the rest of the one vocabulary
([§FS-005-dispatch.8](FS-005-dispatch.md#8-the-ticket-carries-the-item-as-data-not-only-as-prose)) — come from the matter where there is one and are
**empty rather than absent** where there is none: a summons does not start from
a cleared environment ([§FS-006-project-interface.3](FS-006-project-interface.md#3-a-summons-environment-in-exit-code-and-answer-out)), so a name left unset is inherited, and a checkout
asked for by branch alone would read some other matter's title as this one's. A
call with no matter behind it runs the command rather than refusing; there is
nothing about a matter that making a workspace needs. The working directory is
the project's root, which is what lets a command reach the checkouts beside the
one it is making by relative path.

**And one name it is told about ephor.** A bound command may wrap `ephor
checkout` — a workspace made the ordinary way and a step of the site's own after
it — and a maker that summons the binding would otherwise summon itself for
ever. So the operation exports `EPHOR_CHECKOUT_MAKING`, naming the project and
branch it is making, and an operation that finds its own marker already there
makes the workspace with git rather than asking the command a second time. The
wrapper composes, which is what its author meant, and what ends the recursion is
a documented variable rather than a guess about who called.

**What *verified* means.** The directory is there, every repository the
project declares is in it — the same fold that answers whether any workspace is
whole ([§FS-004-quick-actions.7](FS-004-quick-actions.md#7-a-workspace-that-is-not-there-is-offered-the-checkout)) — and a repository of this project is in
it at all. The last clause is not a restatement of the middle one: where the
registry declares no forest for the project, there is nothing that *can* be
absent, so a bare directory answers *whole* by the fold alone. It is named a
workspace the command did not make instead, in the fold's own words — no
repository of this project is in it. A project declared only by rows it is told
to skip is **not** such a project: a row saying not to update a repository
still declares it, so the fold has something that *can* be absent and the
refusal names which — *ce, ee not on disk there* — rather than saying none is
there. This is one question rather than three, asked identically wherever a directory
that is there is judged: before the command is summoned, after it returns, and by
the dispatch that would otherwise resolve *checked out* from the directory. Two
of them calling a directory whole while the third refuses it is the same silence
one ask later. One the command did not make is named and
the checkout is refused rather than completed: ephor's git does not fill in a
tree it did not make, because the command owns what a workspace of this project
is, and a directory that is already there is never handed back to the command
either. A non-zero exit is the checkout not made, `75` among them — there is no
*parked* here, since a workspace either exists or does not ([§FS-006-project-interface.3](FS-006-project-interface.md#3-a-summons-environment-in-exit-code-and-answer-out)) — and the code is
said. Nothing is dispatched behind a checkout that was not made and no store is
put into a workspace that was not; where the directory is whole the store is
ephor's to add, on this path as on the other
([§FS-004-quick-actions.7.1](FS-004-quick-actions.md#71-a-workspace-that-is-there-is-still-owed-its-store)).

**Which directories that judgement is about.** Every branch workspace of the
project: the one a `branch` template minted and the one a matter already on a
branch resolves to are the same directory to whoever asks the filesystem, so
judging only the first would make the contract a quirk of matters nobody had cut
a branch for. And the project's **own checkout** is never among them — a project
that keeps one checkout at its root has no branch workspace to make
([§FS-004-quick-actions.7](FS-004-quick-actions.md#7-a-workspace-that-is-not-there-is-offered-the-checkout)), so that directory was never the command's to
make and a repository missing from it is not this contract's to refuse.

## 9. Offers: the project's actions

A manifest may offer actions: entries for the same menu configured actions
occupy, in the same shape, selected by the same `when` language recipes use,
and gated by the same capability requirements. Provenance orders the menu —
what ephor itself recognized first ([§FS-004-quick-actions.3](FS-004-quick-actions.md#3-quick-actions-come-first-and-configuration-adds-to-them)), then the
project's offers, then the person's own — and where two entries share an id,
the person's beats the project's beats the shipped one. The person's own rung
has scopes inside it: their site configuration, the organization a project's
registry row places it in, and that project, settled among themselves outward
in before the rung answers here
([§FS-005-dispatch.1](FS-005-dispatch.md#1-a-recipe-decides-which-items-deserve-work-and-what-to-ask-for)).
Nothing in the menu says which of the three an entry was written at — the rung
is what orders it, and where it was written is read in the files. An offer is invoked
by a person, runs as a summons ([§FS-006-project-interface.3](FS-006-project-interface.md#3-a-summons-environment-in-exit-code-and-answer-out)), and is refused with its reason where
its requirements do not hold ([§FS-004-quick-actions.2](FS-004-quick-actions.md#2-offered-only-where-it-would-work)). It takes the reader's
terminal while it runs, which is what lets an offer be a pager or an editor —
and an offer that needs none of that says so, and runs beneath the screen as a
job instead ([§FS-005-dispatch.17](FS-005-dispatch.md#17-a-move-that-needs-nobody-runs-beneath-the-screen)). An offer that is such a program and should
not take the terminal says `window` instead, and runs in a window of the
reader's own where one is bound — still something that takes a person, now
beside ephor rather than in its place ([§FS-005-dispatch.22](FS-005-dispatch.md#22-a-window-of-the-readers-own-where-one-is-bound)).

**An offer may name a workflow instead.** Where the runtime carries whole
workflows of its own — parameterized plans that lay down tasks of their own —
an entry naming one is the same entry, in the same menu, under the same
provenance, and what it answers that workflow's inputs with is written beside
the rest of it
([§FS-005-dispatch.19](FS-005-dispatch.md#19-a-workflow-the-runtime-offers-is-an-action-and-its-inputs-are-answered-here)).
The manifest is one of the three places such an entry may be written, for the
reason it holds the others: which of the runtime's workflows are worth offering
here, and about what, is the project's to say.

**Who does an action is the project's to default.** Work that needs judgment
goes to a hand ([§FS-005-dispatch.14](FS-005-dispatch.md#14-who-does-the-work-is-chosen-and-defaulted-per-project)), and `work.hands` maps an action's id to
the one that does it — `{ "default": "sonnet", "rebase": "luna:high",
"fix-gate": "gpt-5:high" }` — with `default` answering for every id the table
does not name. The id is the menu's own, so an offer, a configured action and
a recipe are all named the same way and a project learns no second vocabulary.
The table exists per project and at site level, because the alternative — one
hand for everything — is either the deep hand on every trivial replay or the
cheap one on the conflict that actually needed judgment, and that choice is
being made today anyway, silently, by whatever the runtime would pick.

**An entry may name an ordered list instead of one hand.** Every place this
table writes a hand — an action's id, `default`, the pin a recipe carries, and
`--hand` on the command line, which writes the same grammar the tables do —
takes either one name or an ordered list of them, and one name is the list
with a single member ([§FS-005-dispatch.14](FS-005-dispatch.md#14-who-does-the-work-is-chosen-and-defaulted-per-project)). In configuration a list is a JSON
array of the same names the scalar form takes, which is the only thing an
array of hands can mean here: the long form below is an *object* naming its
halves, so reading `["a", "b"]` as a pair spelled out positionally would let a
list of two alternates arrive as one hand nobody wrote, and it would do it
silently. On the command line a list is the names separated by commas, because
a flag that can be given twice would make the order depend on how the shell
was typed; an empty member is refused with what was written, since a trailing
comma is a typo far more often than it is a name.

**Permission is checked against every member, and a list is refused whole.**
Where a project narrows the roster, one unpermitted name in a list refuses the
whole list, that name is in the refusal, and no member of it is used — never
filtered down to the members that are permitted. It is the same argument this
section already makes about a narrowing that fails quietly, and it holds
harder here: a list is where a name can be dropped without the person noticing
they wrote it, and a policy that quietly used the second choice is
indistinguishable from a policy that was never asked. Which member finally
does the work is decided after this, from evidence rather than from policy,
and it may pass a permitted member over but may never reach past the list for
one that was refused ([§FS-005-dispatch.29](FS-005-dispatch.md#29-headroom-is-reported-to-ephor-and-vetoes-a-member-it-never-reorders)).

A hand is named `<hand-id>[:<effort>]`, both the roster's own words
([§FS-005-dispatch.14](FS-005-dispatch.md#14-who-does-the-work-is-chosen-and-defaulted-per-project)). The long form `{ "agent", "model", "effort" }` stays
legal for a pair the runtime's registry never enumerated — a proxy serving a
model it does not list — and is **accepted with a note, never refused**: ephor
cannot prove such a pair invalid, and refusing it would make ephor's
configuration a smaller world than the runtime's, which sends the person back
to configuring the runtime directly and defeats the table. A name the roster
does list is checked against it: an effort the hand does not declare is
refused with the ones it does, and a name carrying no effort is settled by
what the hand declares — completed, refused, or asked plainly
([§FS-005-dispatch.14](FS-005-dispatch.md#14-who-does-the-work-is-chosen-and-defaulted-per-project)).

The project's table is read before the site's, each narrow before broad: this
action's id, then `default`, then the site's the same way. That is the middle
of the seven steps [§FS-005-dispatch.14](FS-005-dispatch.md#14-who-does-the-work-is-chosen-and-defaulted-per-project) sets, and neither end moves — what the
reader picked for this dispatch alone still displaces every table, and what
nobody chose at all is still the runtime's to pick unasked.

**A project may narrow the roster.** `work.permitted_hands` lists the hands
that may be used on it at all, which is what a repository under a policy about
which models may see its code needs. A hand outside the list is refused with
that reason wherever it was named — the project's own table, the site's, the
pin an action carries, the reader's choice at the moment of asking — and never
silently dropped or silently replaced, because a policy that fails quietly is
indistinguishable from a typo and the person would learn which it was from the
other side. The check is against the name, not against the roster, so it holds
with no runtime bound too. A hand spelled out in full is refused under a
narrowing for the same reason a name outside it is: nothing in the list
authorized it. What a narrowing cannot bind is the runtime's own unasked pick,
so a project that narrows and names no `default` is told that much.

Absence is the ordinary case: with no table anywhere nobody is named and the
runtime picks exactly as it does now. With no runtime bound there is no roster
to name a hand from, so a configured hand resolves to nothing and says so in
the *workable* rung's own words ([§FS-006-project-interface.10](FS-006-project-interface.md#10-capability-rung-by-rung)) rather than failing the dispatch — the
ticket is written as it would have been, because who does the work is not what
makes a ticket ([§FS-005-dispatch.4](FS-005-dispatch.md#4-the-ledger-is-ephors-record-and-never-the-truth-about-the-work)).

## 10. Capability, rung by rung

What a project can do is resolved into a ladder, and every feature names
the rungs it needs: *observable* (a registry row and at least one source
answering) buys the watch; *placed* (the forest root on disk) buys actions
and update; *branch-addressable* (a workspace template) buys resolution of
matters to workspaces; *checkout-able* ([§FS-006-project-interface.8](FS-006-project-interface.md#8-the-checkout-contract)) buys work that edits;
*checkable* ([§FS-006-project-interface.5](FS-006-project-interface.md#5-checks-are-verbs-and-every-script-is-self-contained)) buys verification that means something; *gated* ([§FS-006-project-interface.6](FS-006-project-interface.md#6-the-gate-is-the-projects-in-three-verbs)) buys
failure dossiers and the restart; *tasks* ([§FS-006-project-interface.7](FS-006-project-interface.md#7-the-projects-own-tasks-are-read-where-they-live)) buys the project's
own tasks as matters — a `requires` naming either of its older spellings,
*ticketed* or *local-issues*, goes on meaning it;
*cleanable* (a clean verb bound, [§FS-017-clean.1](FS-017-clean.md#1-cleaning-is-a-verb-the-project-declares)) buys giving an idle
checkout's build output back;
*workable* (a bound runtime, [§FS-005-dispatch](FS-005-dispatch.md#fs-005-dispatch-what-ephor-watches-it-can-hand-to-an-agent-runtime)) buys the loop. A missing
rung degrades exactly the features that named it, with the reason stated
where the feature would have appeared — never an error, never silence
([§REQ-001-boundary.1](../requirements/REQ-001-boundary.md#1-the-anatomy)).

## 11. The interface is versioned

The manifest, the envelope, and the registry schema are published schemas,
embedded in the binary and printable on demand, so a project can validate
what it says without ephor present. They evolve by addition: an optional
field costs nothing, unknown fields are ignored, and any incompatible
change bumps the schema version, noted by the release that ships it. Nobody
has to remember to write that note: the release diffs the published schemas
since the previous tag and writes a compatibility notice for every field
removed or changed, the version marker among them ([§FS-002-release.1.4](FS-002-release.md#14-compatibility-notices-from-the-previous-tag-onwards)). The
schemas are the interface's stability surface — what a release may change is
answerable by diffing them, and the release is what diffs them.

That reach includes the selector language a project's own offers and a reader's
recipes share ([§FS-006-project-interface.9](FS-006-project-interface.md#9-offers-the-projects-actions)): **every field a selector may ask is in the published
schema**, `meta` among them ([§FS-005-dispatch.31.1](FS-005-dispatch.md#311-and-it-can-ask-what-the-matters-own-source-said-about-it)) — declared as an object of
scalar values, so a list or a nested map written where a value belongs is
refused offline and by name rather than becoming a selector that silently never
matches.

### 11.1 A registry the schema refuses is refused whole

A registry that does not match its schema is answered with **every violation
one schema pass sees**, not the first of them: one line per violation, each
naming the instance path it sits at and what that place owes, under a header
that counts them. A registry written by hand from the schema owes its missing
fields all at once, and an answer naming one of them turns N missing fields
into N edit-and-rerun rounds, each one another command and another read of the
file ([§GOAL-001-fewest-moves](../goals.md#goal-001-fewest-moves-the-most-frequent-response-is-the-cheapest-one)). The answer closes by naming
`config/workspaces.example.json` as a complete registry to start from, because
copying the shipped example and cutting it down answers every one of those
lines at once.

It is the same refusal, only whole: the error, its exit code and the shape of
`--json` stay what they were, and under `--json` the list is carried inside the
answer's existing `says` sentence rather than in a field of its own. Every
command that loads the registry — `validate`, `validate --schema-only`,
`refresh` and the rest — gives this one answer, because they all load it the
same way. What a registry owes *after* the schema passes — unique ids, a
project's type, its derived ids — is not part of this pass.

## 12. What the toolchain keeps in a checkout has a home, and a deprecated one

`.agents/` is, by convention, where an agent's *instructions* live, and agent
runtimes treat it that way — one of them mounts it read-only inside a checkout,
so a tool asked to maintain a file there cannot write it and is not always told
why. Tool configuration is not instructions and does not belong beside them.
Each such file therefore has a **home of its own**: the runtime settings overlay
a work root may carry and the file-size budget live under `.agent-grounds/`,
and the grounding configuration lives at the repository root, where it says at a
glance that the repository is a grund tree. `.agents/` is the **deprecated
former name** for all of them. These are conventions probed in the checkout
([§FS-006-project-interface.1](FS-006-project-interface.md#1-the-three-homes)) — well-known names a project carries for its own sake — never artifacts
ephor requires of it ([§REQ-001-boundary.3](../requirements/REQ-001-boundary.md#3-requirements-on-a-project-are-capabilities-never-artifacts)).

**One probe, one fixed order, and both names go on working.** Looking for one
of these files under a root is its home first and the deprecated `.agents/`
name second; the first that exists is the one read, and a root carrying neither
carries the file nowhere. Nothing is withdrawn: a root that has only the old
name goes on producing exactly what it produced before, because it is the same
file and only where it was found has changed. A root carrying **both** is
answered by the home and the deprecated one is ignored rather than merged — two
homes for one file is a tie, and reading both would make the answer depend on an
order nobody wrote down.

**Reading the deprecated name is said, and says nothing else.** It produces one
sentence, naming the file that was read and where it belongs now, and that
sentence is the whole of the consequence. It is news and not a fault: nothing is
refused, nothing a reader already had is taken away, and no exit code moves. A
deprecation that emptied a list or failed a command would punish a person for a
path that still works — and that it still works is the only reason to have kept
it.

**The judgement is made once, and reported wherever it matters.** The probe owns
where a root keeps these files and is the only thing that answers it; every
surface with something to say about the layout says the probe's own sentence
rather than forming a second opinion of its own. That is what lets `doctor`
report a project still on the deprecated name while judging nothing itself
([§FS-010-doctor.1](FS-010-doctor.md#1-it-reports-what-is-already-judged-and-judges-nothing-itself)).

**ephor reads both names and writes neither.** It creates no tool configuration
in a checkout, moves none, and rewrites none: watching a project costs the
project nothing ([§GOAL-005-costless](../goals.md#goal-005-costless-watching-costs-the-watched-nothing)), and where a file of the project's own
lives is the project's to change.
