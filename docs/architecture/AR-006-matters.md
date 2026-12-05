# AR-006-matters: the core types of the watch

The nouns of [§FS-007-matters](../functional-spec/FS-007-matters.md#fs-007-matters-the-feed-is-made-of-matters-and-a-matter-knows-why-it-is-there) as data. These types are core-layer
([§AR-001-layers.1](AR-001-layers.md#1-the-layers)): no source, seam, or surface adds fields of its own —
what a provider knows beyond the model rides in `raw` passthrough and comes
back out in `EPHOR_RAW`.

That sentence is read as a refusal and as a gap in the same breath, so it says
which it is. A passthrough blob reaches exactly one surface: the command that
gets `EPHOR_RAW` and parses it again. When a fact a source reported has to be
named by a *selector*, a *template* and that environment alike, passthrough is
not enough — and growing a field for it would be the sentence above being
crossed. **So a `raw` key becomes reserved vocabulary instead, and no type
grows a field.** A reserved key is one ephor names, any source may fill, every
surface reads through one accessor, and that still rides in `raw`: the cache
model does not move, `EPHOR_RAW` carries it for free, and the sentence above
stays literally true.

Three things have to hold before a key is reserved, and they are the whole
test. The fact is about **this matter specifically** rather than about the
source that reported it. **More than one surface has to name it by name**, so
passthrough is genuinely short. And **no type grows a field for it** — if the
fact belongs to every matter whatever reported it, it belongs on the model and
this rule is not the way in. The reserved set is `assignees` and `labels`
([§FS-005-dispatch.31](../functional-spec/FS-005-dispatch.md#31-a-selector-can-ask-who-holds-a-matter-and-what-it-is-labelled)), and `meta`, the bounded map of what one source said
about one matter under keys that source chose
([§FS-005-dispatch.31.1](../functional-spec/FS-005-dispatch.md#311-and-it-can-ask-what-the-matters-own-source-said-about-it), [§FS-005-dispatch.8](../functional-spec/FS-005-dispatch.md#8-the-ticket-carries-the-item-as-data-not-only-as-prose)). A key no source reported is
**absent rather than empty**, which is the distinction every reader of a
reserved key is built on and what a selector refuses on
([§FS-005-dispatch.31](../functional-spec/FS-005-dispatch.md#31-a-selector-can-ask-who-holds-a-matter-and-what-it-is-labelled)).

## 1. The types

- `Matter { key, kind, placement, state, links, discussions, events,
  fingerprint, seen }` — `key` is the stated subject
  ([§FS-007-matters.1](../functional-spec/FS-007-matters.md#1-a-matter-is-a-subject-with-a-stated-identity)): `gh:owner/repo#123`, `ticket:GR-73955`, a store's
  own id, `topic:<digest>`. `placement` is project and branch or
  unattributed-with-candidates. `links` are referenced keys
  ([§FS-007-matters.2](../functional-spec/FS-007-matters.md#2-same-subject-one-matter-related-subjects-linked-matters)).
- `Discussion { channel, messages, needs_response }`;
  `Message { author, time, text, reactions, task, attachments }` — task state
  carried where a channel tracks one ([§FS-003-feed-categories.4](../functional-spec/FS-003-feed-categories.md#4-a-conversation-is-answered-in-whatever-form-the-forge-recorded-it)).
  `attachments` is the files the source named on the message, each
  `Attachment { name, media_type, size, id }` exactly as reported
  ([§FS-001-forge-interface.1](../functional-spec/FS-001-forge-interface.md#1-capabilities)). It is a field on the model and not a key in
  `raw`, by the lead's own exit: mail, chat and a forge's comments all carry
  files, so the fact belongs to every matter whatever reported it, and `raw`
  belongs to the whole matter where a file belongs to one message. It is
  optional, and **absent stays distinct from empty** through every layer: absent
  is a source that did not report files, `[]` one that reported none. A cache
  written before the field existed therefore reads as not reported until the
  next refresh, with no rebuild
  ([§AR-006-matters.4](AR-006-matters.md#4-the-cache-is-a-cache)), and the published
  machine forms gain the field without losing one
  ([§REQ-002-parity.4](../requirements/REQ-002-parity.md#4-the-machine-form-is-a-contract-not-a-dump)).

  Which discussion awaits the reader, by [§FS-003-feed-categories.4](../functional-spec/FS-003-feed-categories.md#4-a-conversation-is-answered-in-whatever-form-the-forge-recorded-it), is
  known to the forge policy alone, because only it sees whose each message is,
  so it writes `awaits_reader: true` on each such thread of `raw`. The row's
  file mark ([§FS-007-matters.3](../functional-spec/FS-007-matters.md#3-a-discussion-is-messages-grouped-in-a-channel)) reads it, and nothing else does. Absent
  is a thread that does not wait, one stored before the key existed, or one
  that did not come through the forge policy, and each shows no mark. The key
  is ephor's own annotation, like `awaits` and `unanswered`: no source's word,
  and not one of the reserved keys the lead's test admits, so no source fills
  it and no selector names it.
- `Channel { id, capabilities }` — react, tick, reply
  ([§FS-007-matters.4](../functional-spec/FS-007-matters.md#4-a-channel-says-what-it-can-do)).
- `Event { kind, time, payload }` — gate counts per repository, state
  transitions, check results ([§FS-007-matters.5](../functional-spec/FS-007-matters.md#5-an-event-moves-state-and-resurfacing-names-its-reason)).

## 2. Merging and fingerprints

Merge happens on identical `key` at the pipeline's merge stage, the richer
report surviving and the loser's unique facts carried over
([§FS-003-feed-categories.5](../functional-spec/FS-003-feed-categories.md#5-one-subject-is-one-row-however-many-sources-reported-it)). The fingerprint digests state, each
discussion's (last activity, message count, task states), and the event
tail; comparing fingerprints is how sync finds moved matters, and the
differing component is how the row names its reason for resurfacing
([§FS-005-dispatch.5](../functional-spec/FS-005-dispatch.md#5-an-item-that-moved-reopens-its-work), [§FS-007-matters.5](../functional-spec/FS-007-matters.md#5-an-event-moves-state-and-resurfacing-names-its-reason)).

## 3. The dossier is a view

A dossier is materialized from a matter on demand — state, placement,
forest and workspace, gate breakdown, discussions quoted under the bounds
of [§FS-005-dispatch.2](../functional-spec/FS-005-dispatch.md#2-the-ticket-carries-what-ephor-knows-not-a-link-to-it) — in two renderings from one source: prose for the
ticket, `EPHOR_*` identifiers for programs ([§FS-005-dispatch.8](../functional-spec/FS-005-dispatch.md#8-the-ticket-carries-the-item-as-data-not-only-as-prose)), the
materials that cross the seam ([§REQ-001-boundary.1](../requirements/REQ-001-boundary.md#1-the-anatomy)). It is never stored: a
stored dossier would be a second truth about the matter.

## 4. The cache is a cache

The feed store under the state directory persists matters between
refreshes and nothing else is derived from it that cannot be re-fetched.
Model changes rebuild it; `seen` state (read, done) is the one part carried
across rebuilds, keyed by matter key, because it is the reader's and not
the world's.

A project's cache holds, per source, the **histories** of
[§FS-001-forge-interface.6.1](../functional-spec/FS-001-forge-interface.md#61-every-contribution-to-one-provider-answer-counts): for each one its reports, `asked_at`,
`answered_at`, `stale`, `error`, `unreachable` and `cursor`. The cache
separates current declaration requirements from retained report
ownership: each history records whether it is required, and each forge block's
last successful declaration survives a later data failure or failed probe.
An unasked whole history can retain opaque reports beside newly declared
capability histories, without claiming that those capabilities answered. Moving to
histories is a model change (2 to 3), so a cache written before it is rebuilt
like any other, and until a refresh asks a history it is recorded as never
asked. The project keeps two more facts beside them. `fetched_at` survives and
means what its other readers already take it to mean — *a refresh produced this
cache*: it is stamped on every project a refresh run asks, plain or narrowed,
and on no other, so the sweep's "no refresh has ever produced a reading", the
screen's "No cached data" and the counts of sources answering and asked keep
their meaning. It is no longer the project's age; that is
[§FS-011-command-line.12](../functional-spec/FS-011-command-line.md#12-a-feed-read-from-a-cache-past-its-ttl-says-so)'s rule, read through one method rather than off this
field. And a **revision**, bumped by every write of the file, is what the screen
compares ([§FS-001-forge-interface.7.1](../functional-spec/FS-001-forge-interface.md#71-a-displayed-snapshot-older-than-the-cache-says-so)). A write takes a lock on the project's
cache file, reloads the latest cache, and replaces only what its run asked, so
two concurrent refreshes cannot erase each other's answers.

Beside its declared histories, a source's slot holds its **branch histories**
([§FS-001-forge-interface.6.1.1](../functional-spec/FS-001-forge-interface.md#611-one-heads-pull-requests-are-a-history-of-their-own)): one per head a refresh asked, each an ordinary
history with its own reports. Each history, declared or branch, also keeps when
the run that gave its last complete answer began asking, which is what "newer"
compares between them. They are kept apart rather than among the declared
histories so that nothing reading the declared ones — the project's age, the
slot's `fetched_at` and `ok`, the reconciliation of declarations, the sweep's
check that its data is current — can see one, by where it is stored rather than
by each reader remembering a filter. Every commit of a source carries them, and
only a complete `pull-requests` answer that began after one drops it. Both
fields are added, not changed, so the model stays 3 and no cache is rebuilt for
them: a cache without them reads as no branch asked and every history as having
begun when it was asked.

Absent is not gone. A matter that no history reports is gone only when every
history that could have reported it was asked and answered completely; a read
mark is deleted only for a matter that a complete reading no longer reports. A
history never asked holds back the deletion of every read mark, by the same
judgement of "never asked" [§FS-011-command-line.12](../functional-spec/FS-011-command-line.md#12-a-feed-read-from-a-cache-past-its-ttl-says-so) makes — from the project's
bindings, so a bound source with no history in the cache is never asked.
For one head it is restated, not relaxed: a pull request a winning branch
history covers and no longer reports is gone from the rows, because the newer
complete answer for that head left it out, but it is not gone from the
declared history that still reports it, so its read mark stays until a whole
reading no longer reports it.
