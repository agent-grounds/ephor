# FS-003-feed-categories: the feed sorts itself into categories, and finished work lands in Recent

A feed is read by scanning, not by searching, so items arrive already sorted
into the categories a person works in. The categories are ephor's, never a
provider's — a provider reports items and ephor places them
([§FS-001-forge-interface.3](FS-001-forge-interface.md#3-policy-lives-above-the-interface-never-in-an-implementation)),
policy staying on ephor's side of the seam ([§REQ-001-boundary](../requirements/REQ-001-boundary.md#req-001-boundary-every-capacity-ephor-lacks-crosses-a-seam-and-the-seam-has-one-anatomy)) — so every
forge lands in the same categories and a new implementation inherits them
without asking.

## 1. The categories

An item belongs to exactly one category, chosen by its kind and by the user's
role on it:

| Category | Holds |
| --- | --- |
| Status | project status lines, and a monitor's drop or unknown matter ([§FS-021-monitors.11.4](FS-021-monitors.md#114-a-matter-of-the-monitor-source-of-kind-status)) |
| My Pull Requests | pull requests the user authored |
| Reviewing | pull requests the user is on as a reviewer |
| CI | gate and build results |
| My Issues | issues the user opened |
| Participating | issues the user did not open and follows through participation, a label the source names, or a source configured to follow every open issue in its repositories ([§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)) |
| Tasks | the project's own tasks, from a store in its checkout ([§FS-006-project-interface.7](FS-006-project-interface.md#7-the-projects-own-tasks-are-read-where-they-live)) |
| Messages | anything addressed to the user that is not a pull request or an issue |
| Recent | finished work that still leaves something to do — see [§FS-003-feed-categories.2](FS-003-feed-categories.md#2-recent) |

Exactly one, so that the size of a category is the size of that pile of work
and not a double count.

Following a label or every open issue does not change the reader's actual
role: an issue they opened belongs to My Issues, and another author's issue
belongs to Participating, including when the reader has never spoken in it.

## 2. Recent

Work does not stop mattering the moment it is finished, but most of it stops
asking for anything. An item whose state is terminal — closed, merged, done,
resolved, declined, however its forge spells it — leaves its category, and it
appears under **Recent** only while it still leaves the reader something to do.
Where a structured source explicitly reports `terminal`, that `true` or
`false` decides finality for both the incoming item and the retained matter,
even when the source's state spelling suggests the opposite. State-name
inference applies only when the typed field was omitted; a same-named value in
free passthrough data does not count as that field.
There are three such things, and they are the whole list:

- **An answer is missing** — whatever would have made the subject await one
  while it was still open
  ([§FS-003-feed-categories.4](FS-003-feed-categories.md#4-a-conversation-is-answered-in-whatever-form-the-forge-recorded-it)):
  somebody else had the last word, a task box on it is unticked, a notice named
  the reader. The comment that lands on the way out, or after it, is the case
  this exists for.
- **The gate is red** — the run that went the other way after the merge. A red
  gate is a thing to look at whatever the state beside it says, and the action
  that reads its log is offered on the row it is on
  ([§FS-004-quick-actions.4](FS-004-quick-actions.md#4-failing-ci-answers-what-failed-and-why)).
- **Work is still open on it** — the runtime holds a ticket about this matter.
  Work stands on rows beneath the matter ([§FS-005-dispatch.23](FS-005-dispatch.md#23-work-stands-on-rows-of-its-own-beneath-the-row-it-is-about)), so a matter
  that leaves the feed takes the work rows with it, and a run nobody can see is
  a run nobody can take back. Open work is work in a placement that has not
  been retired ([§FS-005-dispatch.36](FS-005-dispatch.md#36-a-finished-matters-work-can-be-retired-and-the-record-says-where-it-went)): a retired plan is
  in the archive and nobody's to run, so its tasks hold the matter here no
  longer, whatever state they were left in, and the work rows they stood on go
  with them.

A monitor's matter is terminal the same way: its source states it when the
monitor's episode ends ([§FS-021-monitors.14](FS-021-monitors.md#14-recovery-resolves-the-matter)), and Recent then holds it by the
same three as any finished matter.

A matter whose only loose end was retired work leaves Recent when it is
retired, unless a missing answer or a red gate inside the window still holds it
there; those two keep their own case, and retiring takes away only the reason
that was the work's.

A finished item with none of the three leaves the feed the moment it finishes,
whatever the recency window would still allow. Nothing is lost by that: it
merged, which is what it was for, and a merge that went as asked is not news
anybody has to clear. Listing it anyway makes Recent a list of things nobody
will do anything about — read every day, at the cost of the rows that need
doing ([§GOAL-002-glance](../goals.md#goal-002-glance-one-glance-answers-what-needs-me-now)).

The recency window bounds the two the report knows: a missing answer and a red
gate are worth showing only while the item's own last activity falls inside it
([§FS-003-feed-categories.3](FS-003-feed-categories.md#3-the-recency-window-is-configured)). Open work is not bounded by it. A
run in flight is not history, however long ago the matter it was asked about
last moved, and the ledger — not the forge — is what says it is still going.

**A loose end is not a response owed.** Finished work never awaits one:
whatever its conversation looks like — someone else had the last word, the user
was named and never answered — a finished item is news and not a task, and
nothing that counts work left to do counts it. What the loose end decides is
whether the news is worth putting in front of anybody, never that somebody owes
an answer.

**Unread is per version, and per crossing.** A matter the reader marked read is
unread again when it moves, and also when one of its deadlines crosses — a soft
deadline passing, a hard one coming near or passing — and the reader has not
put that crossing away ([§FS-022-deadlines.4.1](FS-022-deadlines.md#41-it-brings-the-matter-back-and-says-why)). **Finished work has no
deadline**: once a matter is over, its deadlines bring nothing back and count
for nothing ([§FS-022-deadlines.1](FS-022-deadlines.md#1-two-deadlines)), so Recent holds it by the three above and by
nothing else.

## 3. The recency window is configured

How long finished work stays interesting is a property of a person, not of
ephor: the window is `defaults.recent_days` in the feed configuration, in
days, defaulting to 7. Zero drops an item from the feed the moment it is
finished, which is the behavior for someone who never looks back.

## 4. A conversation is answered in whatever form the forge recorded it

A thread awaits the user while the answer it is waiting for is missing, and an
answer takes more than one form. Having the last word is one. A reaction on the
last message is another — often it is the honest answer, and demanding prose
where a forge offers a button would leave the thread pending forever.

A task the forge tracks is a third, and it outranks the other two: a thread
holding an unresolved task awaits the user however the conversation ended, and
a thread whose last word is a resolved task is answered even though a robot
spoke it. Task state is the forge's own record of whether the thing was done,
which is exactly the question, and reading who spoke last instead leaves every
bot checklist counted as work forever — the reader's own inbox tells them the
box is unticked long after they ticked it.

**An issue nobody has taken is a fourth, and it is not a conversation at all.**
Where a source is configured to say so, an unclaimed issue
([§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)) awaits somebody however the
conversation ended — including when it never started. The three forms above
all read the talk, and the talk is silent here in the most misleading way
available: an issue somebody filed and nobody picked up has its author's word
last, so the rule that serves every other case reports it as answered. It is
the same shape as a review asked for and never given
([§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)) — being waited on leaves no
message behind.

Whether it applies is the source's to say, because *unclaimed* only means
*yours* where the reader is answerable for the backlog. On a project they run
it is the whole point; among issues they merely commented on somewhere it
would turn every stranger's open bug into their work. So it is configuration
on the source rather than a rule everywhere, and off unless asked for.

**A first-class issue dependency outranks all four forms above.** An issue
blocked by any unfinished issue awaits that prerequisite, not the reader: it
stays visible with the blocking tickets named, but is not bolded as needing an
answer and offers no work hand-off. A closed dependency remains visible as
history and blocks nothing. This is read from the forge's relationship, never
from a `blocked` label or a word in the issue body: those name no prerequisite,
cannot distinguish stale state from live work, and cannot release the issue
when the prerequisite closes
([§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)).

**Settling a conversation at its source is not an answer**
([§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)): whether a thread awaits the user is still read off its
messages, and once the source accepts, the row is marked done exactly as `m`
marks it, until the conversation moves again
([§FS-007-matters.5](FS-007-matters.md#5-an-event-moves-state-and-resurfacing-names-its-reason)).

## 5. One subject is one row, however many sources reported it

Sources overlap on purpose. A source that searches by role and a source that
reads the forge's own notice list
([§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)) are asking different questions
that land on the same pull request, and the overlap is the point: it is how
ephor can be exhaustive without being told in advance where to look. What the
reader must never see is the consequence — the same pull request twice, in two
rows, counted twice in the size of the pile that [§FS-003-feed-categories.1](FS-003-feed-categories.md#1-the-categories) exists
to make readable.

So a subject reported by several sources is one item. Which report survives is
decided by how much it says, not by which source was configured first: the one
carrying the conversation, the gate, and the role outranks the one carrying a
title and a reason, because the reader can act on the first and can only click
through on the second. What the losing report knew and the winner did not — a
reason the forge gave for telling the user about it — is carried over rather
than discarded, since that reason is often the only thing that explains why the
row is there at all.

Merging is by subject identity as the forge states it, never by title text: two
pull requests may share a title, and a subject whose identity cannot be
established is left alone rather than guessed at. A duplicate shown is a small
insult to the reader; a distinct piece of work silently swallowed is the
failure [§FS-001-forge-interface.6](FS-001-forge-interface.md#6-a-source-that-did-not-answer-says-so-and-says-which-kind-of-not)
is about.

## 6. Inside a category, what waits comes first, then what is due

A category on the overview is read from the top, so its order says what to do
first. What waits on the reader comes first: a matter that needs a response,
and a matter whose hard deadline is near or has passed
([§FS-022-deadlines.4.2](FS-022-deadlines.md#42-a-pressing-matter-reads-as-waiting)). Inside what waits, and inside the rest, the matters
that are due come next, by where their deadline stands — hard deadline passed,
hard deadline near, soft deadline passed ([§FS-022-deadlines.3](FS-022-deadlines.md#3-where-a-deadline-stands)) — the earliest
deciding time first. Everything else follows, newest first, as it always did.
A matter whose deadline is ahead is ordered like one with none: a date next
month is not a reason to read it before today's news.

The order is the overview's. `ephor feed` and `ephor status <project>` keep
theirs, newest first, and say the deadline on the row instead
([§FS-022-deadlines.9](FS-022-deadlines.md#9-where-else-a-deadline-shows)).
