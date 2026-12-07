# FS-001-forge-interface: ephor reaches every forge and issue tracker through one provider interface

ephor aggregates work from the places people work and talk: places that host
code review, places that track issues, and the other places people talk —
mail, chat ([§GRUND-001-overseer.1](../grund.md#1-the-problem)). Which ones they are is a property of a
person's employer, not of ephor. No forge, tracker, messaging service, or
vendor CLI may therefore be named in ephor's core
([§REQ-001-boundary.5](../requirements/REQ-001-boundary.md#5-no-product-literal-outside-its-adapter)): every one of them is reached through a single interface
with a fixed capability set — closed, enumerated in [§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities),
and grown only by amending it — and an implementation is selected in site
configuration ([§REQ-001-boundary.2](../requirements/REQ-001-boundary.md#2-three-homes-one-resolution-order)), bound to one project or shared once across
the site ([§FS-001-forge-interface.9](FS-001-forge-interface.md#9-a-source-is-bound-to-one-project-or-to-the-site-and-every-move-goes-back-to-the-source)).

## 1. Capabilities

An implementation answers some or all of the following; it declares which, and
ephor degrades to what is answered rather than failing.

- **Pull requests by role** — the ones the user authored, and the ones they are
  on as a reviewer. Each carries a stable id, title, url, state, head branch,
  last-updated time, and the reasons it is theirs. A reason is one of: they
  opened it, they are engaged in a thread on it, they are cited in it, a review
  was asked of them, or it is assigned to them. Being *asked* and being
  *engaged* are not the same thing, and the quiet one is the one that matters:
  a review request nobody has answered leaves no trace in the conversation, so
  an implementation that reports only the pull requests the user has already
  spoken in reports the ones they have handled and drops the ones they have
  not. Where a forge can be searched as a whole, an implementation reports the
  user's pull requests wherever they live rather than only in a configured set
  of repositories, on the same terms as issues below. State is reported
  whatever it is, closed and merged included: a question asked of the user does
  not stop being asked when the branch lands.
- **Own review** — on a pull request the user is on as a reviewer, the review
  *they* gave: approved, changes requested, or reviewed with no verdict either
  way. Nothing else reported here implies it. A reviewer list says who was
  asked, a conversation says who spoke, and neither says who answered: an
  approval leaves no message behind, and a reviewer who commented at length has
  still not approved — so a reviewing row that shows only `open` cannot tell a
  change the reader has dealt with from one they have not, which is the same
  gap the reasons above exist to close, seen from the other side. Absent where
  the user has not reviewed, and absent for their own pull requests, since an
  author does not review their own change. A verdict this vocabulary has no
  word for — an approval the forge dismissed, a review still in draft — is
  reported as no review, which is what it means to the reader. What a verdict
  *retires* is policy's
  ([§FS-001-forge-interface.3](FS-001-forge-interface.md#3-policy-lives-above-the-interface-never-in-an-implementation)): an
  implementation says what the user did, never what is left of it. It is what a
  reviewing row leads with, except where a review is being asked for again —
  a re-request is the forge saying the old verdict is no longer the answer.
- **Conversation** — a PR's threads as ordered messages (author, text, time),
  each with its reactions, and enough identity for a reaction to be posted back
  to it. A message the forge tracks as a task carries that too: its state, and
  enough identity to transition it.

  A message also carries the **files on it**, where the implementation reports
  them, as metadata and never as contents: `attachments`, one entry per file,
  each with its `name` and, where the forge knows them, its `media_type`, its
  `size` in bytes, and an `id` of the implementation's own. ephor never reads
  the id. If a later move ever asks for that file, ephor hands the id back
  verbatim, as it does the identity a reaction is posted with. A name is
  required, and the rest are optional: a mail part or a chat upload does not
  always say its type or size, and a source that could never hand a file back
  has no id to give. Keys an entry carries beyond these are ignored, as they are
  everywhere in an answer, and an entry with no name or with a size that is not
  a count of bytes is a malformed answer, refused like any other malformed field
  ([§FS-001-forge-interface.6](FS-001-forge-interface.md#6-a-source-that-did-not-answer-says-so-and-says-which-kind-of-not)).
  A message with no list is a message the implementation did not report files
  on. That is different from `[]`, which says it looked and found none: this is
  the rule an issue's dependency list follows below, and a source that knows
  nothing of files omits the list and reads exactly as it did before files were
  reported ([§REQ-001-boundary.1](../requirements/REQ-001-boundary.md#1-the-anatomy)).
  ephor fetches no file. A refresh asks for none
  ([§FS-001-forge-interface.8](FS-001-forge-interface.md#8-a-refresh-is-asked-in-the-cheapest-form-the-forge-offers)), and no file's contents reach a reading
  or a dossier
  ([§FS-005-dispatch.2](FS-005-dispatch.md#2-the-ticket-carries-what-ephor-knows-not-a-link-to-it)).
- **Reactions** — post a reaction on a message, where the implementation
  supports writing; read-only implementations say so and their messages are
  display-only.
- **Tasks** — resolve a task the forge tracks on a message. Forges spell it
  differently — a checklist item, a blocker comment, a review task — but they
  agree on the shape: a message that is done or not done, and a person who
  says which. An implementation that can only read task state declares no
  tasks capability; its tasks still render with their state, since knowing a
  box is unticked is most of the value even where ephor cannot tick it.
- **Replies** — send a reply to a thread, given the descriptor the
  implementation put on that thread, handed back verbatim. The descriptor says
  where the reply goes; this capability says the implementation can send it,
  and a reply is sent only where both hold. Without it, a conversation is read
  here and answered where it lives, and a drafted answer is text to copy
  ([§FS-005-dispatch.13](FS-005-dispatch.md#13-a-communication-is-work-too-and-its-answer-comes-back-as-a-proposal)).
- **Reply reconciliation** — optional `reply_reconciliation`, default false,
  alongside the replies capability. Declaring it promises durable lookup of
  prior operations before checking descriptor freshness. The same descriptor
  and exact prepared payload recover one operation; a known earlier acceptance
  answers `accepted` without another delivery, and changed payload on a used
  descriptor refuses. An operation whose delivery is unresolved never answers
  `refused`. A refused operation does not make its descriptor used: nothing
  was delivered, so other words at that descriptor are not a changed payload
  on a used descriptor, and a request repeated there is judged again
  ([§FS-005-dispatch.13.3](FS-005-dispatch.md#133-a-send-the-carrier-refused-is-ended-not-held)). Only the forge interprets its opaque descriptor. A declaring forge's
  acceptance means known remote acceptance, rather than merely queueing. A
  queue-only carrier cannot make this declaration. This lets ephor recover a
  saved uncertain send ([§FS-005-dispatch.13](FS-005-dispatch.md#13-a-communication-is-work-too-and-its-answer-comes-back-as-a-proposal)); it does not promise exactly-once
  delivery by ephor or introduce an automatic retry loop.
- **Settle** — put a conversation away at the network it came from, given the
  conversation's `id` as the implementation reported it under **Messages by
  reason**. What that means there is the implementation's: a mail thread
  archived, a chat marked done. It is asked only by the reader's own move on
  that conversation, never because something was read, marked done or
  answered. The network's acceptance is the whole answer, and settling one
  already settled is success. It changes nothing the implementation reports
  about the messages, and ephor never reads a settled state back as its own
  done or answered
  ([§FS-001-forge-interface.3](FS-001-forge-interface.md#3-policy-lives-above-the-interface-never-in-an-implementation)).
  An implementation declares it only while a later message in a settled
  conversation still reaches Messages by reason, so that the matter comes
  back and says why
  ([§FS-007-matters.5](FS-007-matters.md#5-an-event-moves-state-and-resurfacing-names-its-reason)).
  Where its venue keeps a settled conversation out of the view it reads, it
  reads that view too, or it does not declare the capability. Ephor cannot
  check this from its side, and a message that lands nowhere is the silent drop
  [§GOAL-003-nothing-lost](../goals.md#goal-003-nothing-lost-the-watch-is-trusted-enough-to-retire-the-sweep)
  forbids. A name a source declares that this set does not have, such as
  `archive`, offers nothing.
- **Gate status** — the job counts (passed, failed, running) for a pull
  request or for a watched branch (**Branch gate**, below), per repository the
  gate covers, since one change may gate across
  several repositories at once; and, where the forge reaches a verdict of its
  own, whether the gate blocks the merge and the reasons it gives for that.
  Counts alone cannot say it: a gate whose jobs are all green may still be
  blocked on an approval, on a downstream repository, or on jobs it has not
  started, and a row showing only what passed reads as finished work.
- **Failures** — for a pull request or a watched branch whose gate is red, what
  actually failed:
  each failure as the job that produced it, a link to its log, and the error
  text itself where the forge can extract it. Asked on demand rather than
  during a refresh — it is the expensive question, and nobody asks it of a
  green gate.
- **Restart** — run a pull request's or a watched branch's gate again, at a
  stated scope: everything
  it covers, or only what is not green
  ([§FS-004-quick-actions.9](FS-004-quick-actions.md#9-a-gate-is-offered-the-restart-in-two-shapes)).
  The one capability here that spends somebody else's machines, which is why
  the scope is the caller's word and never the implementation's guess: the
  cheap ask and the expensive one are different asks and a forge that widened
  the first into the second would be answering a question nobody put. It
  answers what it actually asked for — how many jobs where it counts them, its
  own sentence where it does not, and what it could not restart — because a
  gate is minutes away from saying anything itself, and a restart that reported
  only *done* is indistinguishable from one that found nothing to do. Not
  counting is an ordinary answer and not a broken one: a whole-gate start is
  accepted and executed elsewhere, and how much it scheduled is knowable only
  from the gate. What must not happen is that answer arriving as *nothing*. An
  implementation whose forge cannot re-run a check does not declare it, and
  ephor offers nothing rather than a key that fails.
- **Closure** — whether one issue or pull request is over, and what is still
  open about it, asked by number at the moment it matters rather than read from
  a refresh
  ([§FS-005-dispatch.36.1](FS-005-dispatch.md#361-it-is-allowed-only-where-the-forge-says-the-matter-is-over-and-nothing-is-open-from-its-branches)).
  For an issue: its state and when it closed, and every pull request the forge
  links as closing it, open, merged or closed, each with its state, when it
  merged, its head branch and the owner of the head. For a pull request: whether
  it merged or closed. And for each head branch it is asked about, the pull
  requests still open from a branch of that name, whoever owns the repository
  it was pushed to, so a fork's head counts. **Every list says whether it is
  complete**: a list the forge cut short is reported as cut short and never as
  everything, and an answer that came back with errors is a failure carrying
  the forge's own words, never a partial answer read as a whole one. It writes
  nothing. An implementation that cannot answer it does not declare it, and
  retiring is refused for its items in a sentence of its own rather than
  guessed at.
- **Branch gate** — the gate of a branch a source is told to watch, the
  periodic build that belongs to no change of its own. It is declared on its
  own, as `branch_gate`, for the reason **Own review** is kept apart from pull
  requests: it is a second question of the forge. A pull request's gate says
  how a change is doing, and a branch's says whether the branch itself is red,
  which no question about pull requests can reach: a source that asks only
  about changes reads a red default branch as nothing, and that is the sweep
  [§GOAL-003-nothing-lost](../goals.md#goal-003-nothing-lost-the-watch-is-trusted-enough-to-retire-the-sweep)
  wants retired run by hand again. A source names the branches; for each
  repository it watches and each branch it names, the implementation reports
  one gate.

  That gate is **the newest verdict of each workflow** that ran on the branch,
  and red while any of them is red. Judging the branch by its single newest run
  instead hides a red: one push starts several workflows, and the one that
  finishes last says nothing about the others. A workflow is named by the
  forge's stable identity for it, never by its display name, since two may
  share a name and a name may change. *Newest* is by the run's own order, its
  number or when it was created, and never by when it last changed: an old red
  run rerun until it goes green must not clear a newer red one. A run still
  going, or one that ended without a verdict (cancelled, skipped), is passed
  over, so the verdict before it stands: it neither raises the branch nor
  clears it. Which of the forge's own words are red, green or no verdict is the
  implementation's, since only it knows that vocabulary.

  Only runs **the branch itself made** count. A forge may list a run under the
  branch's name because that is the name of its head branch: a pull request
  opened from a fork's own `main`, or a run that pull request then triggered.
  Each of those is somebody else's change, and a stranger's red pull request
  must not turn the watched `main` red. So a run counts only where its head is
  in the watched repository and no pull request's event started it. A
  scheduled run on the branch counts like a pushed one, because it ran there,
  and a nightly that goes red is what the watch is for.

  Each red workflow is reported by its name and by the run that reached its
  verdict, so the row can say which workflow is red and a move on it can name
  that run. Whether the branch then needs the reader is policy's
  ([§FS-001-forge-interface.3](FS-001-forge-interface.md#3-policy-lives-above-the-interface-never-in-an-implementation)), and what the question costs is bounded
  by [§FS-001-forge-interface.8.4](FS-001-forge-interface.md#84-a-watched-branch-is-one-listing-and-a-red-one-a-listing-more).
- **Pull requests by head** — the part of what **Pull requests by role**
  reports whose head branch is one the request names: the same pull requests
  for the same reasons, with the same embedded threads, gate and review, and
  the same rule that a list cut short is a failure. It is declared on its own,
  as `pull_requests_by_head`, beside `pull_requests`, because it is what lets a
  refresh ask about one branch for the cost of that branch rather than of the
  reader's whole workload ([§FS-001-forge-interface.8](FS-001-forge-interface.md#8-a-refresh-is-asked-in-the-cheapest-form-the-forge-offers),
  [§FS-011-command-line.9.2.1](FS-011-command-line.md#921-a-refresh-narrowed-to-one-branchs-pull-requests)). An implementation that cannot filter by head
  does not declare it, and is then never asked by head.
- **Issues by role** — the ones the user opened, and the ones they are engaged
  in without having opened them. Each is a ticket by key, with title, url,
  state as the forge spells it, last-updated time, and its comments in the same
  message shape as a PR conversation. Where a forge can be searched as a whole,
  an implementation reports the user's issues wherever they live rather than
  only in a configured set of repositories: an issue filed against someone
  else's project is theirs to follow just as much as one on their own. State is
  reported whatever it is, closed included — an issue's closing is often the
  activity worth seeing. Each also reports **whether anyone has taken it**,
  where the forge tracks that: an issue nobody has picked up is the plainest
  case of work with no owner, and it is a fact only the forge holds — a
  conversation cannot say it, and an issue filed and never answered looks
  exactly like one that is finished
  ([§FS-003-feed-categories.4](FS-003-feed-categories.md#4-a-conversation-is-answered-in-whatever-form-the-forge-recorded-it)).
  An implementation with no notion of assignment omits it, and nothing it
  reports is ever counted as unclaimed. Each issue also carries the issues it
  is **blocked by**, where the forge has first-class issue dependencies: the
  dependency's key, title, url, and state as the forge spells it. Closed
  dependencies remain in that list as history; policy, not the implementation,
  decides whether any of them still prevents work. An implementation with no
  notion of issue dependencies omits the list, which is different from claiming
  that the issue has none.

  Where a source is configured to **follow a label**, an implementation also
  reports the open issues carrying it, whoever is in them. A label is the
  project's own word for what an issue is — a priority, a class of work — and
  on a project the reader answers for, an issue so labelled is theirs to
  follow whether or not they have ever spoken in it; the searches by role
  cannot reach it, since being nobody in an issue is precisely what they
  filter out. Each such issue is reported under the role the reader actually
  holds on it — author where they opened it, participant otherwise — so it
  lands where its kind lands
  ([§FS-003-feed-categories.1](FS-003-feed-categories.md#1-the-categories)). Only what is open is asked
  for: following a label is following work, and a search that took the closed
  too would spend its bound on history rather than on the queue.

  A source may also opt in to **follow every open issue in its repositories**
  with `open: true`, whoever opened it and whatever its labels, including none.
  Each is reported under the reader's actual role: author if they opened it,
  participant otherwise. This question asks only for open issues; it does not
  replace enabled authored or participating questions, which also reach closed
  issues. `open` defaults to false, and omitting it or setting it to false
  preserves the existing questions and their defaults. It counts as a question
  when both role switches are off and no labels are named.

  Open mode requires nonempty `repos` and clearly refuses an empty list rather
  than searching the whole forge. This restriction applies only to open mode:
  existing role and label configurations may still search without repositories.
  All named repositories are combined in one GraphQL search question, never
  one request per repository. It carries the same `updated_within_days` bound
  as every other issue question: default 30 days, zero unbounded. Following
  every open issue regardless of age therefore requires
  `updated_within_days: 0`; with a nonzero window, older activity is outside the
  question. No existing default changes.

  Each enabled issue question — authored, participating, every label being
  followed, and the combined open-repository question — is an answer in its own
  right. A question that comes back as full
  as its configured limit has not answered
  ([§FS-001-forge-interface.6](FS-001-forge-interface.md#6-a-source-that-did-not-answer-says-so-and-says-which-kind-of-not)):
  it may have delivered only a prefix nobody can size. The implementation
  therefore fails the source rather than showing that unknown fraction as the
  whole answer. Its diagnosis names the question and the limit it reached,
  says that matching work may remain, and tells the reader how to obtain a
  complete answer. For the open question, completeness is checked before
  deduplication, label selection, or role classification, against the combined
  answer over all named repositories. Saturation fails even when nodes overlap
  or only a few carry followed labels, and even if the forge reports no further
  page. Its remedies are to raise `limit`, narrow `repos`, shorten the update
  window, or disable `open` and follow narrower `labels`. Narrowing labels
  alone cannot narrow an enabled open question. Questions whose complete
  answers return fewer results than their limit do not fail; paging and forge
  error handling continue to apply.
- **Notices** — what the forge itself says is directed at the user: one entry
  per thing it decided to tell them, carrying the reason it gives, the subject
  it concerns, when it arrived, and whether the forge considers it read. This
  is the completeness capability, and the only one whose job is to be
  exhaustive rather than exact. Every other capability answers a question ephor
  composed, and so can only return what ephor knew to ask about: the
  repositories it was configured with, the roles it thought to search, the
  kinds of thing it models. A forge that keeps a notification list of its own —
  GitHub's notifications, GitLab's todos — has already made that judgement
  across everything it hosts, including the kinds ephor has no capability for
  at all. Without it, [§FS-001-forge-interface.6](FS-001-forge-interface.md#6-a-source-that-did-not-answer-says-so-and-says-which-kind-of-not)
  is a promise ephor cannot keep: an empty feed would mean "nothing is waiting
  in what I was told to look at", which is a different and much weaker claim
  than the one an empty feed makes.

  A notice about something another capability already reported is the same work
  seen twice, not two pieces of work; reconciling them is policy's job, under
  [§FS-001-forge-interface.3](FS-001-forge-interface.md#3-policy-lives-above-the-interface-never-in-an-implementation) and
  [§FS-003-feed-categories.5](FS-003-feed-categories.md#5-one-subject-is-one-row-however-many-sources-reported-it).
- **Messages by reason** — the conversations addressed to the user in the
  other places people talk, each one whole: a stable id, title, url, when it
  last moved, the room it is in unless it is a direct conversation, the reasons
  it is the user's in the vocabulary pull requests use, and its threads in the
  shape **Conversation** gives a pull request's, each thread carrying its own
  reply descriptor. Whole is the point of the row. A title and a reason are
  what a notice already carries, and a conversation that arrives without its
  words can be neither judged nor answered: whether it waits on the reader is
  read off the messages, and so is what it refers to. Both are ephor's to work
  out, never the implementation's to say
  ([§FS-001-forge-interface.3](FS-001-forge-interface.md#3-policy-lives-above-the-interface-never-in-an-implementation)) — what it says about each message is who wrote
  it and whether that was the user, since only it knows how its venue names
  people. Which files are on a message is its call too, for the same reason: a
  logo drawn into a mail's signature is part of how the mail looks rather than
  something sent, and only the implementation can tell the two apart. The id is
  stable across refreshes, because it is the row's key and
  the key the reader's unread state is kept under.

## 2. Two transports, one interface

An implementation is reached either **in process**, as Rust implementing the
interface, or **out of process**, as an executable ephor runs. The two are the
same interface: the capability set of [§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities) defines a set of data types, the
in-process form passes them directly and the out-of-process form passes their
JSON serialization, and both are produced from one definition so they cannot
drift. Which transport an implementation uses is invisible above the interface —
the policy that turns forge data into feed items runs identically over both.

Out of process is the low-ceremony path and needs no Rust: an executable named
for the forge, resolved on `PATH`, answering a fixed set of subcommands with
JSON on stdout and receiving its configuration on stdin. A shell script with
`jq` is a complete implementation. In process is for implementations that want
Rust's typing; because Rust has no stable plugin ABI, an in-process
implementation outside this repository means depending on ephor as a library
and building a binary that registers it — not a dynamically loaded object.

Out of process, **Branch gate** is the optional `branch-gates` subcommand. It is
handed the request with the source's configuration as written, the branches it
names included, and answers one entry per repository and branch. It is run only
for an implementation whose `capabilities` declared `branch_gate`; one that did
not is never asked it, and is never handed a branch. Where it did, `failures`
and `restart` may name a watched branch in place of a pull request: the request
carries `branch`, and the red runs the entry reported as `runs`, where it would
otherwise carry `number`. An implementation that declares nothing new is asked
exactly what it was asked before
([§REQ-001-boundary.1](../requirements/REQ-001-boundary.md#1-the-anatomy)).

**Pull requests by head** is the `pull-requests` subcommand with one more
request field, `head`, a string naming a head branch. It gets a name of its own
because `branch` already means a watched branch in `failures` and `restart`.
ephor sends `head` only on `pull-requests`, and only to a block whose
`capabilities` declared `pull_requests_by_head`; a block that did not is never
handed it, and a request without `head` asks what it always asked. In an answer
asked by head, every pull request must name its `branch`, and that branch must
be `head`: a pull request with no `branch`, or on any other head, fails the
whole answer as a malformed field does, and nothing from it is stored. That is
what keeps a forge that ignores the field from passing its whole listing off as
one branch's ([§FS-001-forge-interface.6.1.1](FS-001-forge-interface.md#611-one-heads-pull-requests-are-a-history-of-their-own)).
`assets/ephor-forge.schema.json` publishes the capability and the field.

For the executable transport, a source's `command`, when supplied, is one
literal executable name or path. It is neither a shell command nor an argv
array: ephor appends the protocol subcommand as one argument, without splitting
or evaluating the string. An executable path containing spaces works by the
same rule. Fixed arguments belong in a wrapper executable that forwards its
arguments, for example `exec gateway forge "$@"`.

Only an **absent** `command` selects `ephor-forge-<name>` on `PATH`. A present
array, object, number, boolean or null is refused during source construction,
before any capability probe or other forge invocation. The diagnostic names
the source and its `command` field; an unsupported explicit binding must never
be dropped in favour of convention
([§REQ-001-boundary.2](../requirements/REQ-001-boundary.md#2-three-homes-one-resolution-order)).
If an explicit string cannot be reached as the literal executable it names,
the failure identifies the source's `command` and explains that inline
arguments are unsupported and a wrapper supplies fixed arguments. A string
such as `"gateway forge"` does not run `gateway` with guessed arguments, and
does not select the conventional executable. That remedy is for
the string alone: a command that was reached - it started, then exited
non-zero, outlived its timeout, or answered something that is not JSON -
fails as itself. Its failure still names the source and its `command` field,
as `source '<name>' field 'command': <reason>`, and keeps the command's own
reason (its diagnostic line, the timeout), but says nothing about how
`command` is spelled, because the string named an executable that ran. This is an explicit source
failure ([§FS-001-forge-interface.6](FS-001-forge-interface.md#6-a-source-that-did-not-answer-says-so-and-says-which-kind-of-not)), not an empty answer. The binding rule applies
equally to project and site sources and to their fetches, health probes and
source-directed actions
([§FS-001-forge-interface.9](FS-001-forge-interface.md#9-a-source-is-bound-to-one-project-or-to-the-site-and-every-move-goes-back-to-the-source)).

Both transports expose the same default-false `reply_reconciliation`
declaration and typed reply outcome. Out of process, `{"status":"accepted"}`
reports known acceptance, `{"status":"unknown","note":"…"}` reports an
explicitly unresolved outcome, and `{"status":"refused","note":"…"}` reports
definite non-delivery; each note is shown to the person. A refusal's note is
required and is a string, and any carrier may answer `refused`, whether or not
it declares reconciliation. Legacy `{}` continues to mean success. Explicit
unknown is held even when reconciliation is declared; a timeout or interrupted
call is eligible for saved replay only under the declaration and binding checks
of [§FS-005-dispatch.13](FS-005-dispatch.md#13-a-communication-is-work-too-and-its-answer-comes-back-as-a-proposal). A refusal ends the send instead
([§FS-005-dispatch.13.3](FS-005-dispatch.md#133-a-send-the-carrier-refused-is-ended-not-held)), and a nonzero exit, a timeout or a malformed answer is
never a refusal. The in-process outcome expresses these same cases, and native
carriers receive the same durable-send guard without claiming reconciliation. `assets/ephor-forge.schema.json` publishes the capability and
outcome. The request remains `target` and `text` with existing source context;
no new operation field is required, and descriptors are handed back verbatim.

## 3. Policy lives above the interface, never in an implementation

An implementation answers questions about a forge. It does not decide what the
answers mean. Whether a citation was answered, whether an item needs a
response, whether a watched branch does (it does while its gate is red, and
stops on the first refresh that finds it green), which reported reason puts the
user on which side of a pull request,
which of two reports of the same subject the reader sees, how threads and gate
counts roll up, how items match registry branches, and what counts as unread
are ephor's, applied identically to every implementation — so the feed stays
coherent across forges, and an implementation stays small enough to be a shell
script.

## 4. Site-specific implementations ship separately

An implementation for a private forge — such as one reaching an internal
Bitbucket Server, Jira, and Buildbot through a vendor CLI — lives outside the
default build and is neither a build-time nor a run-time dependency of it. Its
vendor CLI name, host names, project keys, and repository names are
configuration it reads, never identifiers in ephor's source.

## 5. No site-specific data in the repository

The registry and feed configuration a person runs ephor with is their own: it
names their employer's repositories, hosts, and accounts. The repository
carries example configuration only, and a published artifact must contain
nothing else.

*Not satisfied today* — see
[§RM-001-forge-interface](../roadmap.md#rm-001-forge-interface-put-every-forge-behind-the-interface).

## 6. A source that did not answer says so, and says which kind of not

ephor's whole purpose is to be believed when it says there is nothing to do.
An empty section therefore has to mean "nothing is waiting", never "this
source could not be read" — the two are indistinguishable on screen, and the
second one silently costs exactly the work the reader opened ephor to find.

So a provider that cannot deliver **fails explicitly**, and never substitutes
an empty or partial answer for a failure:

1. **No silent degradation, in either transport.** An implementation that
   cannot complete an answer — a fetch that failed, output it cannot parse, a
   shape it does not recognise — reports the failure. Returning the part it
   managed is not allowed where the missing part changes meaning: a pull
   request whose conversation was dropped reads as one that needs no reply. An
   implementation that answers from a record something else keeps — a spool,
   a cache, a mirror — answers completely only while it can show current
   observation of the venue. A confirmed quiet counts: a venue observed to
   have nothing new is answered, and the answer is empty. A running process
   does not count, and neither does the age of the newest message — a keeper
   still running may have stopped hearing, and a quiet room and a deaf
   listener leave the same record. Otherwise it fails rather than answers. How
   it shows current observation is its own configuration; ephor reads no field
   and no bound for it.
2. **A failed capability probe is a failure, not an empty declaration.** [§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)
   lets an implementation decline a capability, and ephor degrades to what is
   declared. That applies to an implementation that *answered*; one that could
   not be asked has declared nothing, and is reported as broken rather than as
   a forge that does very little.
3. **Failures are visible without being looked for.** Every failed provider is
   named — with its project — on stderr and in the interactive header, and a
   run that lost any provider exits non-zero. A partial refresh reported as
   success is how a source stays dark indefinitely: whatever runs the refresh
   on a timer sees exit 0 and no one is told.
4. **An unreachable destination is its own condition.** A host that could not
   be reached at all — DNS, refused connection, no route, a VPN that is down —
   is reported as unreachable rather than as a generic failure. It asks
   nothing of the reader but a working network, where every other failure asks
   them to go and change something, and the distinction also says whether the
   items still on screen are last-good values waiting out an outage.
5. **Last-good items are labelled, never passed off as current.** Keeping the
   previous answer when a provider fails is right — one flaky source must not
   blank the feed — but those items are marked stale wherever they appear, and
   the provider that failed is reported alongside them.
6. **What is quoted is the diagnosis, not the narration.** An out-of-process
   implementation writes its diagnostics to stderr, and the tools it wraps
   narrate their progress there too — "Requesting …", "Waiting for …". ephor
   reports one line of that stream, so taking the first line by position
   reports the narration and drops the error underneath it: a message that
   says only that something was attempted, and that no reader can act on.
   The line reported is the one that reads as a diagnosis.

   The command named alongside that diagnosis is a concise identity: the
   executable and the operation that distinguishes it, such as `gh api
   graphql` or `ephor-forge-acme failures`. Its invocation payload is not its
   name: query documents, filters, option values, request bodies and other
   supplied data are omitted, including when they occur early in the argument
   list. The same rule applies to spawn, wait, timeout, unsuccessful exit and
   invalid-output errors, for either transport and every provider. Keeping the
   command short must not cut away the underlying diagnosis or the failure
   information. Stored errors obey the same rule, so a cached reading and its
   JSON representation cannot repeat the invocation payload. Project and
   provider attribution, last-good items and their stale labels remain as
   above; concision changes neither failure classification nor exit policy.

### 6.1 Every contribution to one provider answer counts

Repeating a provider name in a project's `providers` or the site's `sources`
is allowed. Each configured block is asked, and every answer contributes to
the existing provider slot, regardless of completion order. Disjoint subjects
are all retained; overlapping reports become one subject with their combined
reasons under [§FS-003-feed-categories.5](FS-003-feed-categories.md#5-one-subject-is-one-row-however-many-sources-reported-it).
Site answers are combined before attribution, so each subject reaches its
proper project or the unattributed bucket. Several discovered task stores of
one kind obey the same contribution rule.

Completeness and last-good are judged per **history**: one source's answer to
one capability. A forge reached out of process has a history for each fetch
capability it declared at its last successful `capabilities` probe —
`pull-requests`, `branch-gates`, `issues`, `notices`, `messages`, the
subcommands of [§FS-001-forge-interface.2](FS-001-forge-interface.md#2-two-transports-one-interface) —
and a source with nothing finer to ask has a single history, its whole answer:
a native provider, a task store, and a forge whose declaration has never been
read. Every block of a source that declares a capability contributes to that
capability's history, and a block that does not declare it is not asked for it.

A successful declaration is kept even when the following data call fails.
Repeated blocks keep their last successful declarations separately, and their
union determines which histories are required; a failed probe changes no
successful declaration. A block whose declaration has never been read cannot
borrow a retained whole answer as proof that it answered. An older cache's
source-wide histories cannot prove any block's declaration either. While any
block has no proven declaration, retain the known source-wide requirements
alongside its unknown whole requirement. Once every block has a proven
declaration, their union alone determines the required histories.
A newly declared capability without a complete answer
remains unanswered. A removed capability stops being a freshness requirement,
without deleting retained reports of a history the run did not ask. A retained
whole history keeps its reports and metadata when the source is first asked by
capability; its opaque reports are not assigned capabilities from their kinds.
The new capability histories begin unanswered until each is asked. A displayed
matter is stale if any history contributing a report of that subject is stale,
rather than merely because another history of the same source failed.

A history's combined answer is complete only if every contribution to it
answered. An empty success counts as an answer. A successful whole-source
probe declaring only non-fetch capabilities is an empty successful contribution,
not an unasked block: it replaces withdrawn reports and counts as success.
Any failed contribution makes
that history incomplete: every distinct failure diagnosis remains visible, and
a successful sibling cannot clear a failure. An incomplete answer retains the
history's previous complete answer as last-good, marks its items stale and its
failure explicit, and preserves its last-good time. A fresh successful subset
must not replace it or masquerade as a complete current answer. With no
previous data, failure is still explicit and no last-good items are invented.

Each history keeps two times. **`asked_at`** is when a refresh last asked it,
whether or not the answer was complete; **`answered_at`** is when it last
answered completely. A history that was never asked has neither, and is
recorded as never asked rather than as an empty answer: what it would have
reported is unknown, not absent.

What a refresh asks decides what it commits. A plain refresh, or one narrowed
to a source alone ([§FS-011-command-line.9.2](FS-011-command-line.md#92-a-refresh-narrowed-to-one-source-or-one-capability)),
asks every history of each source it asks and commits each such source
**whole**, as before: where any contribution of the source failed, every
history of that source keeps its last-good answer, is marked stale and failed,
and is still stamped asked. A refresh narrowed to one capability asks and
commits that one history: a complete answer replaces it, an empty one
included, and a failed or partial one keeps its last-good answer and marks it.
A history the run did not ask is not touched — its reports, its times, its
error and its stale mark stay as they were.

A refresh narrowed to one branch asks one head's pull requests, and that answer
is kept as a history of its own beside the declared ones
([§FS-001-forge-interface.6.1.1](FS-001-forge-interface.md#611-one-heads-pull-requests-are-a-history-of-their-own)): the completeness rule is applied at one more
grain, not relaxed.

Refresh outcome accounting counts contributions, not just provider names:
at least one answer and at least one failure is partial failure (exit 4),
including an empty answer; every attempted contribution failing is total
failure (exit 3). No failed contribution permits exit 0. The next complete
answer replaces last-good data and clears the history's error and stale state,
including when the complete answer is empty. Provider names, configuration
acceptance, binding and move resolution, and the forge protocol stay the same;
the cache's shape changes and an older cache is rebuilt
([the cache model](../architecture/AR-006-matters.md#4-the-cache-is-a-cache)).

#### 6.1.1 One head's pull requests are a history of their own

A refresh narrowed to one branch ([§FS-011-command-line.9.2.1](FS-011-command-line.md#921-a-refresh-narrowed-to-one-branchs-pull-requests)) asks a forge for
the pull requests whose head is that branch (**Pull requests by head**,
[§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)). Its answer is a **branch history**: one source's
`pull-requests` answer for one head. It is kept beside the source's declared
histories and never among them, one per head asked, and it has everything a
history has: its own completeness, its own `asked_at` and `answered_at`, its own
error and stale mark, and its own reports.

**What a branch refresh commits.** A complete answer replaces the branch
history, an empty one included; a failed or partial one keeps its last-good
answer and marks it stale and failed; either way it is stamped asked. It never
stamps, replaces or completes the source's declared `pull-requests` history,
and it touches no other history and no other head.

**When an answer was asked.** Besides its two times, a history keeps when the
run that gave its last complete answer **began asking**. That is the time
"newer" compares below, for the branch history and the declared
`pull-requests` history alike, because a refresh stamps its times only once its
whole fetch is over: a ten-minute refresh that read a branch at its start is
older than a branch refresh made in its middle, though it finished later. A
history written before this was kept is taken to have begun when it was asked.

**Which answer is shown.** The rule decides only the pull requests a branch
history **covers**: the ones the declared `pull-requests` history recorded on
its head, judged by the head the forge reported
([§FS-008-attribution.2.1](FS-008-attribution.md#21-a-matters-branch-is-one-it-names-never-one-its-conversation-quotes)), and the ones the branch answer reports. A branch
history **wins** when its last complete answer began after the declared
`pull-requests` history's did; a declared history that never answered counts
as the earliest, and a tie goes to the declared history. When a branch history
loses, none of it is shown. Over the winning branch histories:

1. a pull request one of them reports is shown from the newest that reports
   it, so the outcome does not depend on the order of the heads, even where a
   pull request's head moved between two of them;
2. a pull request they cover and none of them reports is gone: the newer
   complete answer for its head left it out, so a pull request that closed or
   left the branch is retired;
3. the declared history's report of a pull request decided by 1 or 2 is
   hidden, and every pull request no winning branch history covers is shown as
   the declared history reports it.

A shown branch report takes the declared `pull-requests` history's place among
its block's reports ([the merge order](../architecture/AR-008-pipeline.md#2-attribute-and-merge)), so the merge order, and each
matter's key and fingerprint, are what a whole refresh would give it. A row's
stale mark follows the report shown.

**What a branch history is not.** It is not a declared history, so nothing that
reads a source's declared histories sees it: not the project's age, the
staleness line or `status`'s refetch ([§FS-011-command-line.12](FS-011-command-line.md#12-a-feed-read-from-a-cache-past-its-ttl-says-so)), not the slot's
own `fetched_at` and `ok`, not the reconciliation of declared requirements
above, and not the rebase sweep's check that its data is current
([§FS-004-quick-actions.6.1](FS-004-quick-actions.md#61-the-same-replay-over-every-checkout-nobody-is-holding)). A branch refresh makes neither the project nor any
other branch read fresh, and is never taken as a current reading.

**Where a failed one says so.** The run reports a failed branch history as it
reports any failed contribution: on its output, in its exit code, and under
`--json` in its `answers` entry with `ok` false. Afterwards, until the branch
history answers completely again or is dropped, `feed` and the screen show its
error on the source's error line, named by its head ("fix/foo's pull requests:
<error>"), beside any error of the declared histories; it does not make the
source read failed or old.

**Read marks.** Pruning read marks (`mark-read --all`, [§FS-007-matters.5](FS-007-matters.md#5-an-event-moves-state-and-resurfacing-names-its-reason))
counts the reports a winning branch history hides as live. A pull request
hidden because a branch answer covered it is not gone from the declared
history that still reports it, so only a whole reading deletes its mark.

**How long one is kept.** A complete answer for the source's declared
`pull-requests` history drops every branch history of that source that began
before it began, since such a branch history can never win again. Every other
commit of the source carries its branch histories unchanged: a failed whole
answer, a refresh narrowed to another capability, and a site binding's write
alike. The branch histories are an added field of the cache, so no cache is
rebuilt for them: a cache without one reads as no branch asked.

### 6.2 Waiting on a provider needs nothing a sandbox may refuse

ephor runs where its reader's agents run, and those are often sandboxed: a
filter that refuses the socket calls (`sendto`, `sendmsg`) with `EPERM` while
leaving pipes, `write` and process control alone is an ordinary restricted
network policy. Every provider is a command ephor summons across a seam
([§REQ-001-boundary.1](../requirements/REQ-001-boundary.md#1-the-anatomy)), in either transport, so how ephor
waits on that command decides whether such a sandbox can read the feed at all.

Waiting for a provider's command to exit, or for its timeout to pass, therefore
asks the operating system about that child and nothing else: it installs no
process-wide signal handler and opens, sends on or writes no socket of its own.
A wait that cannot be completed is that provider's failure under
[§FS-001-forge-interface.6](FS-001-forge-interface.md#6-a-source-that-did-not-answer-says-so-and-says-which-kind-of-not), named with its
command as its sixth point says (`failed waiting for <command>: <cause>`), and a wait
that outlives the timeout keeps its own text (`timed out after <N>s:
<command>`). Neither ever ends the process. An abort instead of a reported
failure — a panic inside a signal handler cannot unwind — loses every other
provider's answer with it, and leaves whatever ran the refresh a signal where
it should have been handed a named source.

## 7. A fetch runs beneath the reading, never in front of it

Asking every source takes as long as the slowest of them, and that is not a
number ephor controls: an out-of-process forge reached over a VPN is allowed a
ceiling of its own ([§FS-001-forge-interface.2](FS-001-forge-interface.md#2-two-transports-one-interface)) precisely because the shared default is too short for
it. So the fetch is the slowest thing ephor does — minutes, where a source is
entitled to them — and the reader is doing something else while it runs:
scanning, opening a thread, marking work done.

An interactive refresh therefore runs **beneath** the interface. The screen
stays the reader's for the whole of it: every key still answers, and they may
read, act on a matter, and leave while sources are still being asked. A screen
frozen on a fetch is the failure [§FS-010-doctor.3](FS-010-doctor.md#3-two-passes-the-site-and-ephor-itself) names in the diagnostic — a
tool that shows nothing until it is finished is one a person kills half way
through and reports as hung — except that here they cannot kill it either,
since the key that would quit is the one not being read.

Three things follow:

1. **Answers land as they arrive.** A project whose sources have answered
   takes its place in the feed then, not when the last project is done. One
   slow forge otherwise holds back every fast one's news, and the reader waits
   on the worst source for all of them.
2. **A run in flight says so, and says where it has got to.** A screen that
   stays live is also a screen that looks finished, and a reader who cannot
   tell a running refresh from a completed one reads a half-filled feed as the
   whole answer — [§FS-001-forge-interface.6](FS-001-forge-interface.md#6-a-source-that-did-not-answer-says-so-and-says-which-kind-of-not)'s failure arriving by another road, an empty section that
   means "not asked yet". So the header names the run and its progress while
   it is in flight, and the reader is told what it lost when it ends. Where a
   screen collects every operation in one place ([§FS-005-dispatch.15](FS-005-dispatch.md#15-every-operation-is-visible-in-one-place)), the
   run appears there *additionally* — the header line stays where it is,
   because this point is about progress on the screen being read, and the
   reader entitled to it is the one who never visits the board.
3. **The reader's place is kept.** Rows arriving under a moving cursor must
   not change what the next key would act on: a selection follows the matter
   it was on rather than the position that matter happened to occupy.

None of this changes what a refresh costs the forge ([§GOAL-005-costless](../goals.md#goal-005-costless-watching-costs-the-watched-nothing)):
moving the waiting off the reader's screen is not licence to ask more sources
at once than were being asked before it.

### 7.1 A displayed snapshot older than the cache says so

A successful refresh in another process can leave an open interactive feed
showing an earlier snapshot. During its periodic local observation, the screen
checks only the known session projects' feed-cache files. When a valid cache
carries a later cache revision than the snapshot actually displayed — every
write of a project's cache bumps its revision, so a refresh that asked one
capability and left the project's age where it was still counts — the feed screen
visibly says **`Displayed feed outdated: <projects> — newer cache available;
press r to refresh`**, naming every affected project. The indication appears
without a keypress or another forge fetch; observation on the existing periodic
tick is sufficient (the regression allows six seconds for a two-second tick).

This describes the displayed snapshot, not a provider failure under
[§FS-001-forge-interface.6](FS-001-forge-interface.md#6-a-source-that-did-not-answer-says-so-and-says-which-kind-of-not)
or a refresh in progress. Observation does not change provider health or stale
fields, write caches, replace rows, move the selection, or change seen/done
state. The existing `r` action remains the remedy. The indication persists
while an affected snapshot is displayed, including across unrelated project
arrivals and other screen messages. It clears for a project only when an
existing load/absorption path brings that displayed snapshot up to the newer
cache; refreshing another project alone cannot clear it.

The comparison baseline belongs to the snapshot read, so a replacement between
that read and the first observation is still detected. Unchanged files cost
only inexpensive local metadata checks: no repeated parsing, session reload,
provider calls, recursive directory scan, or unconditional redraw. A changed
file may be read to establish that a newer valid cache exists. A missing,
unreadable, malformed or incompatible cache is not that evidence; it neither
crashes the screen nor erases last-good rows or an already established warning.
No CLI/JSON shape, provider interface or refresh scope changes for it; the
cache carries the revision it compares.

## 8. A refresh is asked in the cheapest form the forge offers

A forge meters what it will answer, and not evenly: the endpoint that searches
is usually the scarcest thing it has, metered per minute where the ordinary API
is metered per hour. A refresh that spends one search per role, per repository,
per project therefore scales its cost by three numbers the reader never chose,
and crosses that ceiling long before a registry looks large.

What crossing it does is [§FS-001-forge-interface.6](FS-001-forge-interface.md#6-a-source-that-did-not-answer-says-so-and-says-which-kind-of-not)'s failure arriving where [§FS-001-forge-interface.6](FS-001-forge-interface.md#6-a-source-that-did-not-answer-says-so-and-says-which-kind-of-not) cannot see it. The forge
does not refuse the refresh, it refuses the tail of it: the sources asked first
answer, the ones asked last come back refused, and which is which depends only
on the order the run happened to take. Every refused source does say so, and the
reader is still misled — the same watch reports a different set of projects each
run, for a reason that is nowhere in the feed and nothing to do with their work.
A watch that is quietly short is worse than one that is plainly down
([§GOAL-003-nothing-lost](../goals.md#goal-003-nothing-lost-the-watch-is-trusted-enough-to-retire-the-sweep)).

So the cost of a refresh is bounded by the question being asked, not by the
shape of the loop that asks it:

### 8.1 A role is not a request

Where a forge answers about several roles at once, it is asked once. The
reasons are still reported one by one
([§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)) — what collapses is the asking, never the answer. An
implementation that cannot recover the separate reasons from a combined answer
asks the separate questions instead: a reason is a claim about the reader's
involvement, and one that was not established is not reported.

Where an open-issue answer covers the source's followed-label questions under
the same repository and time bounds, those questions are answered from it:
the request contains one combined open search and no redundant label searches.
The open answer includes issues without a followed label too. Enabled authored
and participating questions remain in the batch because they also ask for
closed issues, which the open answer cannot cover. Overlapping results remain
one issue, with author taking precedence over participant.

### 8.2 The scarce meter is the last resort

Where the same question can be put to an endpoint the forge meters more
generously, it goes there. Two forms of one answer that differ only in which
meter they draw on are not a tradeoff, and spending the scarce one buys
nothing.

### 8.3 What is already in hand is not asked for again

A field that arrives with the answer is not re-fetched per result. The
per-result follow-up is where a refresh's cost stops being proportional to the
registry and starts being proportional to the reader's own work — the one
direction that punishes exactly the busiest reader.

For `github-issues`, overlapping search answers are deduplicated by repository
and issue number before comments are read, with author precedence unchanged.
Each distinct issue is hydrated at most once per fetch; the same number in two
repositories names two issues. Comment reads use GraphQL alias batches of at
most 20 distinct issues per request, filling each batch before starting the
next. They retain the last 30 comments and first 50 reactions per comment,
message order, identities, and the configured host. `comments: false` and
issues with no comments cause no comment requests. A failed comment read does
not remove its issue; successful sibling answers in a partial response are
retained. Failure must not trigger a series of per-issue fallback requests.

With `open`, `authored`, and `participating` enabled, `updated_within_days: 0`,
`limit: 1000`, and comments enabled, increasing closed history from 40 to 240
issues must add at most 0.25 forge calls per added issue on a warm refresh.
Both cold and warm refreshes retain every quiet open issue and its actual
conversation, yesterday's closed issue with somebody else's last word under
Recent, and the conversation of an old finished matter retained by open runtime
work. Saving calls must not change search questions, shared bounds, limits,
completeness checks, normalization, or visibility policy. No new opt-in setting
is required: batching changes the asking, not the facts or conversations read.

None of this licenses asking for more than is needed: the cheap form of a
question is still only asked because the answer is read.

### 8.4 A watched branch is one listing, and a red one a listing more

A watched branch ([§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)) costs one request per repository
and branch per refresh: one listing of the branch's newest runs, a hundred at
most, which carries every workflow's verdict at once. A red verdict costs one
request more, for the jobs under the run that reached it, which is where the
row's counts and its failed jobs come from. A green branch costs nothing beyond
its listing. Both are asked on the ordinary meter, never on search
([§FS-001-forge-interface.8.2](FS-001-forge-interface.md#82-the-scarce-meter-is-the-last-resort)), and in the form that is one request: a
convenience form that spends a second request naming the workflows, or a
third one on the run, is the same answer bought twice. They are asked no more
often than the source's `ttl_seconds` allows, and a source that names no branch
asks none of it.

## 9. A source is bound to one project or to the site, and every move goes back to the source

An implementation is bound in site configuration in one of two places
([§REQ-001-boundary.2](../requirements/REQ-001-boundary.md#2-three-homes-one-resolution-order)). Bound under one project, it is asked about that project,
and what it reports is that project's. Bound once for the site, it is asked
once per refresh, is told no project, and what it reports is placed by
attribution ([§FS-008-attribution](FS-008-attribution.md#fs-008-attribution-every-conversation-finds-its-project-or-says-that-it-could-not)) — which is what lets one source serve every
project a person has, a notification stream or a chat gateway, without being
told in advance where to look.

Each block bound here is one fetch contribution. Several blocks naming the
same provider are combined under [§FS-001-forge-interface.6.1](FS-001-forge-interface.md#61-every-contribution-to-one-provider-answer-counts);
binding scope does not make the provider name a unique invocation identity.

Every move back on a matter — a reply, a reaction, a ticked task, a settled
conversation, the failures under its gate, a restart — goes to the source that
reported it, wherever that source is bound. Where a matter came from and where it was placed are two
facts: a matter a site source reported and attribution placed under a project
is still that source's to answer, so the source is found among the site's as
well as the project's own. A matter still in the unattributed bucket is
answered the same way. On a move, as on a fetch, a site source is told no
project. Where a project binds a source under the same name as the site does,
the project's own is the one meant.

A dry run refuses wherever the move it stands for would. It resolves the same
source and makes the same checks — the capability as well as the descriptor —
and stops only short of sending: a rehearsal that promises a move the real one
then refuses has told the reader something untrue.

A saved reply retains its original configured binding identity and project or
site context, independently of later feed placement or work retirement. Replay
requires that same binding/context and a current reconciliation declaration as
well as eligibility captured before the original call. It refuses changed
configuration rather than rerouting the saved send to another source or
account. Saved rows remain addressable for recovery and held resolution when
absent from the feed. A site-source send, replay or resolution receives no
project; project bindings continue to precede site bindings for new moves.
Dry-run checks these same boundaries without writing records or lock files.
