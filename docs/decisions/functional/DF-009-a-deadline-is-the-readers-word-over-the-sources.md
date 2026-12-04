# DF-009-a-deadline-is-the-readers-word-over-the-sources: a deadline is the reader's word over the source's, kept beside the matter and never inside it

**Status:** Accepted
**Date:** 2026-12-04

A matter may now carry a soft and a hard deadline ([§FS-022-deadlines](../../functional-spec/FS-022-deadlines.md#fs-022-deadlines-a-matter-may-carry-a-soft-and-a-hard-deadline-and-what-is-due-is-a-reading-of-its-own)). Two
voices can say one: the source that reported the matter, and the reader, who
can set a deadline on any matter whatever reported it
([§FS-022-deadlines.2](../../functional-spec/FS-022-deadlines.md#2-who-states-one)). Until now every fact on a matter was a source's, read
again at each refresh, and the one fact of the reader's, what they had read, was
kept apart from the cache because it is theirs and not the world's.

This record says where each voice is kept, which wins, and what a deadline is
allowed to change. It is written so that a reader who finds one of the refused
alternatives absent meets a reason rather than an oversight
([§REQ-002-parity.2](../../requirements/REQ-002-parity.md#2-parity-runs-both-ways)).

## 1. Decided

**The source's word is two reserved names in its report.** A source states
`soft_deadline` and `hard_deadline` in the passthrough every report already
carries ([§FS-022-deadlines.2.1](../../functional-spec/FS-022-deadlines.md#21-a-source-states-it-under-two-keys)). That is the way a fact a source reported
becomes something a selector, a brief and a program can each name, without a
field on the matter: the fact is about this matter specifically, more than one
surface names it, and only some sources say it. Two flat names rather than one
object, so that where several reports are one matter each deadline is judged on
its own and the earlier time stands ([§FS-022-deadlines.2.5](../../functional-spec/FS-022-deadlines.md#25-where-several-reports-are-one-matter-the-earlier-time-stands)).

**The reader's word is kept beside the matter, on this machine.** What the
reader sets is in a file of the site's, keyed by the matter, and never in the
cache, the source or the project ([§FS-022-deadlines.5](../../functional-spec/FS-022-deadlines.md#5-the-readers-deadlines-are-kept-on-this-machine)). A deadline the reader
typed is the only copy of itself, so the file is in the data directory rather
than the state directory, which is promised safe to delete
([§FS-022-deadlines.5.1](../../functional-spec/FS-022-deadlines.md#51-in-the-data-directory-because-they-are-the-only-copy)).

**The reader's word stands, deadline by deadline.** Where both speak, the
reader's time stands and the source's is shown beside it
([§FS-022-deadlines.2.3](../../functional-spec/FS-022-deadlines.md#23-the-readers-word-stands-deadline-by-deadline)). `none` sets the source aside only while it keeps
stating the same time ([§FS-022-deadlines.2.4](../../functional-spec/FS-022-deadlines.md#24-none-sets-aside-what-the-source-said-until-it-says-another-time)): a source that moves its date has
said something new.

**What is in force is said, and whose word it is.** Every surface that shows a
matter's passthrough shows, under `deadline`, the time in force and whether
the source or the reader said it ([§FS-022-deadlines.9](../../functional-spec/FS-022-deadlines.md#9-where-else-a-deadline-shows)). It is worked out at
every reading and stored nowhere, so the cache never holds the reader's word as
though a source had said it.

**A deadline presses without moving the matter.** A crossing brings a read
matter back with its reason ([§FS-022-deadlines.4.1](../../functional-spec/FS-022-deadlines.md#41-it-brings-the-matter-back-and-says-why)), and a pressing one reads
as waiting ([§FS-022-deadlines.4.2](../../functional-spec/FS-022-deadlines.md#42-a-pressing-matter-reads-as-waiting)); neither sets the source's
`needs_response`, and neither touches the matter's activity time or what the
work ledger compares ([§FS-022-deadlines.4.4](../../functional-spec/FS-022-deadlines.md#44-a-crossing-is-not-movement)). Putting a crossing away is
recorded with what the reader read ([§FS-022-deadlines.4.3](../../functional-spec/FS-022-deadlines.md#43-putting-it-away-lasts-until-the-next-crossing)).

**Four standings.** Hard deadline passed, hard deadline near, soft deadline
passed, ahead ([§FS-022-deadlines.3](../../functional-spec/FS-022-deadlines.md#3-where-a-deadline-stands)). Each of the first three has a behaviour
of its own; a soft deadline that is near would have none.

## 2. Rejected

**A field on the matter.** A field is for a fact that belongs to every matter
whatever reported it. The source's deadline is said by some sources and not
others, which is what a reserved name is for, and the reader's is not a source's
fact at all.

**The reader's word in the project.** A deadline the reader set is about their
own work on this machine. Written into a checkout it would be content the
project carries, and written to the forge it would overwrite a field that may
be somebody else's.

**The state directory.** It is the natural home of the reader's read state, and
it is promised safe to delete. A deadline kept there would be lost by the
cleanest of moves.

**Setting `needs_response`.** It is the source's fact about the conversation,
and a selector's `awaits` and the answer offered on a conversation read it. A
deadline that set it would make an issue due on Friday read as a conversation
owing a reply.

**A crossing in the fingerprint.** The fingerprint and the ledger's snapshot
are how work about a matter goes stale. A clock that reopened work every time
a deadline passed would start work nobody asked for; the recipe that wants that
says so in its selector ([§FS-005-dispatch.31.3](../../functional-spec/FS-005-dispatch.md#313-and-it-can-ask-how-close-the-matters-deadline-is)).

**`none` for ever.** A reader who set aside a date a source later moved would
never hear the new one.

**Dropping a store that does not read.** A reading that went on without the
reader's deadlines would look like a quiet feed. It stops and names the file
instead ([§FS-022-deadlines.5.4](../../functional-spec/FS-022-deadlines.md#54-a-store-that-does-not-read-stops-the-reading-and-names-the-file)).

**Pruning entries whose matter left.** Absent is not gone; an entry is listed
for the recency window after its time and kept after that
([§FS-022-deadlines.5.3](../../functional-spec/FS-022-deadlines.md#53-a-matter-that-leaves-the-feed-keeps-its-entry)).

## 3. Deferred

- Near per project, or per matter.
- A soft deadline that is near doing something.
- Writing the reader's deadline back to a source that can keep one.
