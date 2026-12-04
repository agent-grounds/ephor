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
([§FS-005-dispatch.31.1](../functional-spec/FS-005-dispatch.md#311-and-it-can-ask-what-the-matters-own-source-said-about-it), [§FS-005-dispatch.8](../functional-spec/FS-005-dispatch.md#8-the-ticket-carries-the-item-as-data-not-only-as-prose)), and `soft_deadline` and `hard_deadline`,
the times by which the source says this matter should and must be done
([§FS-022-deadlines.2.1](../functional-spec/FS-022-deadlines.md#21-a-source-states-it-under-two-keys)). Those two pass the test as the others did: a due date
is a fact of one issue or task, a selector, a brief, a program's environment and
the timing reading each name it ([§FS-005-dispatch.31.3](../functional-spec/FS-005-dispatch.md#313-and-it-can-ask-how-close-the-matters-deadline-is),
[§FS-005-dispatch.8.2](../functional-spec/FS-005-dispatch.md#82-the-deadline-in-force-is-carried-too), [§FS-022-deadlines.6](../functional-spec/FS-022-deadlines.md#6-the-timing-reading)), and only some sources say it, so no
type grows a field. Beside them go `soft_deadline_reason` and
`hard_deadline_reason`, the source's few words on why it states each, such as
the milestone a forge's date came from: a fact of the one deadline, which the
timing reading repeats, and so as short as the deadline itself. The adapter
that reads the date fills it, and no surface knows what a milestone is. The deadline the *reader* sets is not a source's fact at all
and is not reserved here; it is kept beside the matter
([§AR-006-matters.4](AR-006-matters.md#4-the-cache-is-a-cache)). A key no source reported is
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

  `deadline` is ephor's annotation of what is in force: per deadline, the time
  and whether the source or the reader said it ([§FS-022-deadlines.9](../functional-spec/FS-022-deadlines.md#9-where-else-a-deadline-shows)). The
  project's feed carries the reader's entries for its matters, attached when
  the feed is loaded and never stored, and the reading that merges and links the
  matters writes `deadline` last, after stripping any key a report carried under
  that name ([§FS-022-deadlines.2.1](../functional-spec/FS-022-deadlines.md#21-a-source-states-it-under-two-keys)). It is therefore written at every reading
  and never cached, and it is in neither fingerprint, so a crossing reopens no
  work ([§FS-022-deadlines.4.4](../functional-spec/FS-022-deadlines.md#44-a-crossing-is-not-movement)). Where reports of one subject merge, the earlier
  of their readable `soft_deadline`, and of their `hard_deadline`, stands
  ([§FS-022-deadlines.2.5](../functional-spec/FS-022-deadlines.md#25-where-several-reports-are-one-matter-the-earlier-time-stands)), and each deadline's reason comes from the report whose
  time stood, or is dropped where that report gave none.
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

The reader keeps two stores, and a refresh reads neither. `seen`, under the
state directory, records what was read and which deadline crossings were put
away with it ([§FS-022-deadlines.4.3](../functional-spec/FS-022-deadlines.md#43-putting-it-away-lasts-until-the-next-crossing)); losing it re-shows rows. The deadlines
the reader set are under the data directory, because they are the only copy
([§FS-022-deadlines.5.1](../functional-spec/FS-022-deadlines.md#51-in-the-data-directory-because-they-are-the-only-copy)): keyed by project and then by matter key, since two
projects may report one id and each keeps its own word, each entry carrying the subject
it was written for, so it follows a row whose key changes
([§FS-022-deadlines.5.2](../functional-spec/FS-022-deadlines.md#52-an-entry-follows-its-matter-when-the-rows-key-changes)). Loading a project's feed attaches that project's
entries; a refresh reads and writes the feed without them, so a store that does
not read stops every reading and never a refresh ([§FS-022-deadlines.5.4](../functional-spec/FS-022-deadlines.md#54-a-store-that-does-not-read-stops-the-reading-and-names-the-file)).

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

Absent is not gone. A matter that no history reports is gone only when every
history that could have reported it was asked and answered completely; a read
mark is deleted only for a matter that a complete reading no longer reports. A
history never asked holds back the deletion of every read mark, by the same
judgement of "never asked" [§FS-011-command-line.12](../functional-spec/FS-011-command-line.md#12-a-feed-read-from-a-cache-past-its-ttl-says-so) makes — from the project's
bindings, so a bound source with no history in the cache is never asked.
