# FS-022-deadlines: a matter may carry a soft and a hard deadline, and what is due is a reading of its own

A matter may have a time by which it should be done and a time by which it
must be. The first is its **soft deadline**, the second its **hard deadline**;
either may be absent. A deadline is stated by the matter's source or set by
the reader, and where both speak the reader's word stands. Time passing is not
news from a source, so ephor says it itself: a soft deadline that passes brings
the matter back with that as its reason, and a hard deadline that is near or
has passed makes the matter read as waiting for as long as it presses.
Nothing is started because a deadline came unless a recipe asks
([§FS-005-dispatch.31.3](FS-005-dispatch.md#313-and-it-can-ask-how-close-the-matters-deadline-is)).

The feed is built to say what moved ([§FS-007-matters.5](FS-007-matters.md#5-an-event-moves-state-and-resurfacing-names-its-reason)), and a deadline is the
one thing that comes due without anything moving: the issue that must ship on
Thursday looks exactly as it did on Monday. A watch that only reports movement
lets such a matter sit, read and quiet, until the day after it mattered, which
is the sweep the watch exists to retire ([§GOAL-003-nothing-lost](../goals.md#goal-003-nothing-lost-the-watch-is-trusted-enough-to-retire-the-sweep)). So what is
due is a reading of its own, in time order, and a few words on the row the
reader already looks at ([§GOAL-002-glance](../goals.md#goal-002-glance-one-glance-answers-what-needs-me-now)), and nothing more: a deadline is
not a conversation, and it never pretends to be one. Why the reader's word is
kept beside the matter rather than inside it is recorded in
[§DF-009-a-deadline-is-the-readers-word-over-the-sources](../decisions/functional/DF-009-a-deadline-is-the-readers-word-over-the-sources.md#df-009-a-deadline-is-the-readers-word-over-the-sources-a-deadline-is-the-readers-word-over-the-sources-kept-beside-the-matter-and-never-inside-it).

Every reading here is a command and a screen alike, and every key on the
screen is a command's ability ([§REQ-002-parity.2](../requirements/REQ-002-parity.md#2-parity-runs-both-ways), [§REQ-002-parity.5](../requirements/REQ-002-parity.md#5-the-parity-list-is-checked-not-remembered)).

## 1. Two deadlines

A matter carries at most one soft and one hard deadline, each an instant to
the second, in the years 0001 to 9999 that every RFC 3339 reader takes: a
fraction of a second, whoever wrote it, is dropped. Either may be absent, and neither implies the other: a matter may have only a
hard deadline, only a soft one, or both. The two are not checked against each
other. A pair whose soft deadline falls after its hard one is read as stated,
and where the reader sets such a pair the answer says so ([§FS-022-deadlines.7.2](FS-022-deadlines.md#72-what-is-refused-and-what-is-said)).

**A finished matter has no deadline.** Once the work is over
([§FS-003-feed-categories.2](FS-003-feed-categories.md#2-recent)) its deadlines no longer stand: they mark nothing,
bring nothing back and are not counted. What the reader set is kept all the
same ([§FS-022-deadlines.5.3](FS-022-deadlines.md#53-a-matter-that-leaves-the-feed-keeps-its-entry)), and `ephor timing --all` lists it as ended
([§FS-022-deadlines.6.2](FS-022-deadlines.md#62---all)).

## 2. Who states one

Two voices may speak about a matter's deadline: the source that reported the
matter, and the reader. They are kept apart, so that every surface can say
whose word a deadline is, and they meet only where a deadline is read.

### 2.1 A source states it under two keys

A source states a matter's deadlines in its report under two names,
`soft_deadline` and `hard_deadline`. Each is a string: an RFC 3339 instant
with its offset, or a bare date `YYYY-MM-DD`, which means 23:59:59 UTC that
day. A source has no zone of the reader's to mean, so its bare date is read in
UTC, and a time without an offset does not read. Either form is written in
full, as [§FS-022-deadlines.7.1](FS-022-deadlines.md#71-how-a-time-is-written) says of the reader's: a two-digit year, an unpadded
field or a 60th second does not read. A name the source did not report is
silence, not a statement that the matter has none.

Beside either, a source may say why it states it, in its own few words, under
`soft_deadline_reason` or `hard_deadline_reason`: a forge's milestone gives
`milestone v0.9` ([§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)). A reason belongs to its own
deadline. It is repeated on a row only while that deadline, the source's, is
in force ([§FS-022-deadlines.6.1](FS-022-deadlines.md#61-rows-and-their-order)), it goes with its deadline where several
reports are one matter ([§FS-022-deadlines.2.5](FS-022-deadlines.md#25-where-several-reports-are-one-matter-the-earlier-time-stands)), and one with no deadline
beside it is not read.

The sources that say them are a forge's issue and pull request
([§FS-001-forge-interface.1](FS-001-forge-interface.md#1-capabilities)), a task store's own block about one of its tasks
([§FS-006-project-interface.7](FS-006-project-interface.md#7-the-projects-own-tasks-are-read-where-they-live)), and a custom-status matter, whose free
passthrough carries any key its script writes ([§FS-006-project-interface.4](FS-006-project-interface.md#4-the-answer-envelope)).

**A value that does not read is dropped; the matter is not.** It is listed by
the timing reading ([§FS-022-deadlines.6.4](FS-022-deadlines.md#64-what-a-source-said-that-does-not-read)), and a source with a channel to be
told on notes it at refresh, as a dropped `meta` key is noted
([§FS-005-dispatch.8](FS-005-dispatch.md#8-the-ticket-carries-the-item-as-data-not-only-as-prose)), ending with what would read:
`write an instant with its offset (2026-12-10T17:00:00Z) or a date (2026-12-10)`.

**The name `deadline` is ephor's.** It is where ephor says what is in force
([§FS-022-deadlines.9](FS-022-deadlines.md#9-where-else-a-deadline-shows)); a report's own key under that name is not read, and is
never shown as though ephor had said it.

### 2.2 The reader sets it

The reader sets a matter's deadline with `ephor deadline` ([§FS-022-deadlines.7](FS-022-deadlines.md#7-setting-one))
or `D` on its row ([§FS-022-deadlines.8.2](FS-022-deadlines.md#82-d-on-any-row-that-is-a-matter)). What the reader sets is kept on this
machine ([§FS-022-deadlines.5](FS-022-deadlines.md#5-the-readers-deadlines-are-kept-on-this-machine)), and never written to the source or into the
project: it is the reader's word about their own work, and a forge field it
would overwrite may be somebody else's.

### 2.3 The reader's word stands, deadline by deadline

Where the reader has set a deadline, it stands over anything the source says
about that deadline, and the source's word is still shown beside it
([§FS-022-deadlines.6.1](FS-022-deadlines.md#61-rows-and-their-order)). The two deadlines are judged apart: a reader who sets
the hard deadline leaves the source's soft one standing. Taking the reader's
word back with `clear` lets the source's stand again.

### 2.4 `none` sets aside what the source said, until it says another time

A reader may say that the deadline a source states does not hold, by setting
it to `none`. That is kept with the instant the source stated, and holds only
while the source keeps stating exactly that instant: no deadline of that kind
is then in force. A source that states another time has said something new,
and it is heard again, because staying deaf to a source that moved its date is
how a deadline gets lost ([§GOAL-003-nothing-lost](../goals.md#goal-003-nothing-lost-the-watch-is-trusted-enough-to-retire-the-sweep)).

Where the source states no such deadline, there is nothing to set aside, and
`none` takes back whatever the reader had set ([§FS-022-deadlines.7.2](FS-022-deadlines.md#72-what-is-refused-and-what-is-said)).

### 2.5 Where several reports are one matter, the earlier time stands

Several sources may report one matter ([§FS-003-feed-categories.5](FS-003-feed-categories.md#5-one-subject-is-one-row-however-many-sources-reported-it)), and two of
them may state a different time for the same deadline. The earlier one stands,
deadline by deadline, whichever report wins the row: a deadline is the one fact
where the fuller report is not the better witness, and the earlier time is the
one that can be missed. A value that does not read loses to one that does. Why
a source states a deadline travels with it: the reason that stands is the one
the report whose time stands gave, or none where that report gave none.

## 3. Where a deadline stands

What is in force for an unfinished matter stands, at any moment, in exactly one
of four places, judged in this order:

| Standing | Holds when | Its deciding time |
| --- | --- | --- |
| hard deadline passed | the hard deadline is now or earlier | the hard deadline |
| hard deadline near | the hard deadline is ahead, and at most *near* away ([§FS-022-deadlines.3.1](FS-022-deadlines.md#31-near-is-the-sites-length)) | the hard deadline |
| soft deadline passed | neither of the above, and the soft deadline is now or earlier | the soft deadline |
| ahead | otherwise | the earliest deadline still ahead |

A matter whose hard deadline is near or has passed is **pressing**; one in any
standing but ahead is **due**. A matter with no deadline in force, and a
finished one ([§FS-022-deadlines.1](FS-022-deadlines.md#1-two-deadlines)), has no standing. A soft deadline that is
near does nothing: it is a reminder to oneself, and its passing is the
reminder.

### 3.1 Near is the site's length

How far ahead a hard deadline counts as near is one length for the site:
`defaults.deadline_near` in the feed configuration, a whole number and `h`, `d`
or `w`, defaulting to `3d`. `0h` means a hard deadline is never near, only
passed. Anything else is refused when the configuration loads:
`defaults.deadline_near '<text>' is not a length ephor reads: write a whole number and h, d or w, such as 3d`.

## 4. What a crossing does

Three moments in a deadline's life are **crossings**: the soft deadline
passing, the hard deadline coming near, and the hard deadline passing. The
second is *near* before the hard deadline, and there is none where near is
`0h`, nor once the hard deadline has passed: a deadline that passed is no
longer coming, so a reader who put its passing away is not brought back by a
near the site lengthened since. A crossing belongs to the deadline it is about, and is told apart by that
deadline's time, so a deadline moved to a new time crosses again.

### 4.1 It brings the matter back and says why

A matter the reader has read becomes unread again when a crossing fires that
the reader has not put away ([§FS-003-feed-categories.2](FS-003-feed-categories.md#2-recent)), and its row says why,
naming the most severe crossing: `⟳ the hard deadline passed`,
`⟳ the hard deadline is near`, or `⟳ the soft deadline passed`
([§FS-007-matters.5](FS-007-matters.md#5-an-event-moves-state-and-resurfacing-names-its-reason)). Where the matter also moved, what moved is the reason the
row gives. A matter never read is unread already, and needs no reason.

### 4.2 A pressing matter reads as waiting

A pressing matter ([§FS-022-deadlines.3](FS-022-deadlines.md#3-where-a-deadline-stands)) reads as waiting on the reader: its row
carries the `!` a matter awaiting an answer carries on the overview, and the
words `← needs response` after its title in `ephor feed` and
`ephor status <project>`, for as long as it presses, whether or not the
reader put the crossing away ([§FS-022-deadlines.4.3](FS-022-deadlines.md#43-putting-it-away-lasts-until-the-next-crossing)). An unread one is counted with
what needs a response in `ephor status`, and `ephor status --check` exits `4`
for it as it does for an unread matter that needs a response.

It does not become a matter that needs a response. That is the source's fact
about the conversation, and a selector's `awaits` ([§FS-005-dispatch.31.2](FS-005-dispatch.md#312-and-it-can-ask-why-the-matter-waits)) and
the answer offered on a conversation ([§FS-005-dispatch.13.1](FS-005-dispatch.md#131-an-issue-nobody-holds-is-owed-work-not-an-answer)) keep reading the
source's fact and nothing else.

### 4.3 Putting it away lasts until the next crossing

Marking a matter read, with `m` or `ephor mark-read`, puts away every crossing
that has fired, and the next one brings it back. That holds for every row that
is a matter, one no project claims included. The matter stays where time is
the subject: on the Timing page ([§FS-022-deadlines.8](FS-022-deadlines.md#8-the-timing-page)), in `ephor timing` and
its `--check` ([§FS-022-deadlines.6.3](FS-022-deadlines.md#63---check)), and in the Waiting line's count
([§FS-019-waiting.3](FS-019-waiting.md#3-the-header-and-the-overview-line)), and its row still reads as waiting ([§FS-022-deadlines.4.2](FS-022-deadlines.md#42-a-pressing-matter-reads-as-waiting)).
Putting a reminder away is not doing the work.

**One id in two projects shares one mark.** What the reader has read is kept
by the matter's id alone ([§FS-003-feed-categories.2](FS-003-feed-categories.md#2-recent)), across every project. Where
two projects report a matter under one id, marking it read in either marks it
read in both, and the crossings put away are the ones the project marked last
had fired. Where the two carry different deadlines, as they may once the reader
sets one for one project's matter ([§FS-022-deadlines.7](FS-022-deadlines.md#7-setting-one)), putting a crossing
away in one project brings the other project's crossing back, and the other
way round. Keeping what was read apart per project is not part of this
specification.

### 4.4 A crossing is not movement

A crossing changes nothing a source said. The matter's activity time is not
touched, no work about it goes stale or reopens ([§FS-005-dispatch.5](FS-005-dispatch.md#5-an-item-that-moved-reopens-its-work)), a
decision that it needs no work is not lifted, and the order of `ephor feed` is
the same.

### 4.5 Nothing runs because a deadline came

A deadline coming starts nothing on its own. Only a recipe whose selector asks
about the deadline ([§FS-005-dispatch.31.3](FS-005-dispatch.md#313-and-it-can-ask-how-close-the-matters-deadline-is)) lays work about it, and where that
recipe runs unattended, it is the recipe that asked.

## 5. The reader's deadlines are kept on this machine

What the reader sets is kept in one file, `deadlines.json`, in ephor's data
directory: `$XDG_DATA_HOME/ephor`, else `~/.local/share/ephor`. It is the
site's, like the rest of a person's configuration, and is never in a project
([§FS-001-forge-interface.5](FS-001-forge-interface.md#5-no-site-specific-data-in-the-repository)). Each entry is kept under its project and the matter's
key, so that two projects reporting a matter under one id each keep their own,
with what the matter was called when the entry was last written (its kind,
title and address), so it can be listed after its matter's row is gone.

A reading never writes the file, and neither does a refresh. A write takes the
file's lock, reads it again and replaces it whole, so two writers at once do
not erase each other's entries; the new file is on the disk before it takes
the old one's place, so a crash leaves one or the other. A write drops an
entry it leaves with neither deadline, and nothing else prunes the file.

### 5.1 In the data directory, because they are the only copy

A deadline the reader typed is not in any source and cannot be fetched again,
so it is kept where ephor keeps the only copy of things, and not in the state
directory, which is promised safe to delete ([§FS-005-dispatch.36.4](FS-005-dispatch.md#364-the-archive-is-ephors-data-outside-every-root-and-nothing-tracked-moves-into-it)). Which
crossings were put away is the reader's read state and stays with it, so
deleting the state directory brings back crossings already seen and never
loses a deadline.

### 5.2 An entry follows its matter when the row's key changes

Where several reports are one matter, the row carries the key of the fuller
report, and which report that is can change between refreshes
([§FS-003-feed-categories.5](FS-003-feed-categories.md#5-one-subject-is-one-row-however-many-sources-reported-it)). An entry is found among its project's entries by the
matter's key, and else by the subject the reports share, and the next write
files it under the row's current key.

### 5.3 A matter that leaves the feed keeps its entry

An entry whose matter no watched feed reports any more is kept, because absent
is not gone. It is listed `not in the feed`, judged from the reader's word
alone, until `defaults.recent_days` ([§FS-003-feed-categories.3](FS-003-feed-categories.md#3-the-recency-window-is-configured)) after the
latest of its times passed, and after that only by `--all`. The only change it
takes is `clear` ([§FS-022-deadlines.7.2](FS-022-deadlines.md#72-what-is-refused-and-what-is-said)).

So is an entry kept for a project the site no longer watches, and nothing
prunes it ([§FS-022-deadlines.5](FS-022-deadlines.md#5-the-readers-deadlines-are-kept-on-this-machine)). The reading over every watched project lists every
kept entry: one whose project is not watched is listed as an entry whose matter
left the feed, under `not in the feed`, its project named on its row. A reading
narrowed to projects, by a project named or by a scope selector
([§FS-011-command-line.9](FS-011-command-line.md#9-a-scope-selector-is-honoured-or-refused)), lists the entries of those projects and of no other.

### 5.4 A store that does not read stops the reading and names the file

A file that does not parse, or that says it was written by a newer ephor, is
refused by every reading with one sentence:
`Cannot read the deadlines kept at <path>: <why>. Nothing was changed; repair or move the file.`
So is a file that cannot be reached: a link to a file that is not there
(`it links to <target>, which is not there`), a link on its path to a
directory that is not there (`<directory> links to <target>, which is not there`),
a file on its path where a directory should be, or a directory on its path
ephor may not search. Only a file that is not there at all, in a directory
that is there or that is not there either, is a store with nothing in it:
there is no store yet. A write to a store that cannot be reached is refused
with the same sentence, and makes nothing.
A refused file is never rewritten, truncated or read past: a reading that went on without
the reader's deadlines would show a quiet feed with the deadlines silently gone,
which is the failure this feature exists to prevent ([§GOAL-003-nothing-lost](../goals.md#goal-003-nothing-lost-the-watch-is-trusted-enough-to-retire-the-sweep)). A
refresh does not read the file, so it goes on, and neither does finding a
matter's gate by its id for `ephor failures --item` and `ephor restart --item`
([§FS-011-command-line.6](FS-011-command-line.md#6-the-gate-spelled-out)). `ephor doctor` names the file and says the same sentence
([§FS-010-doctor.3](FS-010-doctor.md#3-two-passes-the-site-and-ephor-itself)).

## 6. The timing reading

`ephor timing [PROJECT] [--org ORG] [--all] [--check] [--json]` lists every
matter with a deadline in force, grouped by where it stands and in time order,
the reader's entries whose matter it does not find ([§FS-022-deadlines.5.3](FS-022-deadlines.md#53-a-matter-that-leaves-the-feed-keeps-its-entry)), and
what the reader set aside ([§FS-022-deadlines.6.5](FS-022-deadlines.md#65-what-the-reader-set-aside)).
It reads the cached feeds and the reader's deadlines, and it fetches nothing
and writes nothing. It honours the scope selectors ([§FS-011-command-line.9](FS-011-command-line.md#9-a-scope-selector-is-honoured-or-refused)).
The header counts what it lists:

```
ephor — timing   3 due · 5 with a deadline · near is 3d
```

and where nothing has a deadline it says `ephor — timing   no matter has a deadline`.
`--json` is the same reading, in the published `timing` shape
([§FS-011-command-line.7](FS-011-command-line.md#7---json-is-the-same-answer-not-a-second-one)).

### 6.1 Rows and their order

Rows come in groups, each under its heading and in this order:
`hard deadline passed`, `hard deadline near`, `soft deadline passed`, `ahead`,
`not in the feed` ([§FS-022-deadlines.5.3](FS-022-deadlines.md#53-a-matter-that-leaves-the-feed-keeps-its-entry)), and, only with `--all`, `ended`.
Inside a group the earliest deciding time comes first, and the matter's id
breaks a tie. What the reader set aside follows the rows
([§FS-022-deadlines.6.5](FS-022-deadlines.md#65-what-the-reader-set-aside)).

A row says how long is left or how long ago it was (`in 2d`, `3h ago`), which
deadline decides, its time on the reader's clock, the project, the kind and the
title. How long is said in minutes under an hour, in hours under two days, and
then in days. What is left is rounded up, so the deadline falls within the time
the row names: one two days and 23 hours away is `in 3d`, one 35 hours and 20
minutes away `in 36h`, and one half a minute away `in 1m`. How long ago is
rounded down, `2d ago` two days and 23 hours after, and under a minute after
it is `now`. After the title come the other deadline where both stand
(`· soft passed 9d ago`), `(yours)` where the deciding deadline is the
reader's word, and why the source states a deadline of its that is in force,
where it says (`· milestone v0.9`, [§FS-022-deadlines.2.1](FS-022-deadlines.md#21-a-source-states-it-under-two-keys)); `--json` carries
that as `reason`. The matter's id is on the line below, and a terminal shows it
dim. Where the reader's word stands over a time the source states, or sets it
aside, `--json` carries what the source says beside it.

### 6.2 `--all`

`--all` adds the `ended` group: finished matters that carry a deadline, and
entries of the reader's past their window ([§FS-022-deadlines.5.3](FS-022-deadlines.md#53-a-matter-that-leaves-the-feed-keeps-its-entry)). Nothing
else changes.

### 6.3 `--check`

`--check` exits `4` where a row is hard deadline passed or hard deadline near,
and `0` otherwise, whether or not the reader has put the crossing away
([§FS-022-deadlines.4.3](FS-022-deadlines.md#43-putting-it-away-lasts-until-the-next-crossing)). It is the code `ephor monitors --check` gives a status
that is down ([§FS-011-command-line.13](FS-011-command-line.md#13-the-monitors-as-a-table-and-one-by-one)).

### 6.4 What a source said that does not read

A value a source stated that does not read as a time ([§FS-022-deadlines.2.1](FS-022-deadlines.md#21-a-source-states-it-under-two-keys)) is
said after the table, on standard output, one line each:
`note: rhei:pins.7 states a hard deadline ephor cannot read: 'next tuesday'`.
`--json` lists them under `unreadable`.

### 6.5 What the reader set aside

A deadline the reader set aside with `none` ([§FS-022-deadlines.2.4](FS-022-deadlines.md#24-none-sets-aside-what-the-source-said-until-it-says-another-time)) is in force
nowhere, so no row is about it, and it is listed all the same, so that the
reader can find it to take it back: after the rows, under the heading
`set aside`, one line for each deadline set aside, laid out as a row is, with
the time the source states and how long until or since it, and the id on the
line below. A matter in the feed is listed while its source still states the
time it was set against, a finished one only with `--all`. An entry whose
matter no watched feed reports is listed by the time it was set against, for as
long as its row would be ([§FS-022-deadlines.5.3](FS-022-deadlines.md#53-a-matter-that-leaves-the-feed-keeps-its-entry)). What is set aside is neither
counted nor due, and `--check` does not answer for it. `--json` lists it under
`set_aside`, absent where nothing is.

## 7. Setting one

`ephor deadline <ID> [--project <PROJECT>] [--soft <WHEN>] [--hard <WHEN>] [--json]`
sets, sets aside or clears one or both deadlines of the matter whose feed id is
`<ID>`. At least one of `--soft` and `--hard` is given. It writes the reader's
deadlines and nothing else ([§FS-022-deadlines.5](FS-022-deadlines.md#5-the-readers-deadlines-are-kept-on-this-machine)), and answers with one sentence, the
same one `D` puts on the status line; `--json` prints it as an `outcome`
([§FS-011-command-line.7](FS-011-command-line.md#7---json-is-the-same-answer-not-a-second-one)). `ephor deadline --help` lists the forms of a `<WHEN>`
([§FS-022-deadlines.7.1](FS-022-deadlines.md#71-how-a-time-is-written)), and a `<WHEN>` that begins with `-` is taken as the value
it is, never as an option.

**An id two projects report is refused, not guessed.** Two projects may each
report a matter under one id, and each keeps its own deadlines for it
([§FS-022-deadlines.5](FS-022-deadlines.md#5-the-readers-deadlines-are-kept-on-this-machine)). `ephor deadline` then acts on neither, and says which
projects report it and how to name one:
`'<id>' names a matter in alpha and in beta; say which with --project alpha or --project beta`.
So it does where no feed reports the id and two projects keep a deadline under
it. `--project <PROJECT>` names the project whose matter it is, and the rest
of the move is that matter's. `D` needs no such word: the row it is asked on is one
project's matter, and the move is made on that one
([§FS-022-deadlines.8.2](FS-022-deadlines.md#82-d-on-any-row-that-is-a-matter)).

### 7.1 How a time is written

`<WHEN>` is one token:

| Written | Means |
| --- | --- |
| `2026-12-10` | 23:59:59 that day, on the reader's clock |
| `2026-12-10T17:00` (or `T17:00:00`) | that time, on the reader's clock |
| `2026-12-10T17:00:00Z`, `2026-12-10T17:00:00+01:00` | that instant |
| `3d`, `+3d`, `12h`, `2w`, `90m` | that long from now |
| `none` | set aside what the source states ([§FS-022-deadlines.2.4](FS-022-deadlines.md#24-none-sets-aside-what-the-source-said-until-it-says-another-time)) |
| `clear` | take the reader's word back |

Every form is written in full: a four-digit year, and the month, the day, the
hour, the minute and the second in two digits each, with no 60th second. A
time outside the years 0001 to 9999 does not read, whether typed or reached by
a length, and a length takes one `+` at most and no `-`. What a length
reaches is cut to the second, as every deadline is ([§FS-022-deadlines.1](FS-022-deadlines.md#1-two-deadlines)).
Anything else is refused:
`'<text>' is not a time ephor reads: write a date (2026-12-10), a date and time (2026-12-10T17:00), an instant with its offset, a length from now (3d, 12h, 2w), none or clear`.
A time on the reader's clock that the clock skips, in the hour a change to
summer time leaves out, is refused the same way, naming the gap; one the clock
passes twice takes the earlier. A time is read as the clock shows it, at the
very edge of a change too: the first minute the clock skips is refused, and
the minute after the hour it repeats is not read an hour early. A time already
past is accepted, and the answer says how long ago it was.

### 7.2 What is refused, and what is said

| Case | Answer |
| --- | --- |
| the id names no matter in the feed and no deadline kept | refused: `no matter '<id>' in the feed, and no deadline kept for it`; with `--project`, `no matter '<id>' in the feed of <project>, and no deadline kept for it` |
| the id names a matter in more than one project, or more than one project keeps a deadline under it, and no `--project` says which | refused: `'<id>' names a matter in alpha and in beta; say which with --project alpha or --project beta` |
| the matter is not in the feed, and a deadline is kept for it | only `clear` is taken; anything else: `'<title>' is not in the feed; its deadline can only be cleared` |
| the matter is finished | only `clear` is taken; anything else: `'<title>' is finished, and a finished matter has no deadline` |
| a time | `soft deadline of '<title>' set to Dec 8 23:59 (in 5d)`, then `; the source says Dec 20 23:59` where the source states another time, then `; the soft deadline is after the hard one` where it is |
| `none`, and the source states one | `hard deadline of '<title>' set aside; the source says Dec 20 23:59, and will be heard again if it says another time` |
| `none`, and the source states none | `the source states no hard deadline for '<title>'; yours was cleared`, or `; there was nothing to clear` |
| `none`, and the source states one that does not read | `the source states a hard deadline ephor cannot read ('next tuesday') for '<title>'; there is nothing to set aside`, then `, and yours was cleared` where there was a word of the reader's |
| `clear` | `your hard deadline of '<title>' cleared; the source's stands: Dec 20 23:59`, or `; it has none now`; on a finished matter `; '<title>' is finished, and a finished matter has no deadline` ([§FS-022-deadlines.1](FS-022-deadlines.md#1-two-deadlines)) |

Times are said on the reader's clock. Where both deadlines are given, both
sentences are said, soft first. A refusal about a matter that exists is an
answer that did not succeed; an id that names nothing, or more than one matter,
is an error. Each exits `1`, and under `--json` is an `outcome` that did not
succeed.

## 8. The Timing page

`T` opens the Timing page from every screen, and `T` or `esc` closes it,
back to the screen it was opened over. Opened over the board, the burn page or
the Monitors page, it takes that page's place, as each of those takes the
other's, so closing it comes back to the screen that page was opened over. It
shows the timing reading ([§FS-022-deadlines.6](FS-022-deadlines.md#6-the-timing-reading)) as the command prints it, under the
same header, the id lines left out. It reads again when it is opened, the
reader's deadlines included, so a deadline set with `ephor deadline` elsewhere
is on it; after a `D`; after a refresh lands; when the next crossing comes,
under the Monitors page too; and once a minute, so how long is left ages and a
deadline that passes while it is open is seen to pass.

### 8.1 Its keys

`j` and `k`, or the arrows, move over the rows and the lines of what is set
aside ([§FS-022-deadlines.6.5](FS-022-deadlines.md#65-what-the-reader-set-aside)), and the page scrolls so the heading of the cursor's
group is in view on its first row, and the notes after the table on the last.
Where the page has no room for all of that, it keeps the cursor's row in view,
at the same place from one frame to the next. `enter` opens the matter as the
overview does, and `esc` from the matter comes back to the page with the
cursor on the same row; a row that is not in the feed says
`not in the feed; D, then hard clear or soft clear, takes its deadline away`. `D` asks for a deadline
([§FS-022-deadlines.8.2](FS-022-deadlines.md#82-d-on-any-row-that-is-a-matter)). `r` fetches what the sources have now, as on the overview,
and the page reads again when the fetch lands. `esc` or `T` closes the page.

### 8.2 `D` on any row that is a matter

`D` asks for the deadline of the matter on the row under the cursor, on the
overview, on the Waiting screen's rows that are a matter, and on the Timing
page. The prompt is titled `deadline of <title>`, opens holding what is in
force, each time written on the reader's clock so that it reads back as the
same instant (`hard 2026-12-10` for the end of a day,
`soft 2026-12-08T17:00`, both pairs where both stand), and `none` for a
deadline the reader set aside (`hard none`), so that `clear` written over it
takes the setting-aside back. It reads one
line of one or two pairs, `soft <when>` and `hard <when>`, in either order, each
`<when>` written as [§FS-022-deadlines.7.1](FS-022-deadlines.md#71-how-a-time-is-written) says. Where the time on the
reader's clock would not read back as the same instant, as in the second pass
of an hour the clock repeats, it is written with its offset
(`soft 2027-10-31T02:30:00+01:00`). On a row not in the feed the prompt opens
holding `hard clear`, `soft clear` or both, for what is kept, the one change
such a row takes ([§FS-022-deadlines.5.3](FS-022-deadlines.md#53-a-matter-that-leaves-the-feed-keeps-its-entry)).

A pair sent as the prompt opened holding it is not the reader's word: it is
left out of what is set, so a deadline the source states stays the source's
and a deadline already put away is not moved. A line left as it opened says
`nothing changed` on the status line and writes nothing. A line that does not
read opens the prompt again with the line kept, and says why on the status
line. The answer is the sentence of [§FS-022-deadlines.7.2](FS-022-deadlines.md#72-what-is-refused-and-what-is-said), on the status line.
The move is made on the row's own matter, in the row's project, so where
another project reports a matter under the same id, `D` neither asks which nor
reaches the other one ([§FS-022-deadlines.7](FS-022-deadlines.md#7-setting-one)).

## 9. Where else a deadline shows

- **The row.** On the overview, in `ephor feed` and in `ephor status <project>`,
  a matter with a standing carries one phrase after its title:
  `hard deadline passed 2d ago`, `hard deadline in 2d`,
  `soft deadline passed 3h ago`, `soft deadline in 5d`, how long rounded as a
  row of the timing reading rounds it ([§FS-022-deadlines.6.1](FS-022-deadlines.md#61-rows-and-their-order)). It is red where
  the matter is pressing, yellow where its soft deadline passed, and dim where
  it is ahead; on a terminal its colour ends without ending the bold of a row
  that waits.
- **The order.** On the overview, a category puts what waits and what is due
  first ([§FS-003-feed-categories.6](FS-003-feed-categories.md#6-inside-a-category-what-waits-comes-first-then-what-is-due)). `ephor feed` keeps its order, newest
  first.
- **Waiting.** The overview line says how many matters are due
  ([§FS-019-waiting.3](FS-019-waiting.md#3-the-header-and-the-overview-line)).
- **The machine forms.** `ephor feed --json`, under `raw.deadline`, and the
  `EPHOR_RAW` a program is handed, under `deadline` at its top, carry what is in
  force and whose word it is:
  `{"soft": {"at": "2026-12-08T23:59:59Z", "by": "source"}, "hard": {"at": "2026-12-10T22:59:59Z", "by": "reader"}}`,
  either deadline absent where none is in force, and the whole key absent where
  neither is.
- **The work.** A brief and a program are told the deadlines in force
  ([§FS-005-dispatch.8.2](FS-005-dispatch.md#82-the-deadline-in-force-is-carried-too), [§FS-006-project-interface.3](FS-006-project-interface.md#3-a-summons-environment-in-exit-code-and-answer-out)).
- **The doctor.** `ephor doctor` says how many deadlines are kept and where
  ([§FS-010-doctor.3](FS-010-doctor.md#3-two-passes-the-site-and-ephor-itself)).
