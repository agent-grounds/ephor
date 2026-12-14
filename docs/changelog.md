# Changelog

Records every notable change to `ephor`. Versions follow semver
([§FS-002-release](functional-spec/FS-002-release.md#fs-002-release-ephor-releases-from-a-tag-and-the-release-writes-its-changelog-from-the-pull-requests-it-ships));
the **latest release is inline** in this file, and **older releases live
one-per-file under `docs/changelog/`** so a reader — human or agent — only
loads the history they ask for.

## 1. Conventions

### 1.1 The release writes its own section

Nobody writes this file before a release, by hand or by agent, and no change
edits it. A release lists the pull requests merged on `main` since the previous
`vX.Y.Z` tag — every one before the first release — that touched more than
documentation and CI, one line each, newest first:
`- [<title>](<url>) (PR #N)`. The title is the pull request's own, so the
title a change merges with is its line in the release
([§FS-002-release.1.3](functional-spec/FS-002-release.md#13-the-release-lists-the-pull-requests-merged-since-the-previous-tag-and-every-one-of-them)).

### 1.2 Compatibility notices

From the second release on, a published schema that lost or changed a field
since the previous tag is noticed under `### Compatibility notices`, after the
list: a removed property by its JSON Pointer, a changed constraint with its old
and new value and the commit that changed it
([§FS-002-release.1.4](functional-spec/FS-002-release.md#14-compatibility-notices-from-the-previous-tag-onwards)).

### 1.3 Progressive discovery

Only the most recent release is inline. When a new release ships, the previous
one moves whole to `docs/changelog/<version>.md`, and a one-line link is added
under [§3 Older releases](#3-older-releases).

## 2. [0.1.0] — 2026-12-14

- [Name the example projects and forges in tests and docs with placeholders, so the tree carries no word the publication gate refuses](https://github.com/agent-grounds/ephor/pull/307) (PR #307)
- [Carry a matter's state and whether it needs a response on each New row of the Waiting screen, after the title as \`ephor feed\` prints them, on the screen, in \`ephor waiting\` and as \`state\` and \`needs\_response\` in \`waiting --json\` and \`waiting\_new\`](https://github.com/agent-grounds/ephor/pull/303) (PR #303)
- [Give a forge source's explicit \`command\` the inline-arguments remedy only when it could not be started, so one that was reached and then failed reads as its own failure](https://github.com/agent-grounds/ephor/pull/298) (PR #298)
- [Name the commit a dev build was built from in \`ephor --version\`, as \`+\<ten hex\>\[.dirty\]\` build metadata from the tree's own git or \`EPHOR\_BUILD\_COMMIT\`, while a release prints exactly its version](https://github.com/agent-grounds/ephor/pull/299) (PR #299)
- [Read a runner's refusal by one rule on every path, so the owner transition, the review read of a gate's machine and the live-run check carry one line with the cause instead of the raw report](https://github.com/agent-grounds/ephor/pull/286) (PR #286)
- [Drop a wrapped warning's or help line's indented continuation along with it, so the second half of a runner's warning no longer leads the refusal ephor reads back](https://github.com/agent-grounds/ephor/pull/285) (PR #285)
- [Add \`ephor refresh \<project\> --branch \<b\>\`, which asks a forge only for that branch's pull requests, their threads and gate, and keeps the answer as a branch history that leaves the project's age alone](https://github.com/agent-grounds/ephor/pull/280) (PR #280)
- [Read a runner's refusal back through every line that says anything, held to one marked line, so \`work lay\` names a validation report's first problem instead of only its heading and place](https://github.com/agent-grounds/ephor/pull/281) (PR #281)
- [Say a live run with nothing it can do is paused, on what, and when it next looks](https://github.com/agent-grounds/ephor/pull/275) (PR #275)
- [Draw ephor tui at once and say what it is reading while the session loads](https://github.com/agent-grounds/ephor/pull/274) (PR #274)
- [Read the numbers a repository declares on their own cadence, keep them, draw them, and make a drop a matter](https://github.com/agent-grounds/ephor/pull/273) (PR #273)
- [fix: settle runtime gate fixtures before executing them](https://github.com/agent-grounds/ephor/pull/272) (PR #272)
- [Answer a prepared gate in its own form, say what Waiting's gates hold, and add ephor guide](https://github.com/agent-grounds/ephor/pull/270) (PR #270)
- [Open ephor on a Waiting screen, and process a new matter where it is shown](https://github.com/agent-grounds/ephor/pull/269) (PR #269)
- [fix: keep rhei's own task bookkeeping, budgetTicketId included, out of meta and its drop notes](https://github.com/agent-grounds/ephor/pull/268) (PR #268)
- [fix: explain empty managed branch selections](https://github.com/agent-grounds/ephor/pull/266) (PR #266)
- [feat: let refresh ask one source or one of its capabilities](https://github.com/agent-grounds/ephor/pull/264) (PR #264)
- [fix: show the task held by a live workflow run](https://github.com/agent-grounds/ephor/pull/262) (PR #262)
- [fix: let work states answer for a project and name the projects that override the site's machine](https://github.com/agent-grounds/ephor/pull/261) (PR #261)
- [fix: show person waits and current steps in work status](https://github.com/agent-grounds/ephor/pull/260) (PR #260)
- [feat: retire a finished matter's leftover work into an archive](https://github.com/agent-grounds/ephor/pull/256) (PR #256)
- [fix: keep every answer from repeated provider blocks](https://github.com/agent-grounds/ephor/pull/255) (PR #255)
- [fix: refresh GitHub issues with fewer conversation requests](https://github.com/agent-grounds/ephor/pull/254) (PR #254)
- [fix: show provider failures without repeating invocation payloads](https://github.com/agent-grounds/ephor/pull/251) (PR #251)
- [fix: warn when displayed feeds trail newer local caches](https://github.com/agent-grounds/ephor/pull/248) (PR #248)
- [Ask whether a rebase hand-over would be taken before replaying, so a refused one leaves no conflict standing](https://github.com/agent-grounds/ephor/pull/247) (PR #247)
- [A finished blocked verdict reads as finished and its reason opens from work review](https://github.com/agent-grounds/ephor/pull/246) (PR #246)
- [fix: work reads only a poll's own waiting\_on: key, so a machine poll with a note in a comment counts as polling](https://github.com/agent-grounds/ephor/pull/241) (PR #241)
- [fix: doctor's self pass hands none of git's repository variables to what it starts, so a commit hook runs it as a shell does](https://github.com/agent-grounds/ephor/pull/240) (PR #240)
- [The suite takes ephor's own flag spellings off every ephor it starts](https://github.com/agent-grounds/ephor/pull/239) (PR #239)
- [fix: the suite takes git's repository variables off every git it starts, so a commit hook runs it as CI does](https://github.com/agent-grounds/ephor/pull/234) (PR #234)
- [feat: work.max\_active frees a live root that is only waiting on a gate or on a poll longer than a minute](https://github.com/agent-grounds/ephor/pull/231) (PR #231)
- [fix: a feed read from a cache past its TTL says so](https://github.com/agent-grounds/ephor/pull/228) (PR #228)
- [fix: workflow hand advice explains recovery and agent-only picks](https://github.com/agent-grounds/ephor/pull/227) (PR #227)
- [fix: standing measurements overlap and the first screen loads once](https://github.com/agent-grounds/ephor/pull/224) (PR #224)
- [fix: work forget says which of a matter's plans stay and which were already gone](https://github.com/agent-grounds/ephor/pull/222) (PR #222)
- [A red watched branch is a row of its own](https://github.com/agent-grounds/ephor/pull/220) (PR #220)
- [A send the carrier refused ends as not sent](https://github.com/agent-grounds/ephor/pull/219) (PR #219)
- [A title places a matter only on a declared branch it names whole](https://github.com/agent-grounds/ephor/pull/218) (PR #218)
- [chore: move the grund pin to 0.18.0 and migrate grund.toml to config version 2](https://github.com/agent-grounds/ephor/pull/214) (PR #214)
- [feat: review and advance human gates from matters](https://github.com/agent-grounds/ephor/pull/212) (PR #212)
- [fix: retry the release fixture's git on git's macOS transient, and only it](https://github.com/agent-grounds/ephor/pull/209) (PR #209)
- [test: a pipe end leaked into a sweep no longer fails the concurrent-sweeps capacity check on macOS](https://github.com/agent-grounds/ephor/pull/208) (PR #208)
- [feat: a stale draft is shown against what moved since it was drafted, and offers a new draft or your own words](https://github.com/agent-grounds/ephor/pull/205) (PR #205)
- [fix: a recipe asked for by name and not offered says why](https://github.com/agent-grounds/ephor/pull/207) (PR #207)
- [feat: a registry row refuses or replaces each identity hint by writing the list](https://github.com/agent-grounds/ephor/pull/204) (PR #204)
- [feat: a source the site declares private keeps its work in the person's root and out of every sweep](https://github.com/agent-grounds/ephor/pull/201) (PR #201)
- [feat: a registry row claims a conversation source as its fallback home](https://github.com/agent-grounds/ephor/pull/200) (PR #200)
- [feat: name the files on a message, and fetch none of them](https://github.com/agent-grounds/ephor/pull/199) (PR #199)
- [feat: a conversation is settled at its source by the reader's own move](https://github.com/agent-grounds/ephor/pull/198) (PR #198)
- [fix: a drafted reply keeps the message it answered, and a send is saved before the forge is called](https://github.com/agent-grounds/ephor/pull/197) (PR #197)
- [fix: read numeric repository references in conversation text](https://github.com/agent-grounds/ephor/pull/196) (PR #196)
- [fix: refuse unsupported forge command overrides](https://github.com/agent-grounds/ephor/pull/187) (PR #187)
- [feat: an issue source follows every open issue in its repositories](https://github.com/agent-grounds/ephor/pull/185) (PR #185)
- [spec: the release writes its changelog from the pull requests it ships](https://github.com/agent-grounds/ephor/pull/183) (PR #183)
- [fix: omit the deprecated States declaration from fresh work plans](https://github.com/agent-grounds/ephor/pull/182) (PR #182)
- [fix: a registry the schema refuses is refused whole](https://github.com/agent-grounds/ephor/pull/177) (PR #177)
- [fix: an issue nobody holds is laid as work, not as an answer](https://github.com/agent-grounds/ephor/pull/175) (PR #175)
- [spec: a root waiting on a person is passed over, not started](https://github.com/agent-grounds/ephor/pull/174) (PR #174)
- [fix: a verb's help says which global flags it refuses](https://github.com/agent-grounds/ephor/pull/173) (PR #173)
- [fix: work sync passes its trailing runner arguments to the runs its sweep starts](https://github.com/agent-grounds/ephor/pull/172) (PR #172)
- [fix: a fence an embedded text leaves open is closed at the end of the text](https://github.com/agent-grounds/ephor/pull/170) (PR #170)
- [fix: a report fences git's words in a run they cannot close](https://github.com/agent-grounds/ephor/pull/169) (PR #169)
- [spec: a project nobody has asked yet prints null counts, and its shape says so](https://github.com/agent-grounds/ephor/pull/168) (PR #168)
- [feat: a passed-over row names its hold as data](https://github.com/agent-grounds/ephor/pull/165) (PR #165)
- [feat: no change is asked for a changelog entry; the release section is written before each release](https://github.com/agent-grounds/ephor/pull/157) (PR #157)
- [feat: a chat conversation reaches the feed through a forge that answers messages, under the project that claims its room](https://github.com/agent-grounds/ephor/pull/155) (PR #155)
- [feat: an idle checkout gives back what its builds took, through the project's own clean verb](https://github.com/agent-grounds/ephor/pull/154) (PR #154)
- [fix: a pending changelog entry is a file of its own, so two pull requests never conflict in the changelog](https://github.com/agent-grounds/ephor/pull/153) (PR #153)
- [fix: a branch pushed to a fork is read against its copy there](https://github.com/agent-grounds/ephor/pull/152) (PR #152)
- [fix: a fence in a ticket body closes only where the plan language closes it](https://github.com/agent-grounds/ephor/pull/151) (PR #151)
- [fix: a branch quoted in an issue's comments is not the issue's own](https://github.com/agent-grounds/ephor/pull/150) (PR #150)
- [fix: the pinned grund and the blocks it writes are one pairing](https://github.com/agent-grounds/ephor/pull/146) (PR #146)
- [fix: a replay reaches a terminal as prose, and a skipped row still declares](https://github.com/agent-grounds/ephor/pull/147) (PR #147)
- [fix: a carry-over rewrites the references the runtime reads, and moves what the stem names](https://github.com/agent-grounds/ephor/pull/144) (PR #144)
- [fix: a checkout report reaches a terminal as prose and a file as markdown](https://github.com/agent-grounds/ephor/pull/133) (PR #133)
- [fix: the changelog gate asks for a bullet at the push, and the release writes the number](https://github.com/agent-grounds/ephor/pull/140) (PR #140)
- [fix: two matters that read down to one slug are two plans, not one record](https://github.com/agent-grounds/ephor/pull/137) (PR #137)
- [fix: a plan ephor caused to exist is not one of the project's own tasks](https://github.com/agent-grounds/ephor/pull/138) (PR #138)
- [fix: work a workflow laid is the matter's work, so no sweep untracks it](https://github.com/agent-grounds/ephor/pull/135) (PR #135)
- [feat: the organization reaches every summons and every ticket](https://github.com/agent-grounds/ephor/pull/136) (PR #136)
- [feat: carry what a store says about one task into the matter](https://github.com/agent-grounds/ephor/pull/130) (PR #130)
- [fix: the acting sweep heads each root by the outcome it reached](https://github.com/agent-grounds/ephor/pull/134) (PR #134)
- [feat: a matter's own id as a name, so a project's own tasks get a checkout each](https://github.com/agent-grounds/ephor/pull/129) (PR #129)
- [fix: the checkout a project declared makes every branch workspace](https://github.com/agent-grounds/ephor/pull/128) (PR #128)
- [feat: a brief may be kept in the file that owns it](https://github.com/agent-grounds/ephor/pull/124) (PR #124)
- [feat: a recipe the projects of one organization share](https://github.com/agent-grounds/ephor/pull/123) (PR #123)
- [feat: admit work that needs several pools at once whole](https://github.com/agent-grounds/ephor/pull/116) (PR #116)
- [fix: resolve picker hands per entry](https://github.com/agent-grounds/ephor/pull/112) (PR #112)
- [fix: follow Cargo target paths in parity checks](https://github.com/agent-grounds/ephor/pull/110) (PR #110)
- [fix: enforce summons observation deadlines](https://github.com/agent-grounds/ephor/pull/109) (PR #109)
- [work: a recipe can ask for its own sweep, and say how often](https://github.com/agent-grounds/ephor/pull/104) (PR #104)
- [Select on assignees and labels](https://github.com/agent-grounds/ephor/pull/99) (PR #99)
- [feat: support the remote reader](https://github.com/agent-grounds/ephor/pull/105) (PR #105)
- [feat: place work per recipe and entry](https://github.com/agent-grounds/ephor/pull/101) (PR #101)
- [fix: read Rhei directory-workspace task plans](https://github.com/agent-grounds/ephor/pull/103) (PR #103)
- [fix: preserve work-sync runs past the oneshot](https://github.com/agent-grounds/ephor/pull/97) (PR #97)
- [fix: refuse repeated workflow action laying](https://github.com/agent-grounds/ephor/pull/96) (PR #96)
- [fix: retain custom-status answer activity](https://github.com/agent-grounds/ephor/pull/94) (PR #94)
- [fix: make named-run refusal precedence one decision](https://github.com/agent-grounds/ephor/pull/91) (PR #91)
- [rebase: sweep every idle checkout onto main, and say how far behind one is](https://github.com/agent-grounds/ephor/pull/89) (PR #89)
- [work: rest a root whose runs advance nothing, and let a driver exclude one](https://github.com/agent-grounds/ephor/pull/88) (PR #88)
- [work: work run --item reaches a matter's whole work, and names what it refuses](https://github.com/agent-grounds/ephor/pull/87) (PR #87)
- [checkout: say what --from takes, and pin it with a scenario](https://github.com/agent-grounds/ephor/pull/86) (PR #86)
- [Hold a mutating sweep above one project and report what it would do](https://github.com/agent-grounds/ephor/pull/61) (PR #61)
- [Name agent-grounds as the owner of grund as well](https://github.com/agent-grounds/ephor/pull/85) (PR #85)
- [Name agent-grounds as the owner of ephor, fissile and rhei](https://github.com/agent-grounds/ephor/pull/84) (PR #84)
- [work: workflow listing failures are not empty registries](https://github.com/agent-grounds/ephor/pull/83) (PR #83)
- [github: a full issue question fails instead of hiding work](https://github.com/agent-grounds/ephor/pull/82) (PR #82)
- [Respect GitHub issue dependencies in work dispatch](https://github.com/agent-grounds/ephor/pull/80) (PR #80)
- [work+doctor+repo: tool configuration has a home, and .agents/ is its deprecated one](https://github.com/agent-grounds/ephor/pull/75) (PR #75)
- [work: a ceiling on what unattended work may spend, read from what burn measured](https://github.com/agent-grounds/ephor/pull/74) (PR #74)
- [work: a pin may name alternates, and reported headroom vetoes a spent pool](https://github.com/agent-grounds/ephor/pull/73) (PR #73)
- [work: dispatch autoruns receive this invocation's runner arguments](https://github.com/agent-grounds/ephor/pull/70) (PR #70)
- [Let refresh accept repeated --project selectors alongside positional projects](https://github.com/agent-grounds/ephor/pull/69) (PR #69)
- [checkout+rebase: a given value is used or refused, and the workspace is settled before anything is made](https://github.com/agent-grounds/ephor/pull/68) (PR #68)
- [Enforce one live run per checkout, at every place a run starts](https://github.com/agent-grounds/ephor/pull/62) (PR #62)
- [Add a burn reading: the token spend of this machine, as a page and a command](https://github.com/agent-grounds/ephor/pull/60) (PR #60)
- [Let a work root reach above the project to its organization, and find what lands there](https://github.com/agent-grounds/ephor/pull/59) (PR #59)
- [Honour a scope selector or refuse it by name, never ignore it](https://github.com/agent-grounds/ephor/pull/58) (PR #58)
- [docs/functional-spec: keep file-size limits in fissile config](https://github.com/agent-grounds/ephor/pull/57) (PR #57)
- [Bound the work an agent is doing apart from the roots in flight](https://github.com/agent-grounds/ephor/pull/56) (PR #56)
- [Give autorun capacity an organization tier between the site and each project](https://github.com/agent-grounds/ephor/pull/54) (PR #54)
- [Open the next patch as a dev version after each release](https://github.com/agent-grounds/ephor/pull/53) (PR #53)
- [work: skip branch templates a matter cannot fill](https://github.com/agent-grounds/ephor/pull/51) (PR #51)
- [work: let empty execution targets resolve to nobody](https://github.com/agent-grounds/ephor/pull/50) (PR #50)
- [work: load workflow values files](https://github.com/agent-grounds/ephor/pull/49) (PR #49)
- [work: explain how model-carrying hands are configured](https://github.com/agent-grounds/ephor/pull/48) (PR #48)
- [work: exempt the project's main branch from a matter's own placement](https://github.com/agent-grounds/ephor/pull/40) (PR #40)
- [work: mint branches for shipped implement recipes](https://github.com/agent-grounds/ephor/pull/38) (PR #38)
- [work: keep workflow dry runs from writing destinations](https://github.com/agent-grounds/ephor/pull/29) (PR #29)
- [A workflow entry may ask to run itself, and what it lays down is due like any other work](https://github.com/agent-grounds/ephor/pull/28) (PR #28)
- [Measure every file against the budget its reader sets, and gate on it](https://github.com/agent-grounds/ephor/pull/23) (PR #23)
- [Autorun sweeps cap live work globally and per project](https://github.com/agent-grounds/ephor/pull/25) (PR #25)
- [ephor work dispatch orders by a ranking file and bounds with --limit](https://github.com/agent-grounds/ephor/pull/24) (PR #24)
- [ephor work offers names the recipe and field a selector refused](https://github.com/agent-grounds/ephor/pull/22) (PR #22)
- [Tests split into an integration home, and e2e moves under tests/](https://github.com/agent-grounds/ephor/pull/18) (PR #18)
- [An entry that hands work over mints the branch its work belongs on](https://github.com/agent-grounds/ephor/pull/13) (PR #13)
- [A branch the forge has no copy of is checked out as published nowhere, not tracked](https://github.com/agent-grounds/ephor/pull/8) (PR #8)
- [Work nobody has to start starts itself, and the row says what a run has in hand](https://github.com/agent-grounds/ephor/pull/6) (PR #6)
- [A workflow's inputs are answered on one screen, and what has a known set is chosen from it](https://github.com/agent-grounds/ephor/pull/5) (PR #5)
- [What is going is shown where it could start, a run starts beneath the screen, and a window is a bound opener](https://github.com/agent-grounds/ephor/pull/4) (PR #4)
- [Every ability the screen holds is a command, and every answer has a machine form](https://github.com/agent-grounds/ephor/pull/2) (PR #2)

## 3. Older releases

_None yet._
