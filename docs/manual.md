# The ephor manual

ephor watches over every project you work on, and hands the work it finds to
an agent runtime.

It has two halves, and they are one loop. The **watch** aggregates what is
happening across your projects — pull requests, gates, issues, conversations,
whatever a shell command wants to say — into one inbox that is worth believing
when it says there is nothing to do. The **work** hands any of it to
[rhei](https://github.com/agent-grounds/rhei) as a ticket carrying everything the
watch already knew, and then keeps the ledger: what is being done, what it
reached, and whether the item has moved since.

This manual is the whole surface. [README.md](../README.md) is the tour;
[the functional specification](functional-spec/) is why each of these behaves
the way it does, and every `§ID` here points into it.

---

## Contents

1. [Install and first run](#1-install-and-first-run)
2. [The vocabulary](#2-the-vocabulary)
3. [The registry — `workspaces.json`](#3-the-registry--workspacesjson)
4. [The feed — `status.json`](#4-the-feed--statusjson)
5. [Providers](#5-providers)
6. [The inbox](#6-the-inbox)
7. [Actions](#7-actions)
8. [Work](#8-work)
9. [Burn — what this machine is spending](#9-burn--what-this-machine-is-spending)
10. [Automation](#10-automation)
11. [Extending ephor](#11-extending-ephor)
12. [Reference](#12-reference)
13. [Troubleshooting](#13-troubleshooting)
14. [Monitors — the numbers a project is watched by](#14-monitors--the-numbers-a-project-is-watched-by)
15. [Time — what is due, and by when](#15-time--what-is-due-and-by-when)

---

## 1. Install and first run

```bash
just install            # cargo install --path . → ~/.cargo/bin/ephor
just link-skills        # link ai/skills/* into the global agent skill dirs

mkdir -p ~/.config/ephor
cp config/workspaces.example.json ~/.config/ephor/workspaces.json
cp config/status.example.json     ~/.config/ephor/status.json
```

Then edit both, and:

```bash
ephor validate      # the registry parses, and its paths exist
ephor refresh       # fetch everything into the cache
ephor tui           # read it
```

ephor needs nothing else running. It has no daemon, no database, and no
network service of its own: everything it knows lives in three JSON files it
reads and one directory it writes.

### 1.1 The two configuration files

| File | Holds |
|---|---|
| `~/.config/ephor/workspaces.json` | the **registry**: your organizations, projects, checkouts, branches |
| `~/.config/ephor/status.json` | the **feed**: which providers watch which project, plus actions and work recipes |

Both are yours and neither belongs in a repository — they name your employer's
hosts and accounts ([§FS-001-forge-interface.5](functional-spec/FS-001-forge-interface.md#5-no-site-specific-data-in-the-repository)).
The repository carries `config/*.example.json` only.

There is a third place facts can live, and it is not yours: the **checkout**
itself — an `ephor.json` a project chose to write (§4.2.1) and the well-known
names it carries anyway. Every fact the interface uses lives in exactly one of
the three, and one order resolves them all
([§FS-006-project-interface.1](functional-spec/FS-006-project-interface.md#1-the-three-homes)):

| Home | Holds | Example |
|---|---|---|
| the **registry row** | description and identity: where the forest is, how a branch becomes a workspace, what the project's matters are recognized by | `root`, `branch_root_template`, `territory` |
| **site configuration** | operational bindings: which command fills which verb, which runtime runs work, your actions and recipes | `providers`, `checkout`, `work.runner` |
| the **checkout** | what the project says (`ephor.json`) and the conventions it carries for its own sake | `checks`, `ci`, `./check.sh`, `panta/` |

**Site configuration over manifest over probe**
([§REQ-001-boundary.2](requirements/REQ-001-boundary.md#2-three-homes-one-resolution-order)):
a probe is a default, a manifest is the project declaring what probing would
have guessed, and you always have the last word.

### 1.2 Resolution order

| What | Order |
|---|---|
| Registry | `--registry` → `$EPHOR_REGISTRY` → `~/.config/ephor/workspaces.json` → `$EPHOR_HOME/config/workspaces.json` |
| Schema | `--schema` → `$EPHOR_SCHEMA` → the copy embedded in the binary |
| Feed config | `$EPHOR_STATUS_CONFIG` → `~/.config/ephor/status.json` → `$EPHOR_HOME/config/status.json` |
| State | `$XDG_STATE_HOME/ephor` → `~/.local/state/ephor` |

`~` and `$VAR` / `${VAR}` are expanded in every path ephor reads from
configuration; an unknown variable is left as written rather than emptied.
Template paths inside the registry resolve relative to the registry file.

### 1.3 What ephor writes

Its state, in one directory:

```
~/.local/state/ephor/
  feed/<project>.json     one cache per project: items, per-provider status
  seen.json               unread tracking: item id → when you last read it
  work.json               the work ledger (§8)
  burn/<date>.json        five-minute token buckets, thirty days of them (§9)
  burn/cursors.json       how far each transcript has been read (§9.3)
  monitors/<project>/     each monitor's schedule, hold, episodes and readings (§14)
```

Deleting any of it is safe. The feed comes back on the next `ephor refresh`;
`seen.json` coming back empty means everything reads as unread once, a matter
whose passed deadline you had put away included (§15.4);
`work.json` coming back empty forgets which plans belong to which item, and
the plans themselves stay where they are; `burn/` coming back empty costs one
full scan of the transcripts it is built from. `monitors/` coming back empty
costs more, because ephor is the only keeper of what it held
([§FS-021-monitors.9.4](functional-spec/FS-021-monitors.md#94-what-deleting-the-store-loses)): each monitor's own history, so its graph starts
again (a repository's `points` survive, since the repository keeps them);
each schedule, so every monitor is due at once; and every hold count, every
open episode, and which answer owns a monitor read from the answer that
brings it. A monitor still down afterwards opens a new episode, which is a
new matter, and the old one's matter leaves the feed. The work laid on it
stays in the ledger.

Two things are not state, and are kept apart for that reason: the archive that
retiring moves a finished matter's leftover work into (§8.7.3), and the
deadlines you set yourself (§15.7).

```
~/.local/share/ephor/          $XDG_DATA_HOME/ephor
  archive/<project>/<item>/<stamp>/   one retirement: its record and what it moved
  deadlines.json                      the deadlines you set, one entry per matter
```

**The archive is not safe to delete.** Retiring moved those plans rather than
copying them, so the archive is the only copy, and the ledger's `retirements`
point into it. Delete one and its work rows say `retired; archive missing at
<path>`, and the work it held is gone. Neither is `deadlines.json`: a deadline
you typed is in no source and cannot be fetched again, so it lives in the data
directory beside the archive rather than in the state directory
([§FS-022-deadlines.5.1](functional-spec/FS-022-deadlines.md#51-in-the-data-directory-because-they-are-the-only-copy)).

---

## 2. The vocabulary

Eleven words, and the rest of the manual is about them.

**Organization** — a group of projects with a folder of checkouts, e.g.
*Foundation — `~/f`*. Only for grouping and for the inbox's top level.

**Project** — one thing you work on: an id, a display name, a **root**
directory, a main branch, and a list of branches. It is the unit everything
else is keyed by.

**Project type** — the shape a project's checkout has: which repositories live
under the root, at which paths, how they are updated, and what its `AGENTS.md`
should say. Several projects share one type.

**Branch workspace** — a checkout per branch, when a project has
`branch_root_template`. `{project_root}/{branch}` gives
`~/c/g/you/ABC-42-retry/` for branch `you/ABC-42-retry`, holding the whole
project's repositories at that branch. Projects without a template are one
checkout at the root.

**Provider** — one source of items in one project: `github-prs`,
`custom-status`, an external forge. It is configured per project; the same
provider may watch several projects with different settings.

**Item** — one thing in the feed. It has a stable `id`, a `kind`
(`pr`/`ci`/`issue`/`task`/`message`/`status`), an optional `role`
(`author`/`reviewer`), a title, a url, a state as its forge spells it, a
`needs_response` flag, a last-activity time, and a `raw` blob its provider
filled with whatever else it knows — conversation, gate, branch. ephor writes a
few keys of its own beside those, `awaits_reader: true` on each conversation
thread that waits on you among them, which is what the row's `📎N` reads.

**Gate** — a pull request's CI: job counts (passed / failed / running) per
repository the gate covers, plus, where the forge reaches a verdict of its own,
whether it blocks the merge and the reasons it gives. A gate is red when
something failed **or** the forge refuses.

**Category** — where an item lands in the inbox. Ephor's, never a provider's,
so every forge sorts the same way ([§FS-003-feed-categories](functional-spec/FS-003-feed-categories.md#fs-003-feed-categories-the-feed-sorts-itself-into-categories-and-finished-work-lands-in-recent)).

**Manifest** — the `ephor.json` a project may place at its forest root, saying
what it is called, how it is checked, how its gate is asked, where its tickets
are, and what it offers your menu. Offered, never required (§4.2.1).

**Recipe** — which items deserve work, and what the ticket asks for. Five ship;
you can add or replace any.

**Ticket** — one dispatch: a task inside a rhei plan, carrying the item's
dossier and the recipe's brief.

---

## 3. The registry — `workspaces.json`

The registry describes where your code is. ephor uses it to group the inbox, to
resolve the checkout an action runs in, and to place work.

```jsonc
{
  "organizations": [
    { "id": "acme", "name": "Acme", "root": "~/c/acme" }
  ],
  "project_types": [
    {
      "id": "monorepo",
      "layout": "monorepo",
      "repos": [
        { "id": "repo", "path": ".", "role": "Repository root",
          "required": true, "update_mode": "branch",
          "default_branch": "{branch}",
          "agents_description": "The repository root contains the full project." }
      ],
      "agents": {
        "template": "config/templates/root_agents.md.tmpl",
        "structure_intro": "This project uses a single repository root:",
        "summary_template": "This project root tracks `{display_name}` on `{branch}`."
      },
      "update_hooks": { "pre": ["fetch-all"], "post": ["reindex"] }
    }
  ],
  "hook_sets": [
    { "id": "fetch-all", "hooks": [ { "command": ["git", "fetch", "--all"], "cwd": "." } ] }
  ],
  "projects": [
    {
      "id": "widget",
      "organization": "acme",
      "type": "monorepo",
      "display_name": "Widget",
      "root": "~/c/acme/widget",
      "main_branch": "main",
      "branch_root_template": "{project_root}/{branch}",
      "tags": ["daily"],
      "release_branches": [ { "id": "widget-main", "branch": "main", "active": true } ],
      "branches": [
        { "id": "widget-retry", "branch": "you/ABC-42-retry", "ticket": "ABC-42", "active": true }
      ]
    }
  ]
}
```

### 3.1 Fields that matter most

| Field | Meaning |
|---|---|
| `projects[].root` | where the checkout is. Everything about a project resolves from here |
| `projects[].branch_root_template` | how a branch becomes a directory. Omit for a single-checkout project |
| `projects[].main_branch` | what branches are measured against ("N behind" in the inbox) |
| `projects[].branches[]` | the branches you have going: `id`, `branch`, `active`, and optionally `ticket` |
| `projects[].aliases` | other names this project answers to |
| `projects[].tags` | for `--tag` selection |
| `project_types[].repos[]` | the repositories under a root, their paths, and how `update` treats them (`update_mode: branch \| skip`) |
| `project_types[].agents` | how this project's root `AGENTS.md` is rendered |
| `hook_sets[]` | named command lists that `update` runs before and after |

`ticket` is optional: ephor infers a ticket key from the branch name when the
branch is named for one. The ticket is what links a feed item to a branch —
an item whose title or id contains `ABC-42` belongs to the branch that carries
that ticket.

### 3.2 Registry commands

```bash
ephor list                        # the table of registered projects
ephor validate                    # schema + semantics + the paths exist
ephor ensure-agents               # (re)render every root AGENTS.md
ephor update [--debug] [--skip-agents]
```

`update` walks each selected workspace: **pre hooks**, then per repository a
fetch / checkout / pull according to its `update_mode`, then **post hooks**,
then the root `AGENTS.md`. `--skip-agents` leaves the file alone; `--debug`
passes a debug flag through to hooks that declare `pass_debug`.

All four take the global scope selectors:

| Flag | Selects |
|---|---|
| `--workspace ID` | one project or derived workspace id, repeatable |
| `--tag TAG` | projects carrying a tag, repeatable |
| `--org ID` | one organization |

`validate`, `ensure-agents` and `update` also take `--all` — every branch
entry, not only the active ones. It is their own flag and goes after the verb,
because it asks about branch entries rather than about projects
([§FS-011-command-line.9](functional-spec/FS-011-command-line.md#9-a-scope-selector-is-honoured-or-refused)).

`update` and registry-mode `ensure-agents` say when an accepted scope selects
zero managed branch entries, naming the command and explaining that only
declared branch entries are managed. A project with empty `branches` and
`release_branches` contributes no workspace; its main checkout is not selected
implicitly and `update` leaves it alone. `--all` includes inactive branch
entries too, but does not add projects or their implicit main checkouts.
Entries may also be excluded by filters or inactivity, so a zero count need
not mean that no branches were declared. This empty outcome exits 0; `--json`
still prints only `{"count": 0, "updated": []}` or
`{"count": 0, "written": []}` respectively. Successful nonempty writes add no
prose outcome; repository and hook progress is unchanged. Existing scope refusals still refuse
([§FS-011-command-line.9.3](functional-spec/FS-011-command-line.md#93-an-empty-managed-branch-selection-is-said)).

The three selectors are declared once and reach every command's help, so every
command either honours them or refuses them by name with exit 2: no verb parses
a selector and changes nothing. The verbs that honour them are `list`,
`status`, `feed`, `refresh`, `mark-read`, `branches`, `tui`, `work list`, `work
dispatch`, `work sync`, `work run`, and these four. Everything else refuses, and
says which of the two reasons it is:

```console
$ ephor rebase --org foundation
ERROR: rebase does not take --org. rebase takes no scope selector: it is
about what it is given, not about a set of projects.

$ ephor doctor --org foundation
ERROR: doctor does not take --org. doctor takes no scope selector: it reads
every project the site is configured with and answers for the site itself,
not for a group the registry names.
```

`doctor`, `capabilities` and `operations` are the second kind: they read every
watched project, but what they answer is about the site rather than about a
group the registry names — `doctor --project P` and `ephor capabilities P` are
how one project is named to them.

A verb that refuses them still lists them in its help, because they are
global, and its help says that it refuses them in the words its refusal gives:
`ephor work lay --help` ends with "work lay does not take --workspace, --tag or
--org, though every command lists them. work lay takes no scope selector: …".
`validate`, `ensure-agents` and `feed` name their refusing form the same way
(`validate --manifest takes no scope selector: …`)
([§FS-011-command-line.9.1](functional-spec/FS-011-command-line.md#91-a-help-that-lists-a-selector-says-whether-the-verb-takes-it)).

A selection that comes out empty is refused rather than printed as an empty
reading, so a mistyped organization is a message rather than a quiet table —
and with the same exit 2, so one comparison tells a script that its scope was
refused.

### A sweep that writes reports first — `--act`

Which projects a verb reads is one question; what it writes in them is
another. Reading at any width is free, so a wide `status` is only a longer
table. Writing is not: **a mutating verb whose resolved scope names more than
one project reports what it would do and writes nothing, and acts only under
`--act`** ([§FS-011-command-line.10](functional-spec/FS-011-command-line.md#10-a-mutating-verb-above-one-project-reports-and-acts-under---act)).

```console
$ ephor work dispatch --org foundation
would open vjovanov/grund#172 init --dry-run detects same-version drift
  …
0 ticket(s) would be opened, 4 plan(s) would be laid down
Nothing was written: work dispatch reaches 4 projects, and above one it
reports what it would do. Pass --act to do it.
```

The four verbs it applies to are `work dispatch`, `work sync`, `work run` and
`work process --all`.
The report is each verb's own dry run — `work run`, which has none, prints the
work roots and the tickets it would run — and under `--json` it is that
reading with `gated` and `says` added to it.

`rebase` is the fourth, and it is counted differently:
**a verb whose pre-rule unit was narrower than one project is above the gate
the moment it sweeps, at any width.** One project resolved is not what
`ephor rebase --workspace <project>` did before the rule — one *checkout* was —
so the project count is not asked there
([§8.11.1](#8111-sweeping-every-idle-checkout-onto-main)). A `rebase` that
sweeps nothing is the one-checkout verb it was, outside this rule, and refuses
the flag by name like anything else the gate cannot fire on.

The width is what the scope *resolved* to, counted after `--project` and
`--item`. One project reached is what this command line always did, byte for
byte, and so is one matter: `--item` names a matter and not a sweep. A bare
sweep at a site watching one project is unchanged; a bare sweep at a site
watching four is a sweep over four, which is why
`systemd/ephor-work-sync.service` passes `--act` on the verbs it runs.

`--act` is global, beside the selectors, and refused by name with exit 2
wherever the gate cannot fire — including `update` and `ensure-agents`, which
rewrite every managed workspace their scope reaches and are deliberately
outside the gate for now. Their refusal says so rather than pretending they
sweep nothing. Every verb that refuses `--act` says so in its help too, and
`rebase` says the condition it takes it on
([§FS-011-command-line.10.1](functional-spec/FS-011-command-line.md#101-a-help-that-lists---act-says-whether-the-verb-takes-it)).

`ensure-agents` also renders an ad-hoc workspace that is in no registry:

```bash
ephor ensure-agents --type monorepo --root ~/tmp/scratch \
                    --display-name Scratch --var branch=main
```

---

## 4. The feed — `status.json`

```jsonc
{
  "defaults": {
    "ttl_seconds": 600,               // how old a cache may be before status refetches
    "provider_timeout_seconds": 30,   // per provider call
    "github_user": "you",             // skips one `gh api user` per refresh
    "recent_days": 7,                 // how long finished work stays under Recent
    "browser": "xdg-open",            // explicit opener; omit for automatic (§4.5)
    "window": "tmux",                 // where a program of its own runs (§8.16)
    "start_screen": "waiting",        // what `ephor tui` opens on: waiting or overview (§6)
    "deadline_near": "3d"             // how far ahead a hard deadline counts as near; 0h never (§15.3)
  },
  "sources": [ /* §4.3 — fetched once, placed by ephor */ ],
  "actions": [ /* §7 */ ],
  "work":    { /* §8 */ },
  "organizations": { /* §8 — the budget an organization's projects share */ },
  "projects": {
    "widget": {
      "providers": [ { "provider": "github-prs", "repos": ["acme/widget"], "reviews": true } ],
      "actions":   [ /* §7 */ ],
      "checkout":  { "command": "git worktree add \"$EPHOR_WORKSPACE\" \"$EPHOR_BRANCH\"" },
      "work":      { /* §8 */ }
    }
  }
}
```

Every block is validated strictly: an unknown key is an error, not a shrug, so
a typo fails at load instead of quietly doing nothing.

Only projects named under `projects` are watched. A project must also exist in
the registry — that is where its root and branches come from.

### 4.1 Commands

```bash
ephor refresh [PROJECT ...] [--source NAME [--only CAP] | --monitors-now] [--quiet]   # fetch into the cache
ephor status [PROJECT] [--refresh|--cached] [--max-age SECS] [--json] [--check]
ephor feed [--project P ...] [--unread] [--kind pr|ci|issue|task|message|status] [--json]
ephor mark-read PROJECT | --all | --id ITEM_ID [--kind K]   # --all: every watched project
ephor failures --item ID | --project P --source S --repo R (--number N | --branch B) [--json]
ephor rebase [--checkout DIR] [--project P] [--onto BRANCH | --upstream] [--item ID] [--dispatch] [--report PATH]
ephor checkout [--project P] [--branch B] [--item ID] [--from BRANCH] [--report PATH]
ephor capabilities [PROJECT] [--json]      # what a project can do, rung by rung
ephor doctor [--project P] [--skip-self|--self-only] [--json]
```

- **`refresh`** is the only command that fetches by default. It is what the
  timer runs. A scope selector narrows which projects it asks; the sources
  shared across the site ([§4.2](#42-shared-sources)) are fetched whatever the scope, and their
  findings are placed across the whole watch list — so a scoped run still
  rewrites the shared slot in an out-of-scope project's feed file
  ([§FS-011-command-line.9](functional-spec/FS-011-command-line.md#9-a-scope-selector-is-honoured-or-refused)). Placing them inside the scope instead would
  file what one of them found about another project under *unattributed*.

  `--source NAME` asks one source and nothing else: no other configured
  source, no task store, no other site source, and no headroom probe. Each
  selected project uses its own binding of that name where it has one, and the
  site's otherwise, the way `failures --source` does; a site source is fetched
  once and placed as a plain refresh places it. `--only CAP`, which needs
  `--source`, narrows a forge reached out of process to one of its five
  fetches — `pull-requests`, `branch-gates`, `issues`, `notices`, `messages` —
  and asks it of every block that declares it. A ticket registered on a branch
  a moment ago is then one `issues` call away from the feed:

  ```bash
  ephor refresh rhei --source gdev --only issues
  ```

  What the run did not ask keeps its reports and its times. A selected project
  that binds no such source, where the site has none either, is skipped and
  named. These are refused with exit `2` and the reason, before any data call
  is made: `--only` without `--source`; `--only` naming anything but the five
  fetches; `--only` on a native provider or a task store, which answer whole;
  `--only` on a source any selected project reaches through the site's
  binding, because a shared source is placed on all of its answer at once;
  `--only` on a capability none of the source's blocks declares; and a
  `--source` that nothing in scope binds. A plain `ephor refresh`, with
  neither flag, asks every source it asked before these flags existed, and
  reads each refreshed project's due monitors besides
  ([§FS-011-command-line.9.2](functional-spec/FS-011-command-line.md#92-a-refresh-narrowed-to-one-source-or-one-capability)).

  Reading those monitors runs a command several of them share once, and
  answers the project's `monitor` slot whatever one monitor's read found
  ([§FS-021-monitors.17.1](functional-spec/FS-021-monitors.md#171-one-answer-on-every-plain-refresh)). `ephor refresh [PROJECT ...] --monitors-now` is a
  plain refresh that reads every monitor of every project it refreshes, now
  and out of cadence, and with no project named that is every watched project
  ([§FS-021-monitors.21.4](functional-spec/FS-021-monitors.md#214-reading-is-refresh)). A refresh narrowed by `--source` or `--only` reads no
  monitor, and `monitor` is not a source it can name, so `--monitors-now`
  beside either is refused, and so is `--source monitor`
  ([§FS-021-monitors.17.4](functional-spec/FS-021-monitors.md#174-a-narrowed-refresh-reads-no-monitor)). Neither form adds a field to what
  `refresh --json` prints. Chapter 14 says what a monitor is and how a
  reading is judged.
- **`status`** with no project prints one row per project (items, unread,
  needs-response, failing). With a project, it prints that project's feed,
  headed by its age. It refetches any project older than the TTL — pass
  `--cached` when you want the cache and nothing else, which is also much
  faster. A project's **age** is the oldest time any of its own sources was
  asked, capability by capability ([§FS-001-forge-interface.6.1](functional-spec/FS-001-forge-interface.md#61-every-contribution-to-one-provider-answer-counts)); a
  source the site shares does not count, so refreshing one project, or one
  source of it, never makes another project read as just fetched. A source
  the project binds that was never asked makes the project read *never
  fetched* ([§FS-011-command-line.12](functional-spec/FS-011-command-line.md#12-a-feed-read-from-a-cache-past-its-ttl-says-so)).
- **`feed`** is the flat cross-project stream, newest first, from the cache.
  It never refetches; a project older than the TTL by that same age, or that
  was never fetched, is named on the error stream with its age and the
  `ephor refresh` that cures it, and its rows are still printed
  ([§FS-011-command-line.12](functional-spec/FS-011-command-line.md#12-a-feed-read-from-a-cache-past-its-ttl-says-so)).
- **`mark-read`** marks items read. An item is unread until then, and
  **resurfaces when it changes again** — reading is per version, not per item.
  `--all` is `mark-read`'s own flag and means every watched project; narrow it
  with `--org`, `--tag` or `--workspace` like any other project selection
  ([§FS-011-command-line.9](functional-spec/FS-011-command-line.md#9-a-scope-selector-is-honoured-or-refused)). A sweep that really covered every watched project
  also prunes entries for items that no longer exist; a narrowed one does not,
  because it did not read the feeds it would be forgetting.
- **`failures`** prints what went wrong under one red gate; it is what the
  quick action on a red gate runs.
- **`rebase`** replays a checkout onto its main branch — or, with `--upstream`,
  onto the branch's own published copy — and is what the quick actions on a
  branch that has fallen behind run ([§8.11](#811-rebasing-a-branch-that-has-fallen-behind)).
  What it replayed is one outcome told twice, the same way `checkout` tells
  what it made: your terminal is handed prose, one line per repository named
  the way the registry names it, while `--report <path>` and the `report` field
  of `--json` carry the same account as markdown
  ([§FS-011-command-line.11](functional-spec/FS-011-command-line.md#11-a-report-reaches-a-terminal-as-prose-and-a-file-as-markdown)).
  Its exit codes are its own — `3` is a conflict, not a failure.
- **`checkout`** makes the branch workspace that is not there yet, one working
  tree per repository, and is what the quick action on a missing checkout runs
  ([§7.1](#71-quick-actions)). It needs nothing but the registry, which says where
  the workspace goes, which repositories it holds, and what a new branch grows
  from — `--from` says that instead, and takes a branch name on the project's
  remote, `main` and not `origin/main`, because the remote is ephor's to supply
  ([§FS-004-quick-actions.7.4](functional-spec/FS-004-quick-actions.md#74-what-a-branch-is-grown-from-is-a-branch-on-the-projects-remote)).
  What it made is one outcome told twice: your terminal is handed prose, one
  line per repository named the way the registry names it, while `--report
  <path>` and the `report` field of `--json` carry the same account as markdown
  ([§FS-011-command-line.11](functional-spec/FS-011-command-line.md#11-a-report-reaches-a-terminal-as-prose-and-a-file-as-markdown)).
  Where it goes is settled before anything is made — git takes the name, its
  path stays in the area `branch_root_template` puts branch workspaces in, and it
  is neither the work root nor inside it, or exit `2` with nothing on disk. A
  workspace *partly* there is completed rather than reported as already there:
  this command's exit code answers "is this workspace whole", which is why every
  other fold can name a repository not on disk and carry on ([§8.11](#811-rebasing-a-branch-that-has-fallen-behind)).
- **`capabilities`** prints the ladder of §7.5 for a project — held rungs, and
  missing ones with the reason a refused action would show ([§4.3.2](#432-what-a-project-can-do--capabilities)).
- **`doctor`** asks whether any of this still works, and says so in its exit
  code ([§4.3.1](#431-is-it-still-working--doctor)).

### 4.2 Shared sources

You may repeat a provider in a project's `providers` list or the site's
`sources` list, for example to use different windows for open issues and role
questions. Every block is fetched; their answers share the existing provider
slot and overlapping subjects merge into one row. The slot keeps the answer
per **history**: one per capability a forge reached out of process declares
(`pull-requests`, `branch-gates`, `issues`, `notices`, `messages`), each with
its own asked and answered times, and one whole history for any other source.
If any block fails, the combined answer is incomplete: ephor reports every
distinct diagnosis and keeps each history's previous complete answer as stale,
with its last-good timestamp, rather than showing a fresh subset as complete.
An answered block (even an empty answer) beside a failure gives exit 4; all
attempts failing gives exit 3. A later complete answer clears the failure and
replaces the old history, including when empty
([§FS-001-forge-interface.6.1](functional-spec/FS-001-forge-interface.md#61-every-contribution-to-one-provider-answer-counts)).

A source that asks about specific repositories belongs to the project that
owns them, and lives under `projects.<id>.providers`. A source that asks
*nothing* — GitHub's notification list, a mailbox — answers about every
project at once, so it is declared at the top level in `sources` and fetched
once per refresh
([§AR-008-pipeline.1](architecture/AR-008-pipeline.md#1-fetch)):

```jsonc
{ "sources": [ { "provider": "github-notifications" },
               { "provider": "chatgw", "spool": "~/.local/state/chat" } ] }
```

The second is a chat gateway: a forge extension answering `messages`, the
conversations addressed to you in the other places people talk (§11.1). It is
declared here for the same reason — a chat account serves every project you
have — and is told no project when it is asked
([§FS-001-forge-interface.9](functional-spec/FS-001-forge-interface.md#9-a-source-is-bound-to-one-project-or-to-the-site-and-every-move-goes-back-to-the-source)).

A shared source can be refreshed alone by its name, `ephor refresh --source
chatgw`: it is fetched once and placed everywhere a plain refresh places it —
in every project and in the unattributed bucket — and in each place only its
own histories change. It cannot be narrowed further: `--only` on a source any
selected project reaches through the site is refused, because where a finding
belongs is decided on all of the source's answer at once — a pull request's
threads carry the ticket keys and authors a bare notice lacks — and one
capability alone could file under *unattributed* what the whole answer places
on a project ([§FS-011-command-line.9.2](functional-spec/FS-011-command-line.md#92-a-refresh-narrowed-to-one-source-or-one-capability)).

Where each of its findings belongs is then ephor's to decide, not the
source's: one matching engine weighs what the conversation carries against
what each project's registry row declares — its repositories, the
**territory** it claims beyond them, its ticket prefixes, the names it answers
to ([§FS-008-attribution](functional-spec/FS-008-attribution.md#fs-008-attribution-every-conversation-finds-its-project-or-says-that-it-could-not)).
An explicit venue wins outright, a reference places next, a row that claims
the source a conversation came from takes what references nothing (§4.2.2),
and resemblance only argues; two projects claiming the same thing equally is
**not** settled by order — it goes to the unattributed bucket carrying both, because a guess that
lands wrong amends someone else's row silently.

```bash
ephor feed --unattributed     # what nothing claimed, and what two projects claimed
```

Declaring a shared source under a project still works and says so once per
refresh. The difference it makes: declared per project, a mention lands on
whichever project happened to fetch it; declared at site level, it lands where
it belongs.

Where a row came from and where it landed are two facts, and every move on it
follows the first. A reply, a reaction, a ticked task, the failures under a
gate, a restart: each goes back to the source that reported the row — a site
source is found among the site's as well as the project's own, and is told no
project on the move as on the fetch
([§FS-001-forge-interface.9](functional-spec/FS-001-forge-interface.md#9-a-source-is-bound-to-one-project-or-to-the-site-and-every-move-goes-back-to-the-source)).
A row still in the unattributed bucket is answered the same way. Where a
project binds a source under the same name as the site does, the project's own
is the one meant. `--dry-run` resolves the same source and makes the same
checks as the move, and a rehearsed reply names the source it would go through.

**A source that is yours.** Placing a conversation says which project it is
about, never whose it is. A chat account or a mailbox you bind for the site
hears things meant for you alone, about projects that are an organization's.
List such sources in `work.private`, at the site and nowhere else:

```jsonc
{ "work": { "private": { "sources": ["chatgw"],
                         "root": "~/me/private/{org}/{project}" } } }
```

Placement does not change: a direct message about `agent-grounds/rhei#12`
still shows on rhei's row. What changes is whose roots its work goes in — the
one you named, ahead of every other (§8.4) — and that nothing but your own named
move writes or starts that work (§8.9)
([§FS-018-private-sources.1](functional-spec/FS-018-private-sources.md#1-the-site-lists-private-sources)). The names are provider names, the ones a matter
id begins with; `ephor doctor` names a listed source that nothing binds,
because a misspelled one keeps nothing private. A source you have not listed
behaves exactly as before.

### 4.2.0 Pointing work at a different runtime

`work.runner` names the command that runs a plan. Unset, it is the runtime
ephor ships wired and ready — choosing one is a property of how *you* work,
which is why one comes bound rather than demanded
([§FS-005-dispatch](functional-spec/FS-005-dispatch.md#fs-005-dispatch-what-ephor-watches-it-can-hand-to-an-agent-runtime),
[§DA-001-runtime-bound-default](decisions/architectural/DA-001-runtime-bound-default.md#da-001-runtime-bound-default-the-runtime-is-a-bound-default-not-a-named-coupling)):

```jsonc
{ "work": { "runner": "my-runtime" } }
```

The whole coupling is a plan file in a documented plain-text language, the
command configured to execute it, and the verdict read back from its results.
With nothing installed, every part of dispatch except the running still
holds — tickets are written, read and reopened, readable and diffable on
disk — and only running refuses, naming the runner it looked for.

### 4.2.1 What a project can say about itself — `ephor.json`

A project that wants to speak places one file at its forest root
([§FS-006-project-interface.2](functional-spec/FS-006-project-interface.md#2-the-manifest-is-offered-never-required)).
It is **offered, never required**: every field is optional, an empty `{}` is
valid, and a project that places nothing is fully watchable exactly as it
stands. It may declare identity hints, its forest's own layout, check, clean
and gate verbs, task stores, and offers — menu entries you invoke.

```jsonc
{ "identity": { "aliases": ["widget"], "territory": ["acme-labs"] },
  "forest":   [{ "name": "ce", "path": "ce" }],
  "checks":   { "check": "./check.sh",
                "smoke": { "command": "./ci/smoke.sh", "features": "list" } },
  "clean":    "./ci/clean.sh",
  "ci":       { "status": "./ci/gate.sh", "failures": "./ci/gate-failures.sh" },
  "tasks":    [{ "kind": "rhei", "path": "docs/plans" }],
  "actions":  [{ "id": "rebuild", "description": "rebuild it",
                 "command": "./build.sh", "cwd": "repo:ce",
                 "when": { "kinds": ["pr"] },
                 "requires": ["checkout-able"], "confirm": true }] }
```

| Block | Says | Where it is documented |
|---|---|---|
| `identity` | aliases, territory, addresses, rooms — hints your row adopts or overrides, one list at a time ([§FS-008-attribution.1.1](functional-spec/FS-008-attribution.md#11-the-rows-word-on-a-hinted-list-is-its-presence)) | §4.2.2, [the registry](registry.md#identity-and-territory) |
| `forest` | the repositories under the root, as the project declares them ([§AR-004-forest.1](architecture/AR-004-forest.md#1-folds)) | §5.1, `EPHOR_REPOS` |
| `checks` | what fills `check`, `style`, `smoke` ([§FS-006-project-interface.5](functional-spec/FS-006-project-interface.md#5-checks-are-verbs-and-every-script-is-self-contained)) | §4.2.3 |
| `clean` | what gives an idle branch checkout's build output back ([§FS-017-clean.1](functional-spec/FS-017-clean.md#1-cleaning-is-a-verb-the-project-declares)) | §8.11.2 |
| `ci` | what answers `status`, `failures`, `restart` ([§FS-006-project-interface.6](functional-spec/FS-006-project-interface.md#6-the-gate-is-the-projects-in-three-verbs)) | §4.2.4 |
| `tasks` | task stores kept somewhere other than the probed names — `tickets` is the older spelling and is still read ([§FS-006-project-interface.7](functional-spec/FS-006-project-interface.md#7-the-projects-own-tasks-are-read-where-they-live)) | §4.2.5 |
| `actions` | menu entries the project offers ([§FS-006-project-interface.9](functional-spec/FS-006-project-interface.md#9-offers-the-projects-actions)) | §7.6 |

An offer is a menu entry in the same shape yours have (§7.2), selected by the
same `when` language and gated by the same rungs — it sits between the shipped
entries and your own, and yours wins on a shared `id` (§7.6). It takes the
terminal while it runs, which is what lets an offer be a pager or an editor;
one that needs no reader says `"background": true` and runs as a job instead
([§8.14](#814-jobs--what-ephor-runs-beneath-the-screen)).

Every command a block binds is a **summons**: it runs with `sh -c` in the place
the binding names (`cwd` is `root` — the default — or `repo:<name>`), it is
told whatever the caller knows in the usual `EPHOR_*` variables
([§7.3](#73-the-environment)) — a gate verb asked about a pull request gets
`EPHOR_REPO`, `EPHOR_NUMBER` and `EPHOR_BRANCH`, while `ephor check` in a bare
checkout has no matter to carry and passes none — and it answers with an exit
code and, optionally, the envelope it writes to `$EPHOR_ANSWER` (§4.2.6). `0`
is done, `75` is parked — not applicable now, ask again later — and anything
else failed
([§FS-006-project-interface.3](functional-spec/FS-006-project-interface.md#3-a-summons-environment-in-exit-code-and-answer-out)).

Two rules make it safe to read. **The row is authoritative**: identity fields
are hints your registry adopts where the row has no key of its own and
overrides where it writes one, `[]` included, because attribution keys must
not be forgeable by a checkout.
And **the row sets the trust**: `manifest_trust` is `full` (the default —
its commands run with the trust you extend to the project's own build),
`descriptions` (read what it says about itself, run none of it), or `ignore`.

Resolution is always **site configuration over manifest over probe**: probing
is defaulting, the manifest is the project declaring what probing would have
guessed, and your configuration overrides both.

```bash
ephor validate --manifest .        # check a manifest where it sits
ephor schema manifest              # the published schema, verbatim
ephor schema answer|registry|forge
```

The schemas are the interface's stability surface: what a release may change
is answerable by diffing them
([§FS-006-project-interface.11](functional-spec/FS-006-project-interface.md#11-the-interface-is-versioned)).
The release does that diff itself: a field a published schema lost or changed
since the previous tag is listed under `### Compatibility notices` in that
release's changelog section and its GitHub release notes
([§FS-002-release.1.4](functional-spec/FS-002-release.md#14-compatibility-notices-from-the-previous-tag-onwards)).
Each validates offline — nothing in one refers to another by URL.

### 4.2.2 Territory

`territory` on a registry row names repositories and organizations that are
the project's business without being in its forest — `"acme/plugin"` for one,
`"acme"` for a whole organization. It is what places the general case: a
mention of you on some repository of the project's ecosystem, an issue filed
there, none of it in any checkout.

A manifest may hint four lists — `identity.aliases`, `identity.territory`,
`identity.addresses` and `identity.rooms` — and for each of them the row's
word is its **presence**. A row with no key for a list adopts the hint. A row
that writes the list has said what is the project's, and the hint is ignored:
`"addresses": ["bob@example.org"]` replaces every address the checkout claims,
and `"addresses": []` is a refusal, not an omission — it says *none*. Each
list stands alone, so a row can refuse one hint and keep the others, and a
list the row writes wins whatever `manifest_trust` says. The row has the last
word because a checkout must not be able to claim another project's
conversations, and whoever can push to a repository can edit its manifest
([§FS-008-attribution.1.1](functional-spec/FS-008-attribution.md#11-the-rows-word-on-a-hinted-list-is-its-presence)).

`addresses` on a row are matched as written and place a mail as firmly as a
reference to the project does. A manifest's `identity.name`,
`identity.ticket_patterns` and `identity.repos` are accepted and not read as
identity: ticket prefixes come from the branches your row declares, and the
forest's repositories from its project type. A repository you want claimed
beyond the forest goes in `territory`.

**Rooms** are territory for conversations. `rooms` on a registry row names the
venues on a chat source — a group, a channel — that are the project's, each
spelled exactly as the source states it in a conversation's `room`:

```jsonc
{ "id": "widget", "rooms": ["whatsapp/acme#120363@g.us"], … }
```

A conversation in a claimed room is that project's before any reference or
alias is consulted, as a pull request on one of its repositories is
([§FS-008-attribution.3](functional-spec/FS-008-attribution.md#3-venue-beats-reference-beats-fallback-beats-resemblance)).
A room matches only when it is equal: no prefix, no case folding, and no claim
on everything under one organization, because chat ids share no grammar ephor
could read without naming the networks that issue them. A conversation no
claimed room places — a direct one, which has no room, or one in a room nobody
claimed — is placed like anything else: by what it refers to, then under a row
that claims its source, and into the unattributed bucket where nothing matches.

Rooms follow the presence rule above: a row that lists rooms has said which
are the project's, `"rooms": []` turns down every room a checkout claims, and
only a row with no `rooms` key adopts `identity.rooms`.

**Fallback sources** give a conversation source a home for what names no
project. Keep a personal mailbox as a site-level source, so that a mail naming
a project reaches that project, and everything else it reports would land in
the unattributed bucket beside real mapping failures, or on a project whose
name one of its words happens to match. `fallback_sources` on a registry row
names the sources the project is that home for, each spelled exactly as
`status.json` names it:

```jsonc
// status.json
{ "sources": [ { "provider": "mail-me" } ], "projects": { "me": …, "rhei": …, "grund": … } }

// the registry row; rhei and grund claim agent-grounds/rhei and agent-grounds/grund
{ "id": "me", "root": "~/me", "fallback_sources": ["mail-me"], … }
```

Three mails arrive from `mail-me`:

| Mail | What it says | Where it lands |
|---|---|---|
| *Before Friday* | "Could you look at https://github.com/agent-grounds/rhei/issues/12 before Friday?" | `rhei`, by reference |
| *Sunday* | "Mum asks if you can bring the cake." | `me`, by fallback |
| *Absage* | "Aus welchem Grund kommst du am Samstag nicht?" | `me`, by fallback |

Without the claim, *Sunday* would wait in the unattributed bucket and *Absage*
would be `grund`'s, because its German *Grund* is that project's name. Bound
under `projects.me.providers` instead, all three would be `me`'s, and the mail
about `rhei`'s issue would never show under `rhei`.

The claim ranks below every venue and reference and above resemblance
([§FS-008-attribution.3](functional-spec/FS-008-attribution.md#3-venue-beats-reference-beats-fallback-beats-resemblance)). A claimed room, a repository of a forest or a
territory, a ticket key, a repository named in the text and an address all
still place a mail elsewhere; a project's name or alias never does. Two rows
claiming one source are not settled by order: what only their claims reach
goes to the unattributed bucket with both as candidates. Nor does a claim break
a tie above it — a mail naming two projects equally goes to the bucket with
those two. The claim says which project a conversation belongs to and never
which subject, so it starts a row and never folds onto one a source stated.

That is a trade, made on purpose. A mail from a claimed source that is really
about a project but names none of its signals lands under the claimer, and the
bucket no longer prompts you to add the signal it lacked. What moves it is a
reference in the mail
([§FS-008-attribution.4](functional-spec/FS-008-attribution.md#4-unattributed-is-a-place-not-a-fate)).

Fallback sources cover conversations only. A notice or an issue from the same
source is placed as before: what it usually names is a repository or a ticket
key, and the bucket's prompt for it — a territory or a ticket pattern to add —
is one you can act on.

Only the row can name a source: no manifest or project type knows the site's
source names, so `"fallback_sources": []` claims nothing, exactly as a row
without the key does, and only a row whose project the site watches claims at
all. A claim that can place nothing is said rather than ignored: a name no
source in `status.json` has, a source bound only under projects, whose reports
are that project's and are never weighed, or one of ephor's built-in sources,
none of which reports conversations. `ephor refresh` prints each as a `note:`
and under `notes` in `--json`, and `ephor doctor` prints the same sentence in
its report and under `notes` in its JSON. It is news rather than a fault, so it
moves neither a project's health nor the exit code.

### 4.2.3 Check verbs — how a project says whether it is well

Three verbs, and a project fills the ones it has
([§FS-006-project-interface.5](functional-spec/FS-006-project-interface.md#5-checks-are-verbs-and-every-script-is-self-contained)):

| Verb | Probed at the root | Is |
|---|---|---|
| `check` | `./check.sh` | the aggregate: everything the project considers a check |
| `style` | `./check-style.sh` | the fast style pass |
| `smoke` | `./smoke-test.sh` | the smoke, which may enumerate features |

A manifest's `checks` binds the same three under whatever paths the project
prefers, and your site configuration overrides both. **Each is
self-contained**: a smoke test that needs a build performs its build, because
how a project builds is the project's knowledge and stays there.

Smoke may enumerate **features** — `"features": "list"` runs the command with
`--list` (one id per line, or a `features[]` envelope), or the manifest lists
them outright. A feature id given as an argument runs that feature's smoke
alone; a smoke that enumerates nothing is one opaque verb, and that is a
complete implementation.

```bash
ephor check                          # the aggregate, or whatever else is declared
ephor check --verb style --verb smoke
ephor check --feature retry          # one feature's smoke
ephor check --list-features --json   # what a CI matrix fans out over
```

`ephor check` takes a checkout and nothing else — no registry, no site
configuration, no credentials — which is what lets the shipped CI step stand on
it ([§10.3](#103-ci-steps-ephor-ships)). Which verbs run and in what order is
policy above the interface: with none named it runs the aggregate where the
project declares one, and whatever else it declares where it does not, because
the aggregate is defined as everything the project considers a check and
running all three would run the style pass twice. A verb named and not there is
refused rather than skipped — a check nobody ran that nobody was told about is
what that rule exists to prevent.

A fourth verb is bound the same way and is not a check: `clean`, probed as
`./clean.sh`, bound by a manifest's `clean` key and overridden by your
`projects.<id>.clean`. `ephor clean` asks it of idle branch checkouts
([§8.11.2](#8112-giving-back-what-builds-took)).

### 4.2.4 Gate verbs — how a project's CI is asked what it is doing

How to ask a project's CI is project truth, the same for everyone who works on
it, so its home is the manifest's `ci` block, with your configuration
overriding where credentials or variants demand
([§FS-006-project-interface.6](functional-spec/FS-006-project-interface.md#6-the-gate-is-the-projects-in-three-verbs)):

| Verb | Answers |
|---|---|
| `status` | what the gate is doing, per repository of the forest — the `gate` of an envelope |
| `failures` | what actually failed: the job, its log, the error where it can be had — the expensive question, asked on demand |
| `restart` | re-run the gate at the scope asked for — `EPHOR_RESTART` is `failed` (the failing gate and everything downstream of it) or `all` — committing nothing; `75` means "still running, ask again later" ([§FS-005-dispatch.11](functional-spec/FS-005-dispatch.md#11-a-failure-that-is-not-the-changes-fault-is-restarted-not-fixed)) |

**A forge-hosted gate needs no manifest at all**: the provider's own gate
capability is the shipped default binding, which is why a pull request on
GitHub arrives with its counts and its failures without anybody writing
anything down. A project with an internal gate binds these three commands
instead, and the seam answers the same three questions from them.

Either way the *gated* rung holds ([§7.5](#75-why-something-is-not-offered)),
and that is what buys failure dossiers and the restart.

Today the row, the `✗ see the CI failures` entry and the two `⟳ restart …`
entries are all still drawn from what the **source** reported: `ephor failures`
and `ephor restart` ask the provider that reported the item
([§4.1](#41-commands)), so a manifest-bound gate is what a state machine's
program state and the capability table read, and the inbox's own views follow
the forge. Nothing in ephor invokes the bound `restart` verb yet — `EPHOR_RESTART`
is the name it will be handed the scope under, and the name a script in front
of the agent can read today. Binding these verbs is therefore worth doing where a script
in front of the agent asks them ([§8.5](#85-a-script-in-front-of-the-agent));
where your gate is the forge's, there is nothing to write.

### 4.2.5 The project's own tasks

A project may keep its own work in its own checkout — a plan directory, a
git-backed issue store — and ephor reads a **task store** it recognizes through
the store's own files, into the same feed under the same rules as anything a
forge reported ([§FS-006-project-interface.7](functional-spec/FS-006-project-interface.md#7-the-projects-own-tasks-are-read-where-they-live)):

| Store | Probed | Read as |
|---|---|---|
| `rhei` | `panta/` | every open task in a flat plan or direct directory workspace, keyed `rhei:<plan>.<task>` |
| `beads` | `.beads/` | recognized; the reader is not written yet, so it reports nothing rather than pretending |

They are **tasks** and not tickets or issues: a ticket is what a remote tracker
keys, an issue is what a forge files, and these are the project's own work in
the project's own checkout.

A manifest's `tasks` adds a store the project keeps elsewhere, and declaring
one does not hide a probed one — a project may keep two, and both are read. The
older spelling of that key, `tickets`, is still read. Attribution needs no
configuration: a store in a checkout is about that checkout's project. The
tasks arrive under the source name the store carries (`rhei`, `beads`), so they
sit in **Tasks** ([§6.1](#61-the-categories)), carrying the state the store gave
them. Refreshing the feed only reads the store. A human gate marks the task as
needing your response; an explicit owner decision through `H` or
`ephor work transition` asks the runtime to move that task (§8.7.2). Ephor never
rewrites its state directly.

A flat plan is a `*.rhei.md` file (or the compatible `*.panta.md` spelling). A
direct, non-hidden directory workspace is named by its directory and contains
`index.rhei.md`, with its tasks under `tasks/*.md`. A task in a **final** state
is not read at all — final as the workspace's own `states.yaml` says, then the
store root's where the workspace declares none, or, where neither declares
one, as the runtime's built-in default machine says (`pending`, and
`completed` final) — because the store is the record of the finished work and
the feed shows what is open
([§FS-006-project-interface.7](functional-spec/FS-006-project-interface.md#7-the-projects-own-tasks-are-read-where-they-live)).
A declared machine that cannot be read reports the store as a source that did
not answer, exactly like a plan ephor cannot read.

**A plan ephor caused to exist is not read either**, and none of its tasks
([§FS-006-project-interface.7](functional-spec/FS-006-project-interface.md#7-the-projects-own-tasks-are-read-where-they-live)).
The store holds the project's work; a plan ephor put there to *do* some of that
work is ephor's own filing rather than a second piece of it, and offering it
back would let a recipe over this source mint a checkout per task
([§8.18](#818-a-branch-for-work-about-an-item-that-has-none)) and then be handed
its own plans as fresh work. Which plans those are is read from what ephor wrote
on disk beside them, never from ephor's ledger, in two marks: a plan ephor
**authored** carries ephor's dossier block, and a plan ephor asked the runtime
to **render** — which is the runtime's file and not ephor's to write — is named
by ephor's own hidden corner beside it, `.ephor/<plan id>/`
([§8.4](#84-where-work-goes-and-what-runs-it)). Deleting the corner restores the
matter; that is what putting the fact on disk means.

One case is deliberately outside the rule: **a plan the project wrote that a
dispatch merely appended a ticket to stays a task store's plan, with all its
tasks — including the one ephor appended.** It carries no block of ephor's and
has no corner, and appending to somebody's plan is not causing it to exist.
Authorship is what decides, because the other reading would take a project's own
tasks off the Tasks row the first time ephor dispatched into their plan.

This narrows the feed and nothing else. Ephor's own work stays exactly as
visible as it was, on the work screen and on the operations board
([§8.13](#813-the-operations-board)), which watch every plan a work root holds
whoever wrote it.

**What a plan says about one of its own tasks is read with it.** A store may
already keep a block about a task in its own frontmatter — which slice of the
project's work it belongs to, which customer or environment it is about — keyed
by the task's own id. This is a convention a project **may already have**, never
one it should adopt for ephor's sake: a store that says nothing has said
nothing, and everything below simply finds no key.

```markdown
# Rhei: slices

---
metadata:
  tasks:
    1:
      context: acme-labs
      tier: 1
---

## Tasks

### Task 1: Renew the staging certificate
**State:** open
```

ephor carries it on the matter as **`meta`**, where four things can key off it
instead of re-opening and re-parsing the file ephor has already read: a recipe's
`when` ([§8.3](#83-recipes)), a brief and a `root` or `branch` template, the
`EPHOR_META_*` environment of anything it summons ([§7.3](#73-the-environment)),
and `--json`, under `raw.meta`. The documented key is the task's own id;
`<plan>.<task>` is accepted as an alias, and the bare id wins where both are
written.

**A task states its deadlines in the same block**, under two names:
`soft_deadline` and `hard_deadline`, each an RFC 3339 instant or a bare date,
which is the end of that day in UTC
([§FS-006-project-interface.7](functional-spec/FS-006-project-interface.md#7-the-projects-own-tasks-are-read-where-they-live)). Either is also the store's word on that
deadline of the task (§15.2), and stays in `meta` as well, so a selector already
keying off it keeps matching. A value that does not read as a time is not
carried as a deadline, and the refresh notes it, naming the task, the key and
the text, as it notes a dropped key.

**Identifiers, not prose.** A value must be a scalar — a string, a number or a
boolean — on one line and at most 1 KiB, under a key matching
`[A-Za-z_][A-Za-z0-9_-]*`
([§FS-005-dispatch.8](functional-spec/FS-005-dispatch.md#8-the-ticket-carries-the-item-as-data-not-only-as-prose)).
One line is a condition of its own and not a consequence of the size: a value
with a line break in it is prose however short, and prose is neither a path
segment, nor a variable a script can read a line at a time, nor anything a
selector compares. Put a paragraph in the task's own text, which is where a
reader is looking.

A key that breaks that is **dropped and the rest of the block carried**, with
the drop said out loud by the refresh that read it — which matter, which key,
and which part of the bound it broke — and the store's own slot still `ok`,
because the store answered. A task vanishing from the feed because somebody
wrote a paragraph about it would be the worse failure. The bound holds of the
map wherever it comes from, so a `custom-status` source putting a `meta` object
in its answer's `data` ([§4.2.6](#426-what-a-verb-may-answer--the-envelope)) is
held to it too — silently there, since nothing went and looked to report it.

`raw.meta` under `--json` is the one place to read that way round. `raw` is the
provider's blob printed as the provider gave it ([§2](#2-the-vocabulary)), so a
source that put a paragraph or an unnameable key under `meta` has it show up
there — while the recipe, the template and the `EPHOR_META_*` environment see
only what the bound carried. A key you can see in `raw.meta` that none of those
three knows about is the bound, not a gap in it.

**Read-only inward.** ephor lays its own plans inside the directory it reads as
a store, and keeps its per-task bookkeeping in this very namespace, so the names
it writes there — `project`, `source`, `kind`, `id`, `url`, `state`, `repo`,
`number`, `branch`, `ticket`, `workspace`, `root`, `title`, `instruction`,
`instruction_sha256` — are taken back out on the way in. Nothing a store said is
ever written back.

That subtraction is **silent**, unlike a broken bound. A name ephor wrote there
was never your word, so nothing of yours was lost and there is nothing to tell
you; and a work root ephor has laid tickets in is a store like any other, so
saying it would put a line per written name per open ticket on every refresh and
bury the drops that do mean something. If you meant to say `context` and wrote
`state`, the key is gone and the refresh is quiet about it — that list is the
one to check.

**The runtime's own bookkeeping is taken out the same way.** The runtime that
works a plan keeps its own per-task bookkeeping in that same block — how often a
task entered each state, when a poll may try again, a parked provider limit, a
supervisor's phase, a ticket's budget identity — under five names:
`stateVisits`, `pollNextAttemptAt`, `providerLimits`, `supervision` and
`budgetTicketId`. They are declined silently and before the bound, whatever
their value looks like
([§FS-005-dispatch.8.1](functional-spec/FS-005-dispatch.md#81-the-runtimes-own-bookkeeping-is-declined-the-same-way-from-a-snapshot)):
a nested counter is not reported as a drop, because nobody who could act on the
note wrote it, and a scalar is not carried, so none of the five reaches `meta`
— not a recipe's `when`, not a `{meta.<key>}` template, not the `EPHOR_META_*`
environment, not `raw.meta` under `--json`. That is a change for one key you
may have seen: `budgetTicketId`, a scalar, used to be carried into a `rhei`
task's `meta`, and is no longer there.

The subtraction is by the exact name, so if you wrote one of those five names
for a word of your own, it is declined with the runtime's and nothing tells you;
choose another name. The five are a snapshot of the runtime's own register,
recorded with the revision it was taken from, because ephor reads the runtime's
files and never links its code. A key the runtime starts writing after that
revision is read exactly as it was before — a nested value reported as a drop, a
scalar carried — until the snapshot catches up, so a drop note naming a runtime
key nobody wrote is the snapshot falling behind rather than the rule failing.

Finding a store is a capability, never an obligation: it buys the *tasks* rung
and nothing about a project without one degrades
([§7.5](#75-why-something-is-not-offered)).

### 4.2.6 What a verb may answer — the envelope

Every command ephor summons may write a JSON **envelope** to the file named by
`$EPHOR_ANSWER`, and that is the only structured channel: standard output is
never parsed for structure
([§FS-006-project-interface.4](functional-spec/FS-006-project-interface.md#4-the-answer-envelope)).

```json
{ "v": 1,
  "summary": "12 passed, 1 failed",
  "gate": { "repos": [{ "repo": "app", "passed": 12, "failed": 1, "running": 0 }],
            "blocked": false },
  "failures": [{ "job": "unit / retry", "repo": "app",
                 "trace": "expected 3 attempts, saw 1", "log": "logs/unit.txt" }],
  "features": [{ "id": "retry", "description": "the retry window" }],
  "matters":  [{ "key": "acme/widget#42", "title": "…", "state": "open" }],
  "discussions": [{ "matter": "acme/widget#42", "messages": [{ "author": "Ada", "text": "…" }] }] }
```

Everything but `v` is optional, and a verb answers only what it has: a check
verb that writes `summary` and `failures` is complete, and one that writes
nothing at all still answered — with its exit code. Unknown fields are ignored,
which is what lets the envelope grow by addition, and relative paths in it
(`failures[].log`) resolve against the directory the command ran in.

The envelope is validated against the published schema before anything reads a
field of it, so a mistyped field is an error rather than a value that quietly
never arrives:

```bash
ephor schema answer > answer.schema.json    # validate your verb's output offline
```

### 4.3 Exit codes

| Code | Means |
|---|---|
| 0 | fine |
| 1 | the command failed |
| 2 | configuration or registry error, or a value you gave that the command will not act on |
| 3 | every provider failed — nothing could be fetched at all |
| 4 | some providers were lost (`refresh`, `doctor`), unread needs-response items or unread matters whose hard deadline is near or passed exist (`status --check`), a monitor's status is down or unknown (`monitors --check`), or a hard deadline is near or passed (`timing --check`) |

`status --check` is built for a shell prompt: it prints nothing and exits 4
when something is waiting on you, a matter whose hard deadline is near or has
passed included until you mark it read (§15.4). `monitors --check` prints the
page as it always does and exits 4 while a status on it is down or unknown
(§14.6), and `timing --check` prints its table and exits 4 while a hard
deadline on it is near or has passed, read or not (§15.5).

### 4.3.1 Is it still working? — `doctor`

Everything that makes the watch untrue is quiet
([§FS-010-doctor](functional-spec/FS-010-doctor.md#fs-010-doctor-ephor-can-be-asked-whether-it-still-works-and-answers-in-one-screen)):
a credential that expired, an extension that left `PATH`, a checkout somebody
deleted. None of them announces itself — each one simply makes a section of
the feed empty, which is the one thing an empty section must never mean. So
ask:

```bash
ephor doctor                  # the site, then ephor itself
ephor doctor --skip-self      # only ask the world
ephor doctor --self-only      # only ask the binary; reads nothing of yours
ephor doctor --json           # for whatever runs it on a timer
```

Two passes. **The site pass** refreshes every configured source — a cached
answer cannot say whether a source still answers — and then reads each
project's ladder (§7.5). It adds no opinion of its own: the sentence it
prints for a missing rung is the same one a greyed menu entry shows.

It also names, per project, a checkout still keeping the grounding
configuration or the file-size budget under the deprecated `.agents/` name
([§4.3.3](#433-where-the-toolchain-keeps-its-own-files)): news rather than a fault, saying where the file belongs now,
carried in `--json` as `deprecated`, moving neither health nor the exit code.

Where projects have monitors it adds two notes, in `--json` under `notes`:
the monitor store's size, its files and where it is, and each monitor that was
overdue when the doctor began, read before its own refresh reads it, since
after that it would look well
([§FS-021-monitors.20.2](functional-spec/FS-021-monitors.md#202-the-doctor-reads-the-store-and-names-what-was-overdue)). The `monitor` slot counts as one configured source
and never makes a project reachable
([§FS-021-monitors.17.5](functional-spec/FS-021-monitors.md#175-it-counts-as-one-source-and-for-nothing-more)).

It says how many deadlines you keep and where, by the file's whole path,
`deadlines   3 kept · /home/you/.local/share/ephor/deadlines.json`, and a file that
does not read or cannot be reached in the sentence every reading refuses it with (§15.7), judged as
a corrupt `seen.json` is and with no exit code of its own
([§FS-010-doctor.3](functional-spec/FS-010-doctor.md#3-two-passes-the-site-and-ephor-itself)).

**The self pass** builds a throwaway project in a temporary place — its own
state directory, registry, configuration and checkout — and walks the seams
against it: a forge reached out of process, a refresh that categorizes what
came back, a summons answering by exit code and by envelope, check verbs
probed and declared, the checkout and the rebase, a dispatch whose ledger is
read back out of its plan, and a task store. It reaches no forge and
reads nothing of yours, so it is the half that works on a machine with no
site at all. Then it takes the temporary place away.

The exit code is the answer, and nothing is repaired on the way:

| Code | Means |
|---|---|
| 0 | well |
| 1 | the self pass failed — ephor itself is wrong |
| 3 | nothing on the site could be reached at all |
| 4 | degraded — a rung is missing, or a source was lost |

Running it on a schedule is yours to arrange; `systemd/` holds the two units
ephor already ships as the pattern to copy.

### 4.3.2 What a project can do — `capabilities`

The ladder of §7.5 for one project, or every configured one, without a
sweep and without asking any forge anything
([§FS-010-doctor.2](functional-spec/FS-010-doctor.md#2-the-ladder-is-answerable-on-its-own)).
It is the cheap answer to "why is this action not offered here".

```bash
ephor capabilities widget     # or `caps`, or with no project for all of them
ephor capabilities --json
```

```text
widget
  ✓ observable, placed, branch-addressable, checkout-able, workable
  ✗ checkable          /home/you/c/widget holds none of check.sh, check-style.sh,
                       smoke-test.sh, and its manifest binds none
  ✗ gated              no source reports a gate for widget, and no gate verbs are bound
```

It reads the last refresh rather than running one, so a project nobody has
refreshed says exactly that rather than reporting its sources as silent.

Under the ladder comes **who can be asked** — the roster the bound runtime
enumerates, one entry per agent-and-model combination it can actually serve
([§FS-005-dispatch.14](functional-spec/FS-005-dispatch.md#14-who-does-the-work-is-chosen-and-defaulted-per-project)):

```text
who can be asked (rhei)
  ✓ claude-code        claude-code · its own default model · efforts: yolo
  ✗ codex              codex · its own default model · efforts: yolo — codex is not on PATH
  ✓ pi                 pi · its own default model · efforts: high
  no model-carrying hands are configured; model profiles with an agent carrier
  in the Rhei settings `models` registry (normally `~/.config/rhei/settings.json`)
  create nameable model-carrying hands
```

ephor never builds that list itself. Which models an agent can carry, and
which efforts it declares, are the runtime's knowledge, so a cross-product
ephor assembled would be mostly combinations it could not know were invalid
([§DA-004-roster-is-asked-not-configured](decisions/architectural/DA-004-roster-is-asked-not-configured.md#da-004-roster-is-asked-not-configured-the-roster-is-asked-of-the-binding-never-kept-by-ephor)).
An entry whose binary is missing is listed with that reason rather than
dropped, and with no runtime bound the section says so in the workable rung's
own words. `--json` carries the same two halves as `{ "projects": …,
"roster": … }`.

The final note appears only when every roster entry uses its agent's default
model. It is configuration guidance rather than another roster field, so the
JSON shape stays unchanged.

### 4.3.3 Where the toolchain keeps its own files

`.agents/` is where an agent's *instructions* live, and a runtime that
sandboxes a checkout mounts it read-only, so a tool asked to maintain a file
there cannot write it. Tool configuration is not instructions and has homes of
its own ([§FS-006-project-interface.12](functional-spec/FS-006-project-interface.md#12-what-the-toolchain-keeps-in-a-checkout-has-a-home-and-a-deprecated-one)): `grund.toml` at the repository root, so a
glance says it is a grounded tree; `fissile.toml` under `.agent-grounds/` for
the file-size budgets; a work root's runtime settings overlay at
`.agent-grounds/<runner>/settings.json` (§8.4).

`.agents/` is the deprecated former name for all three, and looking for one is
a single probe in one fixed order: its home first, `.agents/` second. Both
names go on working, a root carrying both is answered by the home with the
other passed over rather than merged, and reading the old name produces one
sentence naming the file and where it belongs now — nothing refused, no list
emptied, no exit code moved. ephor reads both names and **writes neither**: it
writes only `AGENTS.md` (§1.3), and `doctor` says when one of these files is
still under the old name (§4.3.1).

### 4.4 What a failing source does

A provider that cannot deliver **fails explicitly**
([§FS-001-forge-interface.6](functional-spec/FS-001-forge-interface.md#6-a-source-that-did-not-answer-says-so-and-says-which-kind-of-not)).
It never substitutes an empty answer, because an empty section has to mean
"nothing is waiting" and never "this source could not be read".

- Its last-good items stay in the feed, **marked `(stale)`** wherever they
  appear, and the provider that failed is named beside them. A site source
  (§4.2) is no different: each project that holds its rows keeps them, stale,
  with what failed and whether it was the network.
- A host that could not be reached at all — DNS, refused connection, a VPN
  that is down — is reported as **unreachable**, which asks you for a network
  rather than for a fix.
- Every failure is named with its project on stderr and in the interactive
  header, and a run that lost any provider exits non-zero.

### 4.5 Reading the TUI remotely and opening browsers

The TUI is supported over SSH: run `ssh -t dev-box ephor tui`. Refreshes,
actions, editors, pagers, and attached runs stay on the development machine,
while terminal handover uses the SSH pty already in front of you. Browser and
GUI-window automation are more careful, because a display inherited or
forwarded to that machine is not proof that it is the screen you are reading
([§FS-016-browser-opening](functional-spec/FS-016-browser-opening.md#fs-016-browser-opening-a-browser-action-reaches-the-reader-or-leaves-the-address-with-them)).

`browser` under `defaults` has exactly three explicit forms:

```jsonc
{ "defaults": { "browser": "xdg-open" } }
{ "defaults": { "browser": { "open": "my-opener {url}" } } }
{ "defaults": { "browser": false } }
```

The shipped name and a custom command are deliberate overrides: they run even
over SSH or without a display. `{url}` is required in a custom command and is
filled as one shell-quoted argument. `false` always chooses the terminal
floor. Unknown names, keys, types, and a command without `{url}` are errors.

With `browser` omitted, ephor uses the shipped opener only in a local graphical
session. Any nonblank `SSH_CONNECTION`, `SSH_CLIENT`, or `SSH_TTY` chooses the
terminal floor, even when `DISPLAY` or `WAYLAND_DISPLAY` was forwarded. With no
SSH marker, a nonblank value of either display variable makes the opener
eligible; blank values count as absent. The floor restores the terminal,
prints the reason and complete URL, and waits for Enter, so even an address
longer than the screen stays copyable in scrollback.

The shell invocation and output capture share a five-second deadline. Exit zero
says `Browser opener exited successfully`; it does not claim that a page
appeared. Every nonzero shell exit says `Browser opener failed (<code>)`,
including the 127 a shell gives a missing downstream command and the 126 (or,
in shells such as dash, 127) it gives a non-executable one. A command choosing
those codes receives the same report. `Browser opener
could not start` means ephor could not prepare or spawn the invocation itself;
an execution or capture error after spawn says `Browser opener execution
failed` with diagnostic detail. Every failure leaves the complete URL in the
terminal until Enter. Timeout stops and waits for the opener and cleans up its
process group before the notice appears. A descendant that detaches from that
group may survive, but cannot keep ephor waiting on its output pipes.

Automatic window recognition uses the same SSH rule (§8.16). tmux remains
eligible remotely because its window belongs to the attached session;
automatic WezTerm and kitty recognition is suppressed. If GUI forwarding is
intentional, configure `defaults.browser` and/or `defaults.window` explicitly.

---

## 5. Providers

A provider block always has `provider`; the rest is its own.

| Provider | Source | Needs a response when |
|---|---|---|
| `github-prs` | one GraphQL search per role in one request: authored, and with `reviews` the ones you are in a thread on, cited in, asked to review, or assigned | authored: changes requested; reviewing: a review asked of you, or an unanswered citation |
| `github-ci` | `gh pr list` + `gh pr checks` per open PR; with `branches`, one `gh api …/actions/runs` per branch (§5.1) | a check is failing, or a watched branch's newest verdict is red |
| `github-issues` | one GraphQL search per question in one request: by role, plus comments; with `labels`, the open issues carrying them whoever is in them | a comment awaits your reply |
| `github-notifications` | `GET /notifications` — everything GitHub says is directed at you (§5.2) | GitHub's reason is a mention, a review request, an assignment, a broken gate, or an advisory |
| `github-threads` | GraphQL unresolved review threads | the last comment is not yours |
| `custom-status` | any shell command in the workspace | the JSON says so |
| `<anything else>` | an external forge executable (§11.1) | ephor's policy, over what it answered |

Chat and mail have no provider of their own. They come in through a **gateway**:
a forge extension that answers `messages`, declared once for the site (§4.2)
and placed by the rooms projects claim (§4.2.2). How a network is listened to —
a linked device, a bot token, a bridge — changes on the network's schedule, not
ephor's, so it stays outside ephor
([§DF-003-chat-is-a-forge-capability](decisions/functional/DF-003-chat-is-a-forge-capability.md#df-003-chat-is-a-forge-capability-chat-reaches-the-feed-as-a-capability-of-the-one-forge-interface)).
[`config/chat-gateway.example.sh`](../config/chat-gateway.example.sh) is the
worked example: link it as `ephor-forge-chatgw` and point it at your listener's
spool. A provider named `slack`, `discord` or `email` is no longer built in, so
it resolves like any other name, to `ephor-forge-<name>` on `PATH`.

Two more sources need no provider block at all: a **task store** in the
checkout is read on every refresh where one is there, and reports under its own
name — `rhei`, `beads` (§4.2.5). Nothing configures them; finding one is what
makes them a source.

**What a refresh costs GitHub.** The two searching providers ask everything
they need in **one request each**, whatever the number of roles, labels, or
repositories a source names: every question rides in that request under its own
alias, and repeated `repo:` qualifiers put a source's repositories in one
question rather than one apiece
([§FS-001-forge-interface.8](functional-spec/FS-001-forge-interface.md#8-a-refresh-is-asked-in-the-cheapest-form-the-forge-offers)).
Those requests are metered against GitHub's GraphQL allowance — five thousand
points an hour, one point per request — and not against its search allowance,
which is thirty requests a *minute* and is what a per-role, per-repository,
per-project search overruns on a registry of a handful of projects. What is
still per-item is the conversation on a pull request or issue you did not open,
and `gates` (one `gh pr checks` per unfinished pull request); both are answered
from the roomy meter, and `ttl_seconds` is what decides how often either is
asked at all. A `github-ci` source with `branches` adds one REST request per
repository and branch, `gh api "repos/<r>/actions/runs?branch=<b>&per_page=100"`,
and one `gh api repos/<r>/actions/runs/<id>/jobs` per red run; a green branch
costs its listing and nothing else. It never asks `gh run list` or
`gh run view`, which spend two and three requests on the same answer
([§FS-001-forge-interface.8.4](functional-spec/FS-001-forge-interface.md#84-a-watched-branch-is-one-listing-and-a-red-one-a-listing-more)).

### 5.1 Options

```jsonc
{ "provider": "github-prs",
  "repos": ["acme/widget"],     // empty searches the whole forge, not a list
  "reviews": true,              // include PRs you did not open, by every role
  "gates": true,                // record each PR's gate (one extra call per PR)
  "updated_within_days": 30,    // 0 removes the bound
  "limit": 30,                  // per search, per role
  "milestone_due": "hard",      // a milestone's due date is this deadline: "hard" (the
                                //   default), "soft", or "off" to read none
  "host": "github.example.com" } // GitHub Enterprise; sets GH_HOST

{ "provider": "github-ci",
  "repos": ["acme/widget"],
  "branches": ["main"],         // watch these branches' runs too; absent watches only PRs
  "host": null }

{ "provider": "github-issues",
  "repos": [],                  // empty searches the whole forge; open requires repos
  "authored": true,             // issues you opened
  "participating": true,        // issues you are in but did not open
  "open": false,                // opt in to every open issue in the named repos
  "labels": [],                 // issues carrying any of these labels, whoever is in
                                //   them — open only; covered by open when enabled
  "updated_within_days": 30,    // 0 removes the bound
  "limit": 30,                  // per question; reaching it fails the source
  "comments": true,             // fetch comments (up to 20 distinct issues per call)
  "milestone_due": "hard",      // as on github-prs: "hard" (the default), "soft" or "off"
  "host": null }

{ "provider": "github-notifications",
  "repos": [],                  // empty keeps every repository — see §5.2
  "read": false,                // include notices GitHub considers read
  "reasons": ["mention", "team_mention",   // empty keeps every reason
              "review_requested", "security_alert"],
  "updated_within_days": 30,    // 0 removes the bound
  "limit": 500,                 // a runaway guard; reaching it fails the source
  "host": null }

{ "provider": "github-threads", "repos": ["acme/widget"],
  "milestone_due": "hard",      // as on github-prs: "hard" (the default), "soft" or "off"
  "host": null }

{ "provider": "custom-status",
  "command": "git status --short | head -5",
  "format": "text",             // "answer", or the legacy "text" / "json"
  "cwd": "{project_root}/app" } // defaults to the project root
```

**Watching a branch.** Without `branches`, `github-ci` reads only the gates of
your open pull requests, so a red `main` never reaches the feed. With
`"branches": ["main"]` it also reads each named branch on every repository in
`repos`, and the feed holds one `ci` row per branch while it is red, keyed
`github-ci:<repo>@<branch>`:

```console
$ ephor feed --kind ci
  * ci     widget        3d    main is red: CI at aa44846  ✗1  ← needs response
```

Red means that a workflow's newest run with a verdict failed. Each workflow is
judged on its own, so a red `ci.yml` is not hidden by a green `docs.yml` that
finished later. A run still going, or one cancelled or skipped, leaves the
verdict before it standing. Only the branch's own runs count: a pull request
opened from a fork's own `main` is listed under `main` too, and it does not turn
yours red. Scheduled runs count, so a weekly job that ends red raises the row,
and the title names that workflow. A newer red run updates the same row, and the
first refresh that finds the workflow green again removes it. The row offers
the usual `✗ see the CI failures`, `⟳ restart what failed` and `⟳ restart the
whole gate` (§7.1), each naming the red runs the row carries
([§DF-007-a-red-branch-is-a-row](decisions/functional/DF-007-a-red-branch-is-a-row.md#df-007-a-red-branch-is-a-row-a-watched-branchs-gate-is-a-row-of-its-own-keyed-by-the-branch-and-judged-workflow-by-workflow)).
An older ephor refuses a source with `branches` by name rather than ignoring it.

**Issue question completeness.** The authored search, the participating
search, the opt-in open search, and every uncovered followed-label search are
separate questions. All configured repositories are combined in each question;
`limit` applies to the combined answer, not separately to each repository.
If any answer reaches `limit` issues, `github-issues` fails instead of presenting
a possibly incomplete answer: matching work may remain beyond that boundary.
This check counts raw results across pages before deduplication or role
classification, even when the forge reports no next page. A complete paged
answer below `limit` succeeds. On failure, the last good cache is retained and
shown as stale ([§FS-001-forge-interface.6](functional-spec/FS-001-forge-interface.md#6-a-source-that-did-not-answer-says-so-and-says-which-kind-of-not)).
Raise `limit` or narrow `repos` or the `updated_within_days` window until every
enabled question answers below the boundary; a followed-label source may also
follow fewer or narrower `labels`. Narrowing labels cannot narrow an enabled
open question: disable `open` first, then follow narrower `labels` instead
([§FS-001-forge-interface.1](functional-spec/FS-001-forge-interface.md#1-capabilities)).

**Following a label.** `labels` asks a different question from the two role
searches: not *which issues am I in* but *which issues carry this word* —
`priority`, `regression`, whatever a project calls the work it wants followed.
With `open` off, each label is one `label:<name> state:open` search, so issues
nobody has ever touched arrive too, and each lands under the role its author
gives it: **My Issues** where you opened it, **Participating** otherwise
([§FS-001-forge-interface.1](functional-spec/FS-001-forge-interface.md#1-capabilities)). Only open
issues are asked for — a label search that took the closed too would spend its
`limit` on history rather than on the queue. With `open` on, its answer covers
every followed label under the same repository and time bounds, so no redundant
label searches are asked. Issues without a followed label still arrive
([§FS-001-forge-interface.8.1](functional-spec/FS-001-forge-interface.md#81-a-role-is-not-a-request)).

**Following every open issue.** `open: true` follows open issues in the named
`repos`, whoever opened them and whatever their labels, including none. Each
lands under **My Issues** where you opened it, **Participating** otherwise
([§FS-003-feed-categories.1](functional-spec/FS-003-feed-categories.md#1-the-categories)).
Open mode requires nonempty `repos`; it refuses an empty list before fetching.
It asks one combined `is:issue state:open` question over all those repositories
in the same GraphQL batch as any enabled role questions. Those role questions
remain enabled because they also reach closed issues. Overlapping answers
become one issue with author precedence
([§FS-001-forge-interface.8.1](functional-spec/FS-001-forge-interface.md#81-a-role-is-not-a-request)).

Every issue question shares `updated_within_days`: the default 30-day window
excludes issues with older activity, including open issues. To follow every
open issue regardless of age, set it to zero:

```jsonc
{ "provider": "github-issues",
  "repos": ["acme/widget", "acme/service"],
  "open": true,
  "authored": false,
  "participating": false,
  "updated_within_days": 0 }    // every open issue, regardless of activity age
```

`open` defaults to false. Omission or explicit false preserves existing role
and label questions, including configurations that search the whole forge with
empty `repos`. A block with `authored`, `participating`, and `open` all off and
no `labels` asks nothing and is refused when it is read
([§FS-001-forge-interface.1](functional-spec/FS-001-forge-interface.md#1-capabilities)).

**A milestone's due date is a deadline.** GitHub keeps no deadline on an issue
or a pull request; the due date of the milestone it sits in is the one date it
keeps, and the one a project means as a deadline. So a `github-issues`,
`github-prs` or `github-threads` block reads it with no set-up: it asks each
matter's milestone for its title and due date in the search or listing it
makes anyway, and reports the date as the matter's hard deadline, with
`milestone <title>` beside it so that `ephor timing` can say where it came from
(§15.2, §15.5). Asking costs nothing more: it is one field on each row the
GraphQL search already returns, with no request and no point of the meter per
item ([§FS-001-forge-interface.8.3](functional-spec/FS-001-forge-interface.md#83-what-is-already-in-hand-is-not-asked-for-again)). The date is carried as GitHub gives it,
the start of the due day in the milestone owner's zone (`…T07:00:00Z`,
`…T00:00:00Z`), and never moved to the end of that day.

This is a change for a site that already watches GitHub: the first refresh
after it reads every milestone with a due date, so hard deadlines appear on
matters that had none, and a due date already past brings its matter back as
`⟳ the hard deadline passed` (§15.4). `"milestone_due"` says otherwise for a
project whose habit is different: `"soft"` reads the date as the soft
deadline, `"hard"` says the default out loud, and `"off"` reads no milestone,
so the search does not ask for one. Any other value is refused when the block
is read, naming the three words. A matter in no milestone, or in one with no
due date, states nothing, and a closed milestone's date still stands. Where a
token may read an issue but not its milestone, the matter is listed all the
same with no deadline from it, and the refresh says so:
`note: widget: github-issues: the milestone of 2 rows could not be read (Resource not accessible by integration); they are listed with no deadline from one`
([§FS-001-forge-interface.1](functional-spec/FS-001-forge-interface.md#1-capabilities)).
`github-notifications` reads no milestone: a notice carries none, and asking
for one per notice would cost a request each. A notice that is one matter with
an issue or pull request another source reports carries that report's
deadline.

**`custom-status`** runs its command as a summons like everything else ephor
asks of a project
([§FS-006-project-interface.3](functional-spec/FS-006-project-interface.md#3-a-summons-environment-in-exit-code-and-answer-out)):
it runs in `cwd`, it is told about the project in the usual `EPHOR_*`
variables ([§7.3](#73-the-environment)), and its exit code is read the one
way — `0` reported, non-zero failed, `75` nothing to report just now.

With `format: "answer"` the command writes the envelope to the file named by
`$EPHOR_ANSWER`
([§FS-006-project-interface.4](functional-spec/FS-006-project-interface.md#4-the-answer-envelope)); each
`matters[]` entry becomes an item, and an answer carrying only a `summary`
becomes one status line. This is the form every other verb speaks, and the one
to write today. A matter's `time` is its last activity, not the time ephor
refreshed it. When `time` is omitted, the same continuously observed key keeps
its retained activity time; a key that has not been retained is first seen at
that refresh. A successful answer that omits the key ends the observation, so
its later reappearance is first seen anew; a failed refresh instead retains
the stale last-good observation. Explicit `terminal: true` and `terminal:
false` both override what the state name appears to mean. The typed envelope
fields win conflicts with same-named `data`, while unrelated passthrough is
kept.

The two older forms read standard output instead and stay supported: `text`
makes one item whose title is the command's first line, and `json` reads an
object — or an array of them — printed on stdout:

```json
{ "title": "3 flaky tests quarantined", "state": "warn", "needs_response": true }
```

A command that writes `$EPHOR_ANSWER` is read through the envelope whatever
its configured format says, because writing one is unambiguous.

**Answered detection.** A citation or a thread stops needing a response once
you answered it — with a message afterwards, with a reaction on the message, or
by ticking the task it was waiting on. This is ephor's policy, applied
identically over every provider
([§FS-001-forge-interface.3](functional-spec/FS-001-forge-interface.md#3-policy-lives-above-the-interface-never-in-an-implementation)),
which is why reacting or ticking from the inbox is often enough to clear an
item. Task state outranks the last word in both directions: an open box awaits
you however the conversation ended, and a ticked one answers it even where
every message in the thread belongs to a robot.

### 5.2 The completeness net

`github-prs`, `github-ci`, `github-issues`, and `github-threads` all ask
questions you composed: *these* repositories, *these* roles. Each of those can
be wrong in a way nothing tells you about, because a question never asked and a
question answered "nothing" look identical on screen — an empty feed.

`github-notifications` asks nothing. It reads GitHub's own notification list —
the same one the bell icon shows — and reports whatever is on it. That is the
only way some things reach the feed at all:

- **a team mention.** `@acme/reviewers` names you, and no search qualifier will
  ever return it: `mentions:@me` finds what named *you*.
- **anything ephor has no capability for** — a discussion, a release, a
  security advisory, a repository invitation.
- **a repository you never configured.** The one worth catching is the one
  nobody thought to list.

It is meant to overlap the others, and overlapping costs you nothing: a pull
request two sources both found is one row, keeping the fuller report and
carrying over the reason only the notice knew
([§FS-003-feed-categories.5](functional-spec/FS-003-feed-categories.md#5-one-subject-is-one-row-however-many-sources-reported-it)).
So a pull request you were already tracking does not turn into two rows when
GitHub also mentions it — it turns into the same row, now saying that your team
was named on it.

Two ways to configure it. Leave `repos` empty on **one** project and that
project becomes the catch-all, holding everything no other project claimed;
this is the setup that makes an empty feed mean something. Or name `repos` per
project and each project's notices land in its own feed, at the cost of the
guarantee — a notice from a repository no project lists is then in no feed.

Reading a notification on github.com clears its flag here too: `read` notices
are skipped by default, and one that arrives already read never asks for a
response.

**`reasons` is what keeps it readable.** GitHub notifies about far more than it
asks of you. The default keeps the reasons that mean somebody is waiting on
*you in particular* — `mention`, `team_mention`, `review_requested`,
`security_alert` — and drops `subscribed`, `comment`, `author`, `state_change`,
`ci_activity`, and `assign`.

`assign` is the one worth explaining, because it is a real request and it is
still off. On a busy repository assignment is a bulk mechanism: one that assigns
every incoming contribution to its maintainers produces hundreds of unread
assignment notifications, and a net that catches all of those is a list nobody
reads — which is the same as no net. What is genuinely assigned to you already
arrives through `github-prs` and `github-issues` under its own role, with its
conversation and its gate attached. Add it back with
`"reasons": ["mention", "team_mention", "review_requested", "assign"]`, or set
`"reasons": []` to keep everything.

The vocabulary is ephor's once it lands: GitHub's `review_requested` and
`github-prs`'s own `review-requested` are one fact and appear once on a merged
row.

**Cost.** One paginated API call per refresh, whatever the size of your feed —
it is the cheapest source ephor has. If more notices than `limit` match, the
source **fails** rather than showing you an unknown fraction of them
([§FS-001-forge-interface.6](functional-spec/FS-001-forge-interface.md#6-a-source-that-did-not-answer-says-so-and-says-which-kind-of-not)):
its whole value is that you can believe it.

---

## 6. The inbox

```bash
ephor tui              # alias: ephor inbox; opens on the Waiting screen
ephor tui --overview   # opens on the feed itself, for this launch
ephor waiting          # the Waiting screen as a command; --json for a program
```

**The Waiting screen** is what the inbox opens on
([§FS-019-waiting](functional-spec/FS-019-waiting.md#fs-019-waiting-ephor-opens-on-what-waits-on-the-reader-and-every-matter-is-one-key-away)). It answers the question a person opens ephor with — what
needs me now — in three sections, in this order:

- **Waiting on you**: every ticket parked at a gate, under every work root the
  operations board finds (§8.13), plans ephor never dispatched included, named
  by the ticket's own heading; and every poll that declares it waits on you —
  `you`, `owner`, or `author` / `reviewer` on a matter the feed says you wrote
  or are reviewing. A poll row says `waiting on <person> · not yours to move
  here`: it moves itself when its answer lands. A poll on anyone or anything
  else (the forge, a release tag) waits on the world and stays on the board.
- **New**: every matter the feed shows that is not finished and that the
  ledger records no work about — nothing has been done about it yet. A matter
  carrying a label some selector of yours excludes by name, such as
  `"labels": ["!human-discussion"]` on a recipe or an action, is **held**: it
  is listed apart, once, with the label, and offered nothing.
- **Running**: every live run, with the entry and branch the ledger handed it
  over with, the tickets it holds and how long it has been going, counted from
  the start the run published. A run between turns holds no ticket and says
  `between turns`. A run with nothing left it can do until you or the world
  answer is **paused**, and says what it waits on and when it next looks:
  `paused · waiting on a release tag (ship) · next look 23:13`, or
  `paused · waiting on you (specify)` for a gate. Paused means the run holds
  no slot ([§FS-005-dispatch.24.4](functional-spec/FS-005-dispatch.md#244-a-live-root-holds-an-agent-slot-while-something-in-it-runs-or-is-about-to)), its runtime says nothing in the
  root is ready, and at least one ticket waits at a gate or on a poll whose
  next attempt is still ahead; a ready task, or a poll that is due or comes due
  before the row is drawn, keeps `between turns`
  ([§FS-019-waiting.1.3.1](functional-spec/FS-019-waiting.md#131-a-run-with-nothing-it-can-do-says-it-is-paused-what-it-waits-on-and-when-it-next-looks)).
  Paused rows come after the running ones, marked `⏸`, and the header and the
  section count them apart: `3 running · 3 paused` in the header,
  `RUNNING · 3 · PAUSED · 3` over the section.

How long a gate has waited and what it holds back are shown only where the
runtime reports them; no file timestamp stands in. A runtime that prepares gate
briefs lists its gates, once per work root, and then a gate row carries its
brief's title and reads `human-judgment · waited 2d · holds 6 tasks`, the
gates longest waiting first; a gate whose start the runtime does not know says
`waited unknown` and comes after them, never as if it had just arrived
([§FS-019-waiting.1.1.1](functional-spec/FS-019-waiting.md#111-a-runtime-that-lists-its-gates-names-each-one-says-how-long-it-has-waited-and-what-it-holds)). The listing adds no row: a gate it does not name keeps
the row the plans gave it. An empty section is one
line, and an empty screen says `Nothing is waiting on you. No gate is open and
every matter has work laid or a recorded decision.`, then `decided today: 5 laid ·
1 needs no work`, and still shows what is running. The header ends with how old
the feed is, `refreshed 2m ago`, so a quiet screen read from an old cache says
so. Reading the work roots takes as long as the operations board does, so the
first frame says `Reading what waits on you…` until it lands. Before that, the
inbox is on the screen the moment it starts and says what it is reading while
it loads — `Reading the cached feeds of 15 projects…`, `Reading the branches of
29 checkouts — 12 done…` — rather than leaving the terminal blank, and `q`
quits there too
([§FS-019-waiting.5.1](functional-spec/FS-019-waiting.md#51-the-interface-is-on-the-screen-before-it-reads-anything)). The footer always
opens with `overview: 143 matters · 12 changed since you looked`, so a quiet
screen is never mistaken for a quiet feed. Where a watched project has
monitors with a status, the line adds `monitors: 1 down · 2 unknown · 1
overdue` and the footer `M opens them`
([§FS-021-monitors.20.1](functional-spec/FS-021-monitors.md#201-waitings-overview-line-names-the-monitors)):
the watch's own failure shows even on a quiet screen, and `M` is the page
that says which (§14.7). Where any matter the overview would show is due — its
hard deadline passed or near, or its soft deadline passed — the line says how
many before it names the monitors,
`overview: 143 matters · 12 changed since you looked   deadlines: 2 due   monitors: 1 down · 2 unknown`,
counted whether or not you have put the crossing away, and the footer's keys
offer `T timing`, the page that lists them in time order
([§FS-019-waiting.3](functional-spec/FS-019-waiting.md#3-the-header-and-the-overview-line), §15.6). `ephor waiting --json` carries the same
count by standing under `overview.deadlines`.

**Processing a new matter** happens on the row
([§FS-019-waiting.7](functional-spec/FS-019-waiting.md#7-a-new-matter-is-processed-where-it-is-shown)). Every new row says what it would be assigned —
`→ fix-gate`, `→ implement · makes its checkout · 1 more` — which is the first
entry `ephor actions --item <id>` would hand it over with. A matter no entry
hands over is offered the runtime's `triage` workflow, and says `→ triage · not
available` where the runtime offers none. A held matter is offered nothing.

| Key | On a new row |
|---|---|
| `Enter` | the processing screen: the matter and who holds it, the proposal, why it is the one, the hand, plan and checkout, and what a dry run says it would lay; `Enter` there lays it, records it and asks for a start, and `n` moves to the next new row undecided |
| `a` | choose another entry, or a workflow no entry names |
| `x` | record that it needs no rhei, with a reason; lifted when the matter moves |
| `A` | preview every unambiguous row, then process them all on `Enter` |
| `l` | open the matter itself, as `Enter` on the overview does |

The start is the sweep's own admission: `max_concurrent`, `max_active`, a pool
and the spend ceiling decide whether it starts now. Work they hold back is laid
all the same and **queued**, named in one line under Running —
`queued 2 · app/101, app/104 · global work.max_active 4 is full …` — until a
sweep starts it, whatever its recipe asked. Confirm the same entry for three
matters of one kind and the footer names the setting that would do it without
you: `fix-gate confirmed for 3 pull requests · "autorun": true and "dispatch" on
fix-gate would do it without you`. Adopting it is yours to write (§8.9).

```bash
ephor work process --item ID [--entry E] [--set INPUT=VALUE]… [--dry-run]
ephor work process --all [--project P]… [--dry-run] [--act]
ephor work dismiss --item ID --reason WORDS
```

The **overview** is the feed itself, below, unchanged and one key away: `O`
opens it from any screen, and `O` on it comes back to Waiting. `Esc` from a
screen comes back to whichever of the two you were last on. Set
`defaults.start_screen` to `"overview"` to open on the feed instead (§4).

`ephor waiting` prints the same reading. It reads the cache and the disk,
fetches nothing and writes nothing, and answers for the whole site, so the
scope selectors are refused.

Everything is organized per organization → project → category → branch. Items
nest under the branch they belong to: the branch the forge recorded for them
first, then a branch whose ticket key they carry, then a declared branch their
title names whole, with a *(not linked to a branch)* group for the rest.

A project's branches are the ones its registry row names **and** the ones it
has a workspace for on disk. You do not have to write a branch down to see its
work gathered under it: check it out — with `ephor checkout` or by hand — and
the next read picks it up, named for the directory it sits in. A branch the row
names keeps the row's word on it (its ticket, whether it is `active`); a branch
only the disk knows is shown as inactive and cannot widen what the project
claims as its own ([§FS-008-attribution.2](functional-spec/FS-008-attribution.md#2-two-stages-one-engine)). It gathers the pull requests on
it and the issues carrying its ticket key, but not issues whose title merely
mentions its name — an old `sweep` worktree does not collect "Nightly link
sweep: …". Declare it in the row to have titles count
([§FS-008-attribution.2.1](functional-spec/FS-008-attribution.md#21-a-matters-branch-is-one-it-names-never-one-its-conversation-quotes)).

### 6.1 The categories

| Category | Holds |
|---|---|
| Status | project status lines |
| My Pull Requests | pull requests you authored |
| Reviewing | pull requests you are on as a reviewer |
| CI | gate and build results |
| My Issues | issues you opened |
| Participating | issues you are in but did not open |
| Tasks | the project's own tasks, from a store in its checkout (§4.2.5) |
| Messages | conversations attached to nothing else |
| Recent | finished work, for `recent_days` |

An item is in **exactly one**, so the size of a category is the size of that
pile of work. Finished work — closed, merged, done, resolved, declined —
leaves its category for **Recent** and leaves the feed entirely once it ages
past the window. Finished work never awaits a response: it is news, not a task.
An issue with an open GitHub **blocked by** relationship remains visible in its
ordinary category and names the prerequisite beside its state, but awaits that
ticket rather than a response from you. A label or a sentence in the issue
body is never interpreted as a dependency.

Inside a category on the overview, what waits on you comes first — a matter
that needs a response, and one whose hard deadline is near or has passed — and
then what is due, by where its deadline stands and the earliest first;
everything else follows newest first, as it always did
([§FS-003-feed-categories.6](functional-spec/FS-003-feed-categories.md#6-inside-a-category-what-waits-comes-first-then-what-is-due), §15.8). `ephor feed` and
`ephor status <project>` keep their order, newest first.

### 6.2 Reading a row

```
! 5h  ✓ #24898 Fix lambda preservation  [open]  ✓253 ✗3 ⊘ blocked  (app ✓75 · plugins ✓178 ✗3)
│ │   │                                  │       │              │    │
│ │   │                                  │       │              │    └ per-repository breakdown
│ │   │                                  │       │              └ the forge refuses the merge
│ │   │                                  │       └ passed / failed / running across the whole gate
│ │   │                                  └ state, as its forge spells it
│ │   └ the branch workspace is on disk (∅ = it is not; blank = not knowable)
│ └ age of the last activity
└ needs a response ( * = merely unread, blank = read )
    ⚙ fix-gate · review   asked 4m
    └ what is being done about it — a row of its own, one per open ticket (§8)
```

**A matter with a deadline says where it stands, after its title**:
`hard deadline passed 2d ago`, `hard deadline in 37h`,
`soft deadline passed 3h ago`, `soft deadline in 5d` — red where the hard
deadline is near or has passed, yellow where the soft one passed, dim where it
is ahead. A hard
deadline near or passed also gives the row the `!` a matter awaiting your
answer carries, and a crossing you have not put away brings a read row back,
naming it: `⟳ the hard deadline passed` (§15.4, [§FS-022-deadlines.9](functional-spec/FS-022-deadlines.md#9-where-else-a-deadline-shows)).

**The work stands on rows of its own beneath the matter**
([§FS-005-dispatch.23](functional-spec/FS-005-dispatch.md#23-work-stands-on-rows-of-its-own-beneath-the-row-it-is-about)):
one per ticket the plan holds open, the one the runtime parked (`⚠ … waiting on
you`) first, each saying when it was asked for where the ledger knows. Where
nothing is open there is one row for what the last ticket decided — `✓ fix-gate
· the gate is green`, or `⊘ fix-gate · cancelled` — and an item that has moved
under its work adds a `⟳` row saying what changed. A ticket that finished with
the verdict `blocked` reads `✓ fix-gate · finished blocked`, not the verdict's
own sentence: the work is over, and nothing is waiting on you for it. Its reason
is in the verdict, which `ephor work list` prints under the row and `H` opens
([§8.7.2](#872-reviewing-a-human-gate)). The cursor reaches them, and
the keys there are the work's ([§6.3](#63-keys)).

**A row waiting on you about a file says so with one mark, `📎N`.** N counts
the files on the **newest turn** of each conversation that waits on you — its
last message together with what its author sent just before it, so a photo
followed by "is this the one?" is one turn — summed, and written as one token
whatever the number: `📎1`, `📎12`. The row never names a file. It shows no
mark once nothing waits on you, nor where the waiting turns carry no file, so a
logo on a mail you already answered is not news. The conversation names every
file ([§6.3](#63-keys)), and `ephor feed` prints the same mark
([§FS-007-matters.3](functional-spec/FS-007-matters.md#3-a-discussion-is-messages-grouped-in-a-channel)).

Branch rows say whether they are checked out, how far they trail the main
branch — summed across every repository in the workspace — and **as of when**:
`· 13 behind as of Jul 28`. Nothing in the inbox fetches, so the distance is
measured against the copy of the base this machine last pulled down, and the
date says when that was: the last time `origin/<main>` moved here, taken across
the workspace's repositories and reported as the oldest of them. A checkout
level with the base says `· level as of Jul 28` rather than *up to date* —
level as of a day you can see is a fact, "up to date" was a claim. Where no day
was ever recorded, which is what a fresh clone that has never fetched looks
like, the qualifier is simply left off: `· 13 behind`. A checkout that also
trails its own **published copy** — the pushed branch of the same name, read
per repository from each checkout's `HEAD`, and looked for first on the remote
the branch is pushed to, which is your fork where `remote.pushDefault` or
`branch.<name>.pushRemote` names one — carries a second distance in a
second color: `· 13 behind as of Jul 28 · ↓2` is thirteen commits behind the
project's main branch and two behind what was pushed of this branch. The arrow
carries no date: it is news that somebody pushed, and a stale reading of it can
only under-report. They are different
facts — main moved under you; someone (a teammate, another machine, the
forge) moved the branch itself — and a rebase answers each onto a different
ref, refreshing the reading as it goes. A tracking config that names the main branch is not a publication: it
records where the branch was cut. A repository parked on the main branch and
tracking it counts toward the first number alone — one distance never wears
both. A copy that is level shows no arrow, and a
branch never pushed shows none either — there is no copy to trail.

**On a reviewing row the state also says where you stand.** Before the colon is
the forge's word; after it is yours — `[open:approved]` is a change you have
approved, `[open:changes-requested]` one you sent back, `[open:review-requested]`
one still waiting on you. Being asked again outranks having answered, so a
re-requested review reads `review-requested` however you voted before. Where
your forge reports no verdict of yours — or where you have not reviewed — the
colon carries the reason the row is yours instead: `mentioned`, `assigned`,
`in-thread`. A verdict of your own is a capability an implementation declares
([§11.1](#111-a-forge-out-of-process)); `github-prs` reads it, and a forge that
does not report one simply never shows it.

### 6.3 Keys

**Waiting** — the first screen; one cursor over all three sections:

| Key | Does |
|---|---|
| `j` `k`, arrows | move |
| `g` `G` | first / last |
| `Enter` `l` | on a gate, its form where the runtime prepares one, and otherwise its review — the screen `H` opens (§8.7.2); on a poll, the matter's thread or the plan; on a new matter, its thread; on a running row, attach (§8.16) |
| `e` | read the plan behind a gate, poll or running row |
| `O` | the overview — and from the overview, back here |
| `;` `$` `M` `T` | the operations board, the burn page, the Monitors page and the Timing page, as from any screen |
| `D` | on a row that is a matter, set, set aside or clear its deadline (§15.6) |
| `r` | refresh underneath the screen |
| `Esc` | nothing: this is the floor |
| `q`, `^C` | quit |

A gate whose plan no matter on the feed is about cannot be reviewed by matter;
`Enter` says so, and `e` reads the plan.

**Navigator** — Stream (everything), Projects (one row per project), Detail
(one project and its branches):

| Key | Does |
|---|---|
| `j` `k`, arrows | move (skips headers) |
| `g` `G` | first / last |
| `Tab` | Stream ↔ Projects |
| `Enter` `l` | thread screen; on a project row, drill in |
| `o` | open in the browser |
| `v` | thread screen, strictly |
| `c` | the gate screen |
| `w` | the work screen (§8) |
| `x` | the action menu (§7) — commands and work alike, on an item and on a branch row |
| `C` | check out the branch this row is about (§7.1) — offered where the row says `∅ not checked out` |
| `m` `d` `Space` | mark done |
| `s` | settle the conversation at its source — offered where its source can (below) |
| `a` | mark everything visible done |
| `u` | unread-only ↔ everything |
| `;` | the operations board (§8.13) — from any screen |
| `$` | the burn page (§9) — from any screen |
| `M` | the Monitors page (§14.7) — from any screen |
| `T` | the Timing page: what is due, in time order (§15.6) — from any screen |
| `D` | set, set aside or clear the deadline of the matter on the row (§15.6) |
| `O` | the Waiting screen — and from any other screen, the overview |
| `[` `]` | previous / next project (Detail) |
| `Esc` `h` | back |
| `r` | refresh underneath the screen — the projects it was opened over, and in Detail only that project |
| `R` | refresh one source, or one capability of it, over the same projects (below) |
| `q`, `^C` | quit |

**On a work row the keys are the work's**, and they displace the ones they
share a letter with — the footer says which, measured against the row the
cursor is on rather than against the screen:

| Key | Does |
|---|---|
| `c` | take *that* ticket back (§8.7) — not offered on a row whose work is over |
| `a` | attach to the run holding it (§8.16); says so where nothing is running |
| `e` | read the plan the row is a line of |
| `Enter` `o` `w` `x` `m` `s` | the matter above it, as on its own row |

`r` does not take the terminal. The fetch runs on a thread of its own, so
every other key still answers while it is in flight — read, act, mark done,
or quit, and a run you walk out on is abandoned rather than waited for. Each
project takes its place in the feed as its own sources answer, rather than
the whole run landing at the pace of the slowest forge, and the header carries
`Refreshing graal (3/7)…` for as long as it is running: a screen that stays
live is also a screen that looks finished, and a half-filled feed read as the
whole answer is the same lie as an empty section that only means "not asked
yet". The projects are still asked one at a time, so the refresh costs your
forges exactly what it did before. Pressing `r` again during a run says
`Already refreshing` rather than starting a second one.

`R` asks less. It opens a picker over the sources the projects in view are
answered from — their own bindings first, then the site's — and, once you
choose one, offers its whole answer and, for a forge reached out of process,
each capability it declared: `gdev  issues only`. What it starts is the
request `ephor refresh --source gdev --only issues` makes (§4.1), run beneath
the screen exactly as `r` is; a choice the command line refuses is refused
here with the same reason, before anything is asked, and the line the run
leaves names the flags it ran with
([§FS-011-command-line.9.2](functional-spec/FS-011-command-line.md#92-a-refresh-narrowed-to-one-source-or-one-capability)). `R` on the work screen and on the burn page keeps
the meaning it has there.

**Thread screen** — the recorded conversation in full, each message a card with
its author, age, text, the files on it and its reactions:

| Key | Does |
|---|---|
| `j` `k` | previous / next message |
| `f` `b` | page |
| `g` `G` | first / last |
| `+` | react (`←`/`→` or `1`-`8` choose, `Enter` posts) |
| `t` | tick the selected task |
| `e` `p` | edit / post a drafted reply; on a stale draft `e` types your own reply from its words (§8.12) |
| `r` | type your own reply in `$EDITOR`; the status line asks once, and `y` sends it (§8.12) |
| `n` | ask for a new draft of a stale one, where its recipe still applies (§8.12) |
| `s` | settle the conversation at its source — offered where its source can (below) |
| `x` | actions · `o` open · `m` done · `;` ops · `Esc` back |

`+` and `t` are offered on the selected message rather than on the screen, so
the footer changes as you move: a message its forge will not take a reaction
for never advertises `+`, and `t` appears only on a task still open. The
palette is GitHub's eight: 👍 👎 😄 🎉 😕 ❤️ 🚀 👀. A forge that does not
declare the `reactions` capability is display-only.

**Files.** Each file its source named on a message is a line of its own under
the message's words, `attached: IMG_2041.jpg (image/jpeg, 1.8 MB)`, with
whatever the source did not report left out — `attached: Photo` is a file
whose source gave only its name. A name is the sender's and is shown on one
line, whitespace collapsed and control characters dropped. Nothing is fetched:
the line is what the source said about the file, and to see the file itself you
open the conversation where it lives. `ephor thread` prints the same lines, and
its `--json` carries each message's `attachments` without the source's own id
([§FS-011-command-line.4](functional-spec/FS-011-command-line.md#4-a-conversation-and-the-moves-inside-it)).

**Tasks.** Where a forge tracks tasks — a checklist item, a blocker comment, a
review task — the message carrying one renders with its box, ☐ or ☑, and `t`
ticks it in place. That is the whole of a bot checklist: read the sentence,
agree with it, move on, without a browser.

A box also answers the thread. An unresolved task keeps its conversation
awaiting you however it ended, and a resolved one answers it even though a
robot had the last word — which is what keeps a pull request whose boxes are
all ticked from sitting in the inbox forever
([§FS-003-feed-categories.4](functional-spec/FS-003-feed-categories.md#4-a-conversation-is-answered-in-whatever-form-the-forge-recorded-it)).

**Settling.** Marking a row done is ephor's own: the mail you answered from
the feed is still in the inbox it came from. Where a source declares that it
can settle a conversation, `s` — on the conversation's row, or anywhere in its
thread — asks that source to put it away the way that place does: a mail
thread archived, a chat marked done. The key appears only where the source
declared it, and `ephor settle ID` is the same move from the command line;
`--dry-run` says which source it would ask about which conversation, and asks
nothing that writes. Once the source accepts, the row is marked done exactly
as `m` marks it, and the conversation's next message brings it back with
`⟳ the conversation moved`. Settled is not answered: whether a thread awaits
you is still read off its messages. Nothing else settles — not reading, not
`m`, not `mark-read`, not a reply, not a dispatch — and a source that cannot
settle is named in the refusal, `mail-me cannot settle a conversation at its
source`, whichever row `s` was pressed on
([§FS-011-command-line.4](functional-spec/FS-011-command-line.md#4-a-conversation-and-the-moves-inside-it)).

**Gate screen** (`c`) — the per-repository counts spelled out and the forge's
own reasons for refusing, verbatim: `j`/`k` scroll, `x` actions, `o` open,
`Esc` back.

**Work screen** (`w`) — §8.7.

---

## 7. Actions

`x` on any item summons its menu: `j`/`k` + `Enter`, or `1`-`9`, `Esc` cancels.
Everything that can be done about the row is on it — the commands that run
here, and the work that can be handed to an agent (§7.6) — so *what can I do
about this* has one answer rather than depending on which key you knew. The
footer says what `Enter` would do on the entry you are standing on, because it
is not the same thing on all of them.

`x` on a **branch row** summons the branch's own: what ephor recognizes about
the checkout — the two rebases (§7.1), and the checkout where the workspace is
not there yet. Nothing else is on it, because a source's, a project's and a
person's entries — and the recipes — are selected against an item, and a
branch row has none.

### 7.1 Quick actions

Entries ephor has without being told, on an item where it already knows what
the problem is ([§FS-004-quick-actions](functional-spec/FS-004-quick-actions.md#fs-004-quick-actions-a-problem-ephor-recognizes-arrives-with-the-action-for-it)).
They lead the menu, and configuration adds to them rather than replacing them.

Today, seven:

**`✗ see the CI failures`** on a pull request whose gate is red — the check
list as the forge reports it, then every failed job's log, paged. It is offered
only where it would work: the gate is failing, the item still names its pull
request, and the tool that reaches it is installed.

**`⟳ restart what failed`** and **`⟳ restart the whole gate`** on an item
carrying a gate ([§FS-004-quick-actions.9](functional-spec/FS-004-quick-actions.md#9-a-gate-is-offered-the-restart-in-two-shapes)).
The first is the ordinary case — a runner died, a mirror was unreachable, the
same flake landed on the same job again — and it asks for that work back
without re-running the whole gate. *How much* less is the forge's to say, and
the row says which (below). The second is for when the merge commit itself is suspect: the
base moved under the change, a cache was poisoned, and the green results are as
untrustworthy as the red ones. Re-running everything to recover one job is an
hour of a shared machine pool, which is why it is a separate keystroke, and why
it asks before it runs.

A **red** gate gets both. A gate that is not red — green, still running,
blocked on an approval — gets only *restart the whole gate*, the one that still
has something to do there. An item with no gate at all gets neither.

Both run beneath the screen as jobs ([§8.14](#814-jobs--what-ephor-runs-beneath-the-screen)):
a restart asks nothing and the gate answers minutes later, so the interface
stays where it is and the log says what was asked for. On GitHub they resolve
the pull request's head commit and re-run its workflow runs — `--failed` is
GitHub's own *rerun failed jobs*, so *restart what failed* really is per-job —
and a check that is not a workflow run, an external status somebody else's
system wrote, is named rather than silently skipped. On a project whose forge
is reached through an extension, the same two entries run `ephor restart`
([§12.1](#121-every-command)) and the forge answers what it actually asked for.
On a watched branch's row (§5.1) all three entries name the red runs the row
carries rather than a pull request, so they never look the runs up again. On
GitHub, *restart what failed* re-runs those runs' failed jobs and *restart the
whole gate* re-runs each red run whole; a workflow that is green on the branch
is left alone.

Read the row before you press it. Where a forge starts its gate as a whole
rather than job by job, *restart what failed* is the failing gate **and
everything downstream of it** — the entry says `restart what failed, and
downstream` there, because on a gate spanning a tree that can be most of the
tree ([§FS-006-project-interface.6](functional-spec/FS-006-project-interface.md#6-the-gate-is-the-projects-in-three-verbs)).

**`⤴ rebase onto <main> (13 behind as of Jul 28)`** wherever there is a branch
workspace on disk and the project names a `main_branch` to replay onto
([§FS-004-quick-actions.6](functional-spec/FS-004-quick-actions.md#6-a-branch-that-trails-its-main-branch-is-offered-the-rebase)).
It is offered whether the branch measured behind or level — `(level as of Jul
28)`, or just `(level)` where no fetch was ever dated — because that reading is
only as fresh as the last fetch and this is the move that would refresh it: the
replay fetches first, so a branch that went stale without this machine hearing
about it is exactly the branch you want the entry on. A branch genuinely level
replays onto nothing and says so.
Any row that resolves to that workspace carries it — a pull request, an issue,
a status a source filed about the same change — and **so does the branch row
itself** in the detail view, which is where the `13 behind as of Jul 28` you
are reacting to is written. It runs `ephor rebase` in that checkout — fetch, replay, and an
answer per repository, every repository in a poly-repo workspace. Where the
replay stops in a conflict, it opens the ticket about it instead of leaving you
with a half-finished rebase and no record of it ([§8.11](#811-rebasing-a-branch-that-has-fallen-behind)).
A project whose registry row names no `main_branch` is not offered this one:
there is no base to name, and the entry would have nothing to say.

**`⤴ rebase onto <remote>/<branch> (2 behind as of Aug 11)`** on the same
checkouts and the same rows, about its own **published copy** instead —
somebody else pushed to your branch ([§FS-004-quick-actions.8](functional-spec/FS-004-quick-actions.md#8-a-branch-that-trails-its-own-published-copy-is-offered-the-rebase-onto-it)).
It follows the entry above in both respects: offered wherever there is a copy
to replay onto, behind it or level, and dated from that copy's own ref rather
than the base's — a fetch dates only the refs it actually brought down, so the
two days rarely match.
`<remote>` is wherever the branch was pushed: your fork's name, in a checkout
that pushes to one, while the entry above still counts against the remote the
project is fetched from.
This one needs no `main_branch` at all: each repository resolves its own copy,
so a project that names no main branch is still offered it.
It runs `ephor rebase --upstream`, which replays each repository onto its own
copy rather than onto one branch name for the whole workspace, and reports a
repository that has published nothing as exactly that. A repository whose copy
simply *is* its base — a workspace repository parked on the main branch and
tracking it — has its distance counted by the entry above alone, so it neither
inflates this entry's number nor names its ref; a workspace of nothing but
such repositories is not offered this entry at all, because it would run the
entry above under another name.

**`⇣ check out <dir>`** on an item whose branch workspace is *not* on disk, for
a project that keeps one checkout per branch
([§FS-004-quick-actions.7](functional-spec/FS-004-quick-actions.md#7-a-workspace-that-is-not-there-is-offered-the-checkout)).
It runs `ephor checkout`, which needs nothing configured — the project's
`branch_root_template` says where the workspace goes, its type says which
repositories it holds, and its `main_branch` says what a new branch grows from.

**Unless the project bound a `checkout` command, and then that command is the
maker** — wherever the checkout is asked for, not only from this row: this key,
`ephor checkout` typed by name, a program state in a machine, and the dispatch
that mints the workspace for work about an issue with no branch (§8.18) all
summon it ([§FS-006-project-interface.8](functional-spec/FS-006-project-interface.md#8-the-checkout-contract)).
A binding honoured on some of those and not the others is a seam that is not
done, and it fails in the quietest way there is: a site that declared a sparse
slice would get a whole tree from every path but one, with nothing to report,
because a directory is there either way. What is verified afterwards, what it is
told, and what a command that returns without making the workspace comes to are
in §7.2.

Everything from here to the end of this entry is what **ephor's own git** does,
which is what answers where no command is bound.
Each repository gets its own working tree: the branch itself where that
repository has it, and a new branch of the same name off the main branch where
it does not, which is what a change touching one repository of a tree looks
like on disk. Where a repository already has the branch but the forge does
not, it is checked out as it stands and reported *published nowhere*, naming
what its tracking configuration records — never claimed as tracking a branch
the forge has. Nothing is pushed and no tracking configuration is written or
rewritten either way. A repository whose branch another working tree is
already holding is reported and left alone — git refuses that, and it is
right to. Run it on a
workspace that is already there and it leaves every repository alone; run it on
one holding only some of the project's repositories and it makes the rest,
because a directory is not a workspace and this is the command that answers
whether one is whole.

**`C` on the row runs it too.** The row already says `∅ not checked out`, so
the move is a key there rather than only an entry in the menu opened over it
([§FS-004-quick-actions.7.2](functional-spec/FS-004-quick-actions.md#72-the-offer-is-a-key-on-the-row-that-says-the-workspace-is-missing)):
on the matter's row, on the work rows beneath it, and on the branch's own row,
including the rows under *(not linked to a branch)*, which is where a matter
whose branch nobody has checked out usually sits. It is the same entry the menu
holds — including your own `checkout` command where the project configures one
— so the two cannot come apart. The footer teaches `C` only on a row whose
workspace is missing.

**And the workspace gets a work store.** A branch workspace ephor makes is a
place work can be handed to, not only a pile of repositories: the runtime is
asked for a project of its own in the work root ephor resolves — `panta/` under
the workspace, unless `work.root` says otherwise — and ephor's state machine
goes in beside what it wrote
([§FS-006-project-interface.7](functional-spec/FS-006-project-interface.md#7-the-projects-own-tasks-are-read-where-they-live)).
The directory ignores itself, so `git status` in the checkout is unchanged by
it. A workspace that was already there is owed this too — made before ephor did
this, or made by your own `checkout` command — so asking for the checkout again
on a whole workspace is how a missing store is repaired
([§FS-004-quick-actions.7.1](functional-spec/FS-004-quick-actions.md#71-a-workspace-that-is-there-is-still-owed-its-store)):
it says `already checked out` and then `task store at <dir>` if it made one.
Where the runner is not on `PATH`, ephor writes the store it can and says on
standard error what it could not do; the checkout itself still succeeds.

**And it says how far behind that workspace is** —
`/w/widget/you/ABC-42 is already checked out, 115 behind main (as of Sep 10).`
The distance was measured already: the branch row for that very directory
states it, one command away, and somebody asking for a checkout is about to
work in it, which is the moment the fact is worth something and the only
moment it is free. Found afterwards, it is found by the change that will not
land. It is the same fold over the same forest the row renders, so the two
surfaces cannot say different things about one workspace, and under `--json` it
is a `behind` field like any other fact the prose gives. A project that names
no `main_branch`, and a workspace on which nothing could be measured, state no
distance rather than an invented zero.

It is also the step that runs *before* any other action on a missing workspace.
Pick `⧉ open the diff` on a branch you have never checked out and ephor checks
it out first, then runs what you picked in it. Configure a `checkout` command
for the project and yours runs instead ([§7.2](#72-configured-actions)) — from
here, from `ephor checkout`, and from the dispatch alike; the difference is only
whether anyone expects to want their own.

**`⌫ retire the leftover work of this finished matter`** on a matter the cache
says is finished, while the ledger records work about it that was not retired,
with or without a checkout: a matter whose checkout is already gone is the
commonest case
([§FS-004-quick-actions.10](functional-spec/FS-004-quick-actions.md#10-a-finished-matters-leftover-work-is-offered-retirement)).
Under `ephor actions --project P --branch B` it is offered on a branch only
where the branch belongs to exactly one such matter. Where it is not offered,
the row stands blocked with the reason, and `actions run retire` refuses with
it: the item is still open; the work recorded about it was all retired already;
or the branch carries several matters, named, so you retire each with `--item`.
A matter with no recorded work, or an open one whose work was all retired, has
no row. It runs
`ephor work retire --item ID` (§8.7.3). The cache only makes the offer: the verb
asks the forge again, so an offer made from a stale cache is refused with the
guard's own sentence. It asks first, so `actions run retire` needs `--yes`, and
it runs where you asked rather than beneath the screen, because what moved and
where the record is are the answer.

### 7.2 Configured actions

```jsonc
{
  "actions": [
    { "icon": "⎇", "description": "check out the PR branch",
      "command": "gh pr checkout -R \"$EPHOR_REPO\" \"$EPHOR_NUMBER\"",
      "kinds": ["pr"] },
    { "icon": "🧪", "description": "run the tests", "command": "just test" }
  ],
  "projects": {
    "widget": {
      "checkout": { "description": "create the branch workspace",
                    "command": "git worktree add \"$EPHOR_WORKSPACE\" \"$EPHOR_BRANCH\"" },
      "actions": [
        { "icon": "💡", "description": "open the app in the editor",
          "command": "nohup $EDITOR \"$EPHOR_WORKSPACE/app\" >/dev/null 2>&1 &",
          "requires_checkout": true }
      ]
    }
  }
}
```

| Field | Meaning |
|---|---|
| `id` | what an entry of the same name overrides (§7.6); empty is anonymous |
| `icon`, `description` | the menu row |
| `command` | run with `sh -c` in the item's checkout |
| `agent` | ask for work instead of running a command — a `brief`, or the `brief_file` it is kept in; see below |
| `cwd` | where it runs: `workspace` (default), `root`, or `repo:<name>` |
| `kinds` | restrict to item kinds; empty offers it everywhere |
| `when` | which items it is offered on, in the language recipes use (§8.3) |
| `requires` | capability rungs it needs (§7.5); an unmet one shows its reason |
| `requires_checkout` | the action needs the item's branch workspace on disk |
| `branch` | on an entry that hands work over, the branch that work belongs on where the item has none (§8.18) |
| `confirm` | ask before running it: the second Enter on the row runs it |
| `background` | run it beneath the interface as a job rather than taking the terminal (§8.14) |
| `window` | run its program in a window of your own instead of taking the terminal (§8.16) |

`kinds` is the older spelling of `when.kinds` and still works; `when` is the
whole language — roles, gate, `needs_response`, sources, `behind` — so an
action can be offered exactly where a recipe would be.

**An entry may ask for work instead of running a command.** Write an `agent`
block and no `command`, and the entry becomes a ticket rather than a process
([§FS-005-dispatch.1](functional-spec/FS-005-dispatch.md#1-a-recipe-decides-which-items-deserve-work-and-what-to-ask-for)):

```jsonc
{ "id": "changelog", "icon": "✎", "description": "write the changelog bullet",
  "when": { "kinds": ["pr"], "roles": ["author"] },
  "agent": {
    "brief": "Write the changelog bullet for {title}, in house style.",
    "state": "fix",          // optional; the shipped machine's working state
    "hand": "luna:high"      // optional; who does it (§8.4)
  } }
```

| Field | Meaning |
|---|---|
| `brief` | what the ticket asks for, with `{placeholders}` filled from the item (§8.2) |
| `brief_file` | the file those words are kept in, read when the ticket is written (§8.3) |
| `state` | the state a fresh ticket starts in; the shipped machine's working state unwritten |
| `hand` | who does it — the second of the seven steps in §8.4 |

That entry **is** a recipe (§8.3): the same selector, the same brief, the same
hand, dispatched by the same path the work screen's key uses, into the same
plan and the same ledger. It takes its id, icon, description and `when` from
the entry, which is why an agent entry needs an `id` — the id names its ticket
and is the key a `work.hands` table answers by. `command` and `agent` are
mutually exclusive and one of them is required: an entry that has both, or
neither, is refused when the file is read. Inside `agent`, `brief` and
`brief_file` are the two doors the words may come through and they compose, but
an entry writing neither is refused there too, naming it.

**The checkout dependency.** A project may define one `checkout` command whose
contract is to make `$EPHOR_WORKSPACE` exist — ephor verifies afterwards rather
than trusting it
([§FS-006-project-interface.8](functional-spec/FS-006-project-interface.md#8-the-checkout-contract)).

That command is **the maker of this project's branch workspaces, on every path
that makes one**: the `C` key and this row, `ephor checkout` typed by name, a
program state in a machine, and the dispatch that mints a branch for work about
an item that has none (§8.18). It is summoned only where the workspace is
**absent** — a directory that is there is never handed back to a command written
to create it, so asking a second time reports *already checked out* and repairs a
missing store instead (§7.1) — and it runs in the project's **root**, which is
what lets it reach the checkouts beside the one it is making.

What ephor holds it to when it returns:

- **The directory, every repository the project declares in it, and a repository
  of this project in it at all** — the same fold that answers whether any
  workspace is whole. The last clause is what a project with no declared forest
  needs: nothing can be absent from such a directory, so without it a bare one
  would answer *whole*. It is refused in the fold's own words instead — *no
  repository of this project is in it*. A project whose rows all say
  `update_mode: skip` is not one of those: the row says not to *update* the
  repository and declares it all the same, so the fold has something that can be
  absent and the refusal names which — *ce, ee not on disk there*. One the
  command did not make
  is named and the checkout is refused rather than completed; ephor's git does
  **not** fill in a tree it did not make, because the command owns what a
  workspace of this project is. That holds of the directory such a refusal
  leaves behind, on whichever path asks next: it is there without being a
  workspace, so it is named and refused again rather than read as checked out
  (§7.1), and removing it is what gets the site the checkout it declared. The
  same one question either way — before the command is summoned, after it
  returns, and on the dispatch's own path — because two of them calling a
  directory whole while the third refuses it is the same silence, one ask later.
- **A non-zero exit is the checkout not made**, and the code is said. `75` is
  among them: everywhere else it means *parked* (§7.3), but a workspace either
  exists or it does not.
- **Nothing happens behind a checkout that was not made** — no work store, no
  plan, and nothing dispatched. `ephor work dispatch` about such an item reports
  the checkout's own refusal and writes nothing, and so does the next one: the
  directory the refusal left behind is not a workspace, and a dispatch that read
  it as one would put a plan in a tree holding none of the project's
  repositories. That is true of **every branch workspace of the project**, not
  only one a `branch` template minted — a matter already on a branch resolves to
  the same kind of directory — and the refusal comes before the recipe's opening
  move rather than after it. A project that keeps **one checkout at its root** has
  no branch workspace to make (§7.2), so that directory is never judged this way
  and a repository missing from it refuses nothing.
- **The work store is ephor's to add** once the directory is whole, on the first
  ask as much as the second: making the repositories is the command's contract
  and the store is never its to make, and the dispatch cannot wait for a second
  ask because the plan it is writing lands there (§7.1).
- **`--from` is refused** where a command is bound, naming the input it came in
  on: what a branch is grown from is then that command's to decide, and ephor has
  nothing to pass it a base through. Nothing inside ephor passes one, so this is
  reachable only by a person who typed it.

A command may **wrap ephor's own checkout** — `ephor checkout … && ./after.sh` —
and the nested one makes the workspace with git rather than summoning the command
again; `EPHOR_CHECKOUT_MAKING` (§7.3) is what ends it.

Actions marked `requires_checkout` are
gated on it: when the workspace is missing the menu annotates them *(will check
out first)* and running one chains checkout → action. On an item linked to no
branch there is no workspace to make, so they show *(unavailable)* with the
reason on the row itself — and `Enter` there leaves the menu standing rather
than taking it down to repeat in the header what you are already reading. An
entry that *hands work over* has one more way out: `branch` names the branch
that work belongs on, and ephor makes its workspace (§8.18).

**Where a command runs.** In the item's checkout, resolved org → project →
branch: the item is matched to its registry branch, and if that branch
workspace exists on disk the command runs there; otherwise it runs in the
project root. The interface leaves the screen entirely while it runs — so
`lazygit`, an editor, a pager all work — and returns on Enter.

**Unless the entry says it needs nobody.** `"background": true` runs it as a
job instead: the interface stays where it is, the job gets a row on the
operations board, and its output goes to a log you can read then or later
([§8.14](#814-jobs--what-ephor-runs-beneath-the-screen)). The default is the
terminal precisely because of the sentence above — an editor started beneath
the screen is a program nobody can type into. ephor's own `⤴ rebase` entries
set it themselves: a replay asks nothing.

### 7.3 The environment

| Variable | Value |
|---|---|
| `EPHOR_PROJECT`, `EPHOR_ROOT` | project id and its registry root |
| `EPHOR_WORKSPACE` | the checkout the command runs in (also the cwd) |
| `EPHOR_ORG` | the organization the registry places the project in, empty where it places it in none |
| `EPHOR_ORG_ROOT` | where that organization is rooted, empty where the organization declares no `root` |
| `EPHOR_BRANCH`, `EPHOR_TICKET` | provider-recorded branch, or the matched registry branch and its ticket |
| `EPHOR_ITEM_ID`, `EPHOR_SOURCE`, `EPHOR_KIND` | item identity (`pr`/`ci`/`issue`/`msg`/`status`) |
| `EPHOR_TITLE`, `EPHOR_URL`, `EPHOR_STATE` | display fields, empty when absent |
| `EPHOR_REPO`, `EPHOR_NUMBER` | best-effort `owner/name` and number |
| `EPHOR_SOFT_DEADLINE`, `EPHOR_HARD_DEADLINE` | the matter's deadlines in force, whoever set them, each an RFC 3339 instant in UTC, empty where there is none (§15.8, [§FS-006-project-interface.3](functional-spec/FS-006-project-interface.md#3-a-summons-environment-in-exit-code-and-answer-out)) |
| `EPHOR_RAW` | the item's whole raw JSON, for `jq` |
| `EPHOR_META_<KEY>` | what the matter's own source said about **this matter**, one variable per key it carries — the key upper-cased in ASCII with `-` written `_`, so `context` arrives as `EPHOR_META_CONTEXT` and `roll-out` as `EPHOR_META_ROLL_OUT` ([§FS-006-project-interface.3](functional-spec/FS-006-project-interface.md#3-a-summons-environment-in-exit-code-and-answer-out)) |
| `EPHOR_META_KEYS` | which of those names are this matter's: the carried keys, one per line, always set and empty where there are none |
| `EPHOR_ANSWER` | a file to write a structured answer to, if the command has one ([§FS-006-project-interface.4](functional-spec/FS-006-project-interface.md#4-the-answer-envelope)) |
| `EPHOR_REPOS` | the workspace's repositories, one per line, in the order the project declares — what to fold over ([§AR-004-forest.1](architecture/AR-004-forest.md#1-folds)) |
| `EPHOR_CHECKOUT_MAKING` | set only for a project's `checkout` command: what is being made, one `project:branch` per line, outermost first ([§FS-006-project-interface.8](functional-spec/FS-006-project-interface.md#8-the-checkout-contract)) |

**Read `EPHOR_META_KEYS` before any `EPHOR_META_*`.** A summons does not start
from a cleared environment, so every fixed name a matter can answer is also set
— empty — where there is no matter to answer it. An open namespace cannot be
emptied that way: ephor cannot blank an `EPHOR_META_CONTEXT` it has never heard
of, and a script reading one would be reading whatever launched ephor. The
contract is that an `EPHOR_META_*` variable is this matter's **only if its key
is listed in `EPHOR_META_KEYS`**. Two keys that fold to one variable name — a
`roll-out` and a `roll_out` in the same block — set no variable at all, the
refresh that read them says so like any other drop, and both stay readable under
`meta` where a selector and a template name them unambiguously.

**`EPHOR_META_*` reaches a command ephor summons, and not a runtime's own state
program.** The two `meta`s are different things that never meet: this one is
what a matter's *source* said about it, and the `{meta.<key>}` a `states.yaml`
renders ([§8.5](#85-a-script-in-front-of-the-agent)) is the ticket metadata
*ephor* wrote, which is the closed list of identifiers. `meta` is read-only inward, so nothing
a source said is written into a ticket and nothing a source said is in the
environment ephor hands the runtime. A state program that wants such a fact gets
it from the brief, where a template named it.

Both organization names are **always defined**, and empty is their answer where
there is none — membership and the root are absent independently, so a project
in an organization that declares no `root` gets its id and an empty root. They
are never left unset, because a summoned command inherits the environment ephor
itself was launched with: an unset name would not be absent but whatever the
shell that started ephor held, and a project in no organization would read some
other organization's name as its own. So test them rather than trusting them —
`[ -n "$EPHOR_ORG" ]` before building anything from either, never
`${EPHOR_ORG:?}`, which can no longer fire
([§FS-005-dispatch.6.1](functional-spec/FS-005-dispatch.md#61-the-work-root-is-a-template-and-it-may-reach-above-the-project)).
A work root template is the one place ephor makes that check for you: one
naming `{org_root}` with no answer is refused by name rather than rendered
(§8.4).

Exit codes are read the same way wherever a command is summoned from: `0`
done, non-zero failed, and `75` **parked** — not applicable now, ask again
later ([§FS-006-project-interface.3](functional-spec/FS-006-project-interface.md#3-a-summons-environment-in-exit-code-and-answer-out)).
The one exception is a project's `checkout` command, where `75` is the checkout
not made like any other non-zero (§7.2).

**A project's `checkout` command reads two of these differently**, because it is
asked about branches nobody has cut and with no matter behind it at all
([§FS-006-project-interface.8](functional-spec/FS-006-project-interface.md#8-the-checkout-contract)).
`EPHOR_BRANCH` is **the branch this checkout is making** — for a minted workspace
the rendered name nobody has cut yet (§8.18), not whatever the matter carries,
because the matter's answer would be empty exactly where the command needs one.
And where there is no matter — `ephor checkout --project widget --branch spike`,
typed by a person — the matter's own names are **present and empty** rather than
absent: a summons does not start from a cleared environment, so a name left unset
would be inherited from whatever launched ephor and a command reading
`$EPHOR_TITLE` would read some other matter's. Such a call runs the command
rather than refusing; there is nothing about a matter that making a workspace
needs. `EPHOR_CHECKOUT_MAKING` is what lets that command wrap `ephor checkout`
without summoning itself for ever: an operation that finds its own
`project:branch` already in the list makes the workspace with git instead.

### 7.4 One-off commands

The last entry of every menu is **`⌨ run a command here…`**. Type a shell
command and it runs exactly as a configured one does — same checkout, same
environment, same handover of the terminal. The menu opens even when nothing is
configured, because that is when this entry matters most
([§FS-005-dispatch.10](functional-spec/FS-005-dispatch.md#10-what-ephor-offers-is-not-a-limit-on-what-can-be-asked)).

### 7.5 Why something is not offered

What a project can do is a ladder, and every feature names the rungs it needs
([§FS-006-project-interface.10](functional-spec/FS-006-project-interface.md#10-capability-rung-by-rung)).
A rung you do not hold degrades exactly the features that named it, and the
reason is shown where the feature would have been — never an error, never
silence. `ephor capabilities` prints the whole table for a project, which is
the cheap way to ask this question outside the inbox
([§4.3.2](#432-what-a-project-can-do--capabilities)).

| Rung | Held when | Buys |
|---|---|---|
| observable | a registry row and at least one source **answering** at the last refresh | the watch |
| placed | the project's root is on disk | actions and update |
| branch-addressable | the row has a `branch_root_template` | a workspace per branch |
| checkout-able | a checkout command is bound, or a checkout is on disk to grow one from | work that edits |
| checkable | `check.sh`, `check-style.sh`, or `smoke-test.sh` at the root, **or** a manifest `checks` block (§4.2.3) | verification that means something |
| gated | a source reports a gate, **or** a manifest `ci` block binds one (§4.2.4) | failure dossiers and the restart |
| tasks | a `panta/` or `.beads/` store at the root, in any branch workspace on disk, or one a manifest declares (§4.2.5) | the project's own tasks as matters |
| cleanable | `clean.sh` at the root, a manifest `clean` key, or your `projects.<id>.clean` (§8.11.2) | giving an idle checkout's build output back |
| workable | the configured runner is on `PATH` | running the work |

The ladder is resolved per project when the inbox loads, when a refresh
finishes, and after a checkout — it costs a handful of `stat` calls and never
runs anything. What it says is nonetheless what *was* true when it was
resolved, so a command about to run re-checks the two things it leans on (its
directory, and its script if it names one) and fails as the world rather than
from the table
([§AR-005-capabilities.3](architecture/AR-005-capabilities.md#3-the-table-is-honest-about-time)).

An entry — yours or the project's — names the rungs it needs in `requires`,
and an unmet one leaves the row where it is, marked with the ladder's own
sentence. A word that is not a rung is *also* refused, by name: a requirement
nobody checks would be worse than one nobody wrote.

### 7.6 Four places a menu entry comes from

The menu is assembled in provenance order
([§FS-006-project-interface.9](functional-spec/FS-006-project-interface.md#9-offers-the-projects-actions)):

1. **what ephor recognized** — a source's own quick actions (§7.1), the rebase
   on a branch that is here, the checkout on a workspace that is not there;
2. **what the project offers** — the `actions` of its `ephor.json` (§4.2.1),
   under the trust your row extends to it;
3. **what you configured** — `actions` and `projects.<id>.actions` (§7.2);
4. **what can be handed over** — the recipes that apply to this item (§8.3),
   marked with `→` and the hand that would get them
   ([§FS-005-dispatch.1](functional-spec/FS-005-dispatch.md#1-a-recipe-decides-which-items-deserve-work-and-what-to-ask-for)).

On an entry that hands work over, **`t` opens the picker**
([§FS-005-dispatch.14](functional-spec/FS-005-dispatch.md#14-who-does-the-work-is-chosen-and-defaulted-per-project)):
the roster's hands in one column and, beside a hand that declares efforts,
those efforts in a second — absent where it declares none, which is every
hand on a machine with no model profiles. Arrows move between the columns,
`j`/`k` within one, `Enter` dispatches the entry to what is highlighted,
`Esc` returns to the menu. An unavailable hand is listed with its reason and
cannot be chosen; a hand the project's `permitted_hands` excludes is not
listed at all; with an empty roster there is no picker and the entry
dispatches as it always did. The pick is for that one dispatch alone — the
first of §8.4's seven steps — and nothing remembers it: the next dispatch of
the same action resolves from the tables again.

The picker reads the selected entry's branch and work root, so a checkout
fix and a project sweep can offer different hands in the same menu
([§FS-005-dispatch.6.1](functional-spec/FS-005-dispatch.md#61-the-work-root-is-a-template-and-it-may-reach-above-the-project)).
Moving to another row and opening `t` uses that row's choices, including an
empty list. In `actions --json` and `work offers --json`, each agent offer's
`roster` carries this authoritative list. The top-level `actions` roster
remains for compatibility; it does not supply choices for another root.

Where two entries share an `id`, the later one wins **in the place the earlier
one held**: yours beats the project's beats the shipped one, and the key that
ran a thing goes on running that thing. An entry with no `id` overrides nothing
and is overridden by nothing, which is what every action written before ids
existed is.

Recipes are the exception to that rule, and in the other direction: a recipe
whose id the menu already carries is **dropped**, because that entry is what
hands the work over when it cannot finish. `rebase` is the case — the key runs
the replay and opens the ticket only where git stops (§8.11) — so a stale
branch shows one rebase row, not two. `x` and `w` therefore answer the same
question: `w` is the whole work screen for an item, with the plan and what each
ticket reached; `x` is the same recipes among everything else you could do
about the row.

That is the whole difference between the four: an offer is selected, gated,
run, and refused exactly as your own action is — it is only invoked by you, and
never runs on its own.

---

## 8. Work

An item plus a **recipe** becomes a ticket in a rhei plan, written into the
checkout that item's branch resolves to. ephor writes files and nothing else —
no comment, no push, no pull request — and then keeps the ledger
([§FS-005-dispatch](functional-spec/FS-005-dispatch.md#fs-005-dispatch-what-ephor-watches-it-can-hand-to-an-agent-runtime)).

### 8.1 The loop

```bash
ephor refresh                                     # what happened
ephor work dispatch --dry-run --updated-within 14 # what would be handed over
ephor work dispatch --updated-within 14 --act     # hand it over (--act above one project)
ephor work run --act                              # let the runtime work it
ephor work                                        # what it made of it
```

and afterwards, whenever the world moves — a new comment, a gate that turned
red — `ephor refresh && ephor work sync --act` writes the next round and
`ephor work run --act` works it.

An issue GitHub says is blocked by another open issue is not eligible for a
recipe, an ad-hoc ask, or a workflow hand-off. Non-work actions remain
available. Closing the final prerequisite is item movement even when the
dependent issue's timestamp does not change: the next refresh makes it
eligible, and `dispatch` or `sync` can continue it.

### 8.2 What a ticket carries

The **dossier**: the state, the branch and the checkout, the gate's counts per
repository with the forge's own blocker text verbatim, and the conversation
quoted as messages with authors and dates. All of it was fetched during a
refresh already, so the work starts where you would have started rather than
spending its first move re-fetching what ephor had.

The dossier is bounded — messages per thread, messages in total, characters per
message — and every thread keeps a share before any thread takes a second, so a
bot posting the review policy twice cannot crowd out the human question under
it. Where anything was dropped, the ticket says so and links to the whole. An
item whose conversation was never recorded says *that*, rather than showing an
empty section that reads as silence.

A file on a quoted message is **named, and its contents are not**: under the
message, outside its fence, one line in ephor's words says
`Attached, contents not included: IMG_2041.jpg (image/jpeg, 1.8 MB)`, so a run
asked to answer "is this the one?" knows that "this" is a photo. The line names
at most five files and ends `and N more files` past them, cuts a name at 120
characters, and holds every name to one line, so no name can close a fence or
stand as a heading. The source's id for a file is never written, and the line
that counts the messages not quoted counts their files too — `30 earlier
messages not quoted, with 4 files on them`
([§FS-005-dispatch.2](functional-spec/FS-005-dispatch.md#2-the-ticket-carries-what-ephor-knows-not-a-link-to-it)).

```markdown
# Rhei: #17 Humanize durations in the log reader

<!-- ephor:dossier -->
## The item

- **project**       demo
- **kind**          pr (author)
- **state**         open
- **url**           https://forge.example/demo/pull/17
- **branch**        main
- **checkout**      /home/you/c/demo
- **waiting on**    an answer from me

## The gate

✓1 ✗2 ⊘ blocked

The forge gives these reasons:

- Requires approvals — you still need one approval.

## The conversation

**Ada** · 2026-08-11
…
<!-- /ephor:dossier -->

## Tasks

### Task fix-gate-1: fix the red gate — #17 Humanize durations in the log reader
**State:** fix

The gate on #17 … is red. Find out what actually failed …
```

The dossier lives between markers and is **rewritten** on every later dispatch,
so the top of the plan is always current. Tickets are only ever appended: their
`**State:**` lines belong to the runtime, which may be advancing one right now.

### 8.3 Recipes

Five ship and apply with no configuration at all:

| Recipe | Applies to | Needs the branch on disk |
|---|---|---|
| `fix-gate` 🛠 | a pull request of yours whose **jobs failed** | yes |
| `answer` 💬 | anything owing a reply — pr, issue, message; not an issue that waits only because nobody holds it | no |
| `review` 👓 | a pull request you are reviewing | no |
| `implement` 🧩 | an issue you opened | yes |
| `rebase` ⤴ | anything whose branch is here and **trails main** | yes |

Recipes are also entries of the action menu (§7.6): `x` on a row offers the
work that can be handed over about it beside the commands that can be run on
it, each saying who would get it. `w` is the same recipes with the plan and
the tickets around them.

The shipped `implement` recipe carries `"branch": "fix/issue-{number}"`. For
an issue with no branch, dispatch mints that branch and places the plan inside
its workspace when the project defines `branch_root_template`; a project
without branch workspaces is refused by name with the configuration needed to
proceed. An existing forge or registry branch still wins. A project that
intentionally wants branch-less issue work replaces `implement` with a
configured recipe of its own.

Add your own, or replace a shipped one by reusing its id:

```jsonc
{
  "work": {
    "root": "{workspace}/panta",       // where plans go; a template (§8.4)
    "states": "~/my/states.yaml",      // a machine of your own, instead of the shipped one
    "ranking": "~/my/ranking.txt",     // item ids, one per line, most important first (§8.9)
    "max_concurrent": 4,                // aggregate ceiling on roots in flight; omitted is unlimited
    "max_active": 2,                    // aggregate ceiling on the ones an agent is working
    "headroom": {                      // what reports each pool's window (§8.19)
      "north": "~/.config/ephor/headroom-north.sh"
    },
    "headroom_floor": 0,               // spent at or below this fraction; 0 unless you say
    "recipes": [
      {
        "id": "fix-gate",
        "icon": "🛠",
        "description": "fix the red gate",
        "state": "fix",                 // the state a fresh ticket starts in
        "needs_checkout": true,
        // For an item with no branch of its own; ephor makes the workspace (§8.18)
        "branch": "fix/issue-{number}",
        // This recipe's plan follows that resolved or minted workspace.
        "root": "{workspace}/panta",
        "autorun": true,                // and do not wait for me to start it
        "when": { "kinds": ["pr"], "roles": ["author"], "gate": "failing" },
        "brief": "The gate on {title} is red. Run `just check` in {workspace} …",
        // The runtime's own words, unchecked — or "model": "…". Mutually
        // exclusive with "hand" (§8.4): a recipe carrying both is refused.
        "target": "claude-code[yolo]:anthropic:claude-sonnet-4-6"
      }
    ]
  }
}
```

Per project, `projects.<id>.work` takes the same `root`, `states`, `recipes`,
`max_concurrent` and `max_active` keys. A project's `states` wins over the
site's for that project's new work roots; `ephor work states --project <id>`
prints the one it gets, and a bare `ephor work states` names every project that
overrides the site's machine (§8.9). Recipes accumulate outward in —
shipped, then the site's, then the organization's (below), then the project's —
and one reusing an earlier id replaces that recipe *where it already stands*
rather than moving to the end. The later writer decides what the recipe says;
the first writer decided where it sits in the menu, and position is the order
dispatch offers in, so a project recipe displacing a site one keeps the site
one's priority (§8.15.1). A project's `root` displaces its organization's, and an
organization's displaces the site's (§8.4). A project ceiling is additional to the site's aggregate ceiling of
the same name, not a replacement for it. The two ceilings count different
things: `max_concurrent` counts every live root, and `max_active` counts only
the live roots something runs in, or is about to — an agent, a program, or a
poll's attempt. A root is free, and outside `max_active`, when nothing in it is
running, none of its open tickets sits in a poll of a minute or less, and one
of them waits: at a gate, or in a poll that waits more than a minute between
attempts. A free root is *parked* when a person is what it waits on, either
gating or a poll declaring `waiting_on`, and *polling* when only a machine is
(§8.9). Omitting `max_active` is unlimited, so a configuration that never
names it is bounded exactly as before.
`ranking` is read only from the site's own `work` block — the sweep it orders
already spans every configured project.

A recipe may select its own whole `root` template. A workflow entry may do the
same with `root` flat beside `workflow` and `branch`, in any of its three homes.
The narrowest answer wins: entry, recipe, project, organization, then site.
Ephor resolves or mints the branch first and then renders the selected template
with the same values as project placement, so `{workspace}` is that checkout
and `{root}` is the registry project root. This lets issue work use
`{workspace}/panta` while a maintenance sweep in the same project uses
`{root}/panta`. A command entry cannot carry `root`, because it hands no work
over. Omitting the field keeps the earlier placement behavior.

Between those two there is a third, over the projects that actually share a
machine:

```jsonc
{
  "organizations": {
    "acme": {
      "work": {
        "max_concurrent": 3,             // the budget acme's projects share
        "root": "{org_root}/panta",      // where their work goes (§8.4)
        "recipes": [                     // and how they are worked, written once
          {
            "id": "fix-gate",
            "description": "fix the red gate",
            "brief": "A gate is red on a branch you authored. Make it green.",
            "when": { "kinds": ["ci"] }
          }
        ]
      }
    }
  }
}
```

`organizations.<org-id>.work.max_concurrent` bounds the live autorun roots of
every project whose registry row carries that `organization` id (§3), inside
the site's aggregate ceiling and outside each project's own. Membership is the
registry's and is written nowhere else; a project whose row names no
organization is under no organization ceiling, and a configuration with no
`organizations` block behaves exactly as it did before the key existed.

`organizations.<org-id>.work.recipes` is read by that same membership: the
recipes written there are offered on every project the registry places in the
organization, between the site's and each project's own. It is how the way a
person works the repositories they have said are one organization is written
once instead of once per repository, and a project that genuinely differs still
displaces a recipe by reusing its id. A project whose registry row names no
organization is offered the site's recipes and its own, and is told nothing
about it — an absent membership is an omitted tier, exactly as it is for the
root and for the ceilings. A recipe written here may not squat ephor's own
namespace, and is refused by name (`organizations.<org-id>.work.recipes has a
recipe that is refused: …`) the way the other two scopes are.

An id no registry row places a project in — one the registry never declared, or
one it declares that no project has joined — is a block over nobody, so it is
named rather than ignored: `ephor doctor` says `Feed config references
organization '<id>' (no registry row places a project in it).`, in the words
an unknown project id gets, and the sweep carries a `note:` of its own. It is
named for *reaching* nobody rather than for bounding nobody, because what is
written there may be a ceiling, a root, a list of recipes, or any two of the
three, and a block carrying only recipes must not be announced as a ceiling its
author never wrote. Nothing is refused for it — the key simply is not the one
biting.

`states`, `hands`, `max_active` and `runner` are deliberately not read at this
scope. Each work key's tiers were chosen for that key rather than for symmetry,
and only the three above are things an organization's projects were already
established to share.

**And none of those is money.** Beside them, `max_spend` and `max_tokens` bound
what unattended work may *spend* in a trailing window, at the same three scopes
and in site configuration only — the amount you will spend is not a fact about
a repository
([§FS-015-spend-ceiling](functional-spec/FS-015-spend-ceiling.md#fs-015-spend-ceiling-what-unattended-work-may-spend-is-the-persons-number-and-the-sweep-stops-at-it)).

```jsonc
{
  "work": {
    "max_spend":  { "amount": 50, "currency": "USD", "per": "24h" },
    "max_tokens": { "amount": 200000000, "per": "24h" }
  }
}
```

`currency` accepts `USD`, and `per` accepts `1h`, `6h`, `24h` and `7d` with
`day` and `week` as spellings of the last two; anything else is refused when
the configuration loads, naming what is accepted. Omitting a budget is
unlimited and `0` admits no new autorun starts, exactly as the ceilings above
read. What a ceiling is compared against is the reading `ephor burn` publishes
for the same window and project (§9): ephor prices nothing and keeps no
accounting of its own, and the sweep refreshes that store itself rather than
waiting for somebody to open a reading. The site ceiling is compared against
everything that reading covers, including the spend it could attribute to no
watched project — an agent you ran by hand somewhere else counts against it,
because it is a ceiling on what this machine spends and a day spent by hand is
spent. An organization's and a project's count only their own.

Two denominations, because they fail differently. A dollar figure is only ever
the one a log carried already, so a price book with no entry for a model
reports real spend as nothing and a dollar ceiling under-counts; tokens are
always measured, which is what `max_tokens` is for. A window in which *nothing*
was priced binds nothing under `max_spend` — a cap that stopped over an
accounting hole would fail over an extractor outage rather than over money —
and the tokens no price covered are shown beside the dollar total rather than
summed into it. Write both if you want both guarantees; the first to be full is
what refuses. A project budget above its organization's is not noted the way an
inverted `max_concurrent` pair is: an organization's total already contains its
projects', so the outer number simply stops the project first.

Only a sweep nobody asked for is bound — `ephor work run --due`, and the sweep
at the end of `ephor work sync`, which are the two the work-sync timer runs.
`ephor work dispatch`, `ephor work lay`, a `work run` on a named plan or item,
and the key in the interface warn on the error stream and start the run anyway:
the cap is your leash on the machine, not on you. A root the sweep passed over
for budget names the key, the ceiling, what was measured, the tokens nothing
priced, and the instant the trailing window lets work start again. And while a
ceiling is binding, `ephor status` carries one line of its own —
`Autorun paused: global work.max_spend, resumes 2026-09-06T10:05:00Z` — with
every project that scope holds carrying an `autorun_paused` object under
`--json`, so a paused loop and an idle loop do not look identical. The totals
and the coverage stay in `ephor burn`, which is the spend reading.

**`autorun`** is the one field that changes *when* work happens rather than
what it says. With it, a ticket written from this recipe gets its run without
anyone pressing anything: dispatch starts it in the same breath, and
`ephor work run --due` — which the work-sync timer runs — starts anything born
elsewhere
([§FS-005-dispatch.24](functional-spec/FS-005-dispatch.md#24-work-nobody-has-to-start-starts-itself)).
The deliberate act moves one step earlier and is made once, when you adopt the
recipe. Leaving it out is the default and means what it always did: the run is
yours to start. It is said on the thing that hands work over and nowhere else
— a recipe, or an entry that lays a workflow down (§8.15.1) — because trusting
the gate-fixer to start itself says nothing about the rest of the menu, and
every refusal dispatch makes still applies, including refusing to run in a
working tree standing on another branch. Arguments after `--` on `ephor work dispatch` or `ephor work sync` are passed unchanged and in order to every autorun that invocation starts; ephor neither interprets nor remembers them, later due sweeps, syncs, and interface runs receive none, and dry runs still start no runtime.

**`dispatch`** is the same shape one step earlier: it says that the sweep which
*finds* the matters needs nobody either, and how often that sweep should happen
([§FS-005-dispatch.32](functional-spec/FS-005-dispatch.md#32-a-recipe-can-ask-for-its-own-sweep-and-say-how-often)).
Without it, `ephor work dispatch` stays yours to type — which is what a stock
install does, since no shipped unit runs that verb.

| `dispatch` | Means |
|---|---|
| omitted | the key stays yours, exactly as before |
| `"0h"` | swept every time ephor is asked |
| `"30m"`, `"6h"`, `"7d"` | swept at most that often |

The sweep is `ephor work sync`, which the work-sync timer already runs, so a
recipe that adopts this field is swept by the timer you already have — there is
no unit file to edit. What changes there is one question and not one job: sync
already walks every matter in the feed and asks whether ephor has work about it,
reopening the ones that moved (§8.4); a matter it has *no* work about is now
opened where a self-sweeping recipe covers it and that recipe's interval has
elapsed, and passed over otherwise, as before.

The interval paces the looking rather than triggering it. Ephor has no daemon
and only ever acts while a command is running, so whatever rate your unit fires
at is the ceiling on every value here: `"0h"` means *whenever you ask me*, never
*continuously*, and on a stock half-hourly timer it means every half hour. A
recipe that wants a floor of its own writes the floor. The unit sets the
resolution and the recipe sets the rhythm — which is how `ephor work run --due`
already works, and it is why a per-recipe interval does not need a timer unit
per recipe.

The recipe that sweeps is the one your own `ephor work dispatch` would have
chosen — the first that applies, since recipes are offered in priority order.
A matter whose best recipe said nothing about sweeping is left alone rather
than handed down the list to a lesser recipe that happened to say `dispatch`.
Everything dispatch refuses, this refuses, and a dry run still writes nothing —
including the record of having swept.

Because an unattended sweep makes the selector load-bearing in a way it is not
otherwise, a recipe may bound one sweep of its own. `"6h"` is sugar for
`{ "every": "6h" }`; the map form takes a bound beside it:

```json
{ "id": "implement",
  "when": { "kinds": ["issue"], "roles": ["author"] },
  "autorun": true,
  "dispatch": { "every": "6h", "limit": 3 },
  "brief": "Do {title} on {branch}, in {workspace}." }
```

The limit counts what *this* recipe opened in *this* sweep, so two self-sweeping
recipes do not spend each other's allowance, and it bounds what is opened rather
than what is stepped over. The interval is a safety control as much as a cost
one: a recipe that sweeps daily gives you a day to notice a selector that has
started matching the wrong thing.

`dispatch` and `autorun` answer two different questions — *find them yourself*
and *do not wait for me to start it* — and neither implies the other. A recipe
may sweep itself and still wait for your key to run, or `autorun` without ever
sweeping.

When each recipe last swept is ephor's record of its own activity, kept in
`$XDG_STATE_HOME/ephor/sweeps.json` beside the feed cache and the burn store
rather than in the work ledger. Deleting it costs a sweep's worth of waiting
rather than the sweep itself: a record that is missing or unreadable means *due
now*. Your own `ephor work dispatch` marks the same clock, so a queue you just
emptied by hand does not send the timer straight back to look at it.

**The selector.** Every field that is set must hold; an empty one asks nothing.
Finished work never matches.

| Field | Values |
|---|---|
| `kinds` | `pr`, `ci`, `issue`, `task`, `message`, `status` |
| `roles` | `author`, `reviewer` — an item whose source reported no role matches only when this is empty |
| `gate` | `failing` (jobs failed) · `blocked` (the forge refuses) · `red` (either) · `green` · `any` |
| `needs_response` | `true` / `false` |
| `awaits` | why it waits: `conversation` (an answer is owed) · `unclaimed` (an issue nobody holds) — any of them ([§FS-005-dispatch.31.2](functional-spec/FS-005-dispatch.md#312-and-it-can-ask-why-the-matter-waits)) |
| `sources` | provider names |
| `assignees` | logins the matter must be held by; `!login` one it must not |
| `labels` | labels the matter must carry; `!label` one it must not |
| `meta` | a map: what the matter's own source said about **this matter**, every key of which must hold |
| `deadline` | a map naming `soft`, `hard` or both, each a length (`3d`, `12h`, `0h`): the deadline in force is at most that far ahead, passed included |
| `behind` | `true` — the branch trails the project's `main_branch` · `false` — level with it |
| `behind_upstream` | `true` — the branch trails its own **published copy** · `false` — level with it |

**`assignees` and `labels` are how a reader's queue is told from a machine's**
([§FS-005-dispatch.31](functional-spec/FS-005-dispatch.md#31-a-selector-can-ask-who-holds-a-matter-and-what-it-is-labelled)).
A repository whose automation files its own issues gives them the same kind,
the same role and the same source as your own, so no other field separates
them. Both are asked the same way: a plain name is one the matter must carry —
any one of them, as `kinds` and `roles` are satisfied by any one — and a name
behind `!` is one it must not carry at all.

```json
{ "when": { "kinds": ["issue"], "labels": ["enhancement", "!GenAI"],
            "assignees": ["kimeta"] } }
```

*labelled `enhancement`, not labelled `GenAI`, and held by `kimeta`.*

**`meta` is how a store's own division of its work is asked about**
([§FS-005-dispatch.31.1](functional-spec/FS-005-dispatch.md#311-and-it-can-ask-what-the-matters-own-source-said-about-it)).
A project whose work divides into slices — customers, environments, subsystems
— may already be saying so in its own files ([§4.2.5](#425-the-projects-own-tasks)),
and this is how a sweep tells one slice from another. It is written as a map
rather than a list, because each key is a different question:

```json
{ "when": { "kinds": ["task"], "meta": { "context": "acme-labs", "tier": "1" } } }
```

*the acme-labs context, at tier 1.* **Every key must hold** — an `and`, where
`assignees` and `labels` are an any-of — and each is compared **as a string**,
so `"tier": "1"` matches a `tier` the store wrote as a bare `1`. A selector
value that is not a string is refused where the recipe is read. **Silence
refuses**, as it does for `assignees` and `labels`: a matter whose source
reported nothing at all, and one reporting a map without the key asked for, are
both passed over — so a `meta` selector never matches a pull request or an
issue, and `ephor work offers --item <id>` says so by name. There is no `!`
form.

**`deadline` is how a recipe asks how close the matter's deadline is**
([§FS-005-dispatch.31.3](functional-spec/FS-005-dispatch.md#313-and-it-can-ask-how-close-the-matters-deadline-is)). A deadline coming starts nothing on its own
(§15.4), so a recipe that should lay work as one approaches says so here, with
a map naming `soft`, `hard` or both, each a length: a whole number and `m`,
`h`, `d` or `w`.

```json
{ "when": { "kinds": ["issue"], "deadline": { "hard": "3d" } } }
```

*a hard deadline three days away or less, or already passed.* Each deadline
written must be at most that far ahead, passed included, and where both are
written both must hold; `"0h"` asks for one that has passed. What is judged is
the deadline in force, whoever said it (§15.2), so one you set is asked about
exactly as a source's is. **Silence refuses** here too: a matter with no such
deadline in force has not been said to be far from one, and a finished matter
has none, so both are passed over. `ephor work offers --item <id>` says which,
in one of three sentences:

```text
the matter has no hard deadline; the selector asks for one within 3d
the hard deadline is 9d ahead; the selector asks for one within 3d
the matter is finished, and a finished matter has no deadline
```

There is no `!` form. `"deadline": {}` asks for nothing and is refused where
the recipe is read, with `a deadline selector names soft, hard or both`, and so
is a length that does not read.

Every entry names something: `!` on its own is no filter at all, so it is
refused rather than quietly matching everything. Write no filter by leaving the
field out.

**A fact nobody reported refuses, and never matches.** A source that says
nothing about labels or assignees has not said the matter is unlabelled or
unheld, so a selector asking either question of it refuses — including the
negative form, since reading silence as "not labelled `GenAI`" would hand the
automation's queue to an unattended sweep on a fact nobody stated. A source
that *did* report, and reported none, is a matter with no labels and answers
both forms as such. `github-prs` and `github-issues` report both; every field
rides the search a refresh already makes, so asking costs no extra call.

A project's own tasks carry no role at all, so a `roles` selector — non-empty
by definition — excludes every one of them; write a task recipe with `kinds:
["task"]` and no `roles`. Where a recipe is refused this way, `ephor work
offers` names it: which field refused, and why, beside the offers it found
([§FS-005-dispatch.27](functional-spec/FS-005-dispatch.md#27-an-offer-that-a-selector-refused-says-why)).

`failing` and `blocked` are separate because they ask for different work: jobs
that failed are something a checkout can fix, while a forge refusing an
otherwise green change is usually waiting on a person.

`behind` is the recipe's own question — *is there anything to replay?* — and so
it is still `false` on a branch measured level, even though the menu entry
beside it is offered there (§7.1): handing a level rebase to an agent is a
ticket to do nothing, while pressing the key runs git and finds out. It is
measured in your own checkout, not asked of a forge: each of the
branch workspace's repositories is counted against `<its remote>/<its base>` as
it was last fetched — the remote it fetches from, as read off the repository,
and the base its own
`default_branch` where the row names one that is a branch rather than a
template, the project's `main_branch` otherwise, and what its remote calls its
default where neither says. An item ephor cannot measure — no branch, or nothing on
disk — matches neither `true` nor `false`, so a recipe that asks is never
offered blind.

`behind_upstream` is the same measurement against the other ref: the branch's
own published copy ([§6.2](#62-reading-a-row)), read per repository from its
`HEAD`. A branch published nowhere matches neither value, for the same reason
— and a repository whose copy is simply its base again counts toward `behind`,
not here: one distance answers one question.
The two are different questions — a branch level with main can be well behind
what was pushed of it — and a recipe may ask both.

**The brief** takes `{title}`, `{url}`, `{repo}`, `{number}`, `{branch}`,
`{ticket}`, `{state}`, `{gate}`, `{workspace}`, `{root}`, `{project}`,
`{source}`, `{kind}`, `{id}`, `{id_slug}` — the matter's own id as a name a
branch and a path will take, which every matter answers
([§8.18](#818-a-branch-for-work-about-an-item-that-has-none)) — `{org}` and
`{org_root}` — the organization the registry places the project in and where it
is rooted, each empty where there is none — and `{reply}`, the file a drafted
answer belongs in, named absolutely
([§8.12](#812-an-answer-comes-back-as-a-proposal)). An unknown name is left as
written, so a typo is visible in the ticket instead of becoming a blank.

`{soft_deadline}` and `{hard_deadline}` are the matter's deadlines in force,
whoever set them, each an RFC 3339 instant in UTC and empty where there is none
([§FS-005-dispatch.8.2](functional-spec/FS-005-dispatch.md#82-the-deadline-in-force-is-carried-too), §15.8). They are prose only: you may move a
deadline while its work is open, so a `root`, a `branch` or a `brief_file`
template naming either is refused where the recipe is read, as a path is held
to fields that hold still.

One name is **open** rather than fixed: **`{meta.<key>}`**, whatever this
matter's source said about this matter ([§4.2.5](#425-the-projects-own-tasks)),
with `{meta}` carrying the keys it has, one per line. The same vocabulary
renders a `root` and an entry's `branch`, and there the rule is the one those
already follow for a field a matter has not got: in prose a `{meta.<key>}` this
matter has not got is **empty**, and in a `root` or a `branch` the entry is
**withheld** — another matter can carry the key and render the same template,
so it does not serve this one rather than being an error
([§FS-005-dispatch.25](functional-spec/FS-005-dispatch.md#25-work-about-a-matter-with-no-branch-can-mint-the-branch-it-needs)).
That is different from a name that is no field of a matter at all, which is
still left standing in prose and refused by name in a path.

**`brief_file`** is the other door the words may come through: the file they
are kept in, so a standing instruction — how work is done under this
organization, a house review checklist — stays in the document that owns it
instead of being pasted here and re-pasted whenever it changes
([§FS-005-dispatch.34](functional-spec/FS-005-dispatch.md#34-a-brief-may-be-kept-in-the-file-that-owns-it)).

```json
{ "id": "desires",
  "description": "work an issue under the organization's standing instruction",
  "when": { "kinds": ["issue"] },
  "brief_file": "{org_root}/DESIRES.md",
  "brief": "Work {title} — {url}." }
```

It is a path template over the same names a work root takes (§8.4) — every
name above except `{reply}`, which is a place ephor writes to rather than a
fact about the matter, and the two deadlines, which may move while the work is
open. A name the path cannot answer is refused by name, as it
is for a work root. A relative path is relative to the directory holding the
configuration file that wrote it, with `~` and `$VAR` expanded first, and never
to the working directory: a recipe with a `dispatch` sweep of its own (above)
runs from wherever the thing that called ephor happened to stand.

The file is read when the ticket is written and its text is the brief, so the
plan carries the instruction rather than a path to it. Write both keys and they
compose, in that order: the file's words first, the rendered `brief` after
them. **Nothing inside the file is substituted** — a version-controlled
document is not a template, so an instruction whose own example names `{title}`
reaches the ticket as those seven characters — and its headings arrive as
emphasis, because a heading inside a plan is a node the runtime would read as a
task (§8.2). A recipe that writes neither key is refused when the configuration
loads, naming it. A rendered path with no readable file behind it refuses at
dispatch, naming the path, before a workspace, a work root or a plan is made.

Where the path may point is yours to say: it may resolve inside a watched
checkout, because the person who wrote the template is the person who pays. No
recipe ephor ships names a file of its own.

**`branch`** is the other template a recipe may carry: which branch its work
belongs on, for an item that has none of its own — an issue. ephor makes that
workspace before writing the ticket, and `{branch}` and `{workspace}` render
with it (§8.18).

### 8.4 Where work goes, and what runs it

`work.root` — default `{workspace}/panta` — is a rhei project directory in the
item's checkout, one plan per item, named for the item.

It is a template over the same vocabulary a brief is rendered from (§8.2), and
it is read at three scopes: `projects.<id>.work.root` first, then
`organizations.<org-id>.work.root`, then the site's `work.root`. The innermost
one written is the whole answer — a root is one path, so nothing above it is
consulted and nothing merges.

That direction is the root's own and does not carry across the block it sits in.
`organizations.<org-id>.work.recipes` is beside `organizations.<org-id>.work.root`
and is read the opposite way: a root is one answer, so the innermost scope ends
the question, while a menu is a list, so every scope is read outward in and
accumulates (§8.3). Two opposite senses of "narrower" in one block is not an
untidiness — a bound, a place and a list are each read the way their own kind of
answer is read.

A *recipe's* own `root` is the other thing that looks inverted and is not. It is
read at the **recipe** rung of entry → recipe → project → organization → site
wherever the recipe was written, so an organization recipe carrying `root` beats
`projects.<id>.work.root` — exactly what a site recipe carrying one does today.
The rungs of that ladder were never the configuration scopes.

Two of the names reach above the project. `{org}` is the organization the
project's registry row places it in and `{org_root}` is where that organization
is rooted (§3), so `"root": "{org_root}/panta"` on the organization tier gives
a whole organization one work root — for work that belongs to no single
repository, a release moving several projects' gates, a sweep across all of
them. The board finds a plan there like any other (§8.13). An organization that
declares no `root`, or a project whose registry row names no organization, has
nothing to render: the dispatch refuses by name — `demo: the work root names
{org_root}, and organization acme declares no root` — rather than making a
directory called `{org_root}` or a path with the segment missing
([§FS-005-dispatch.6.1](functional-spec/FS-005-dispatch.md#61-the-work-root-is-a-template-and-it-may-reach-above-the-project)).

**A private matter has one rung.** Work about a matter a source you listed in
`work.private` reported (§4.2) goes under `work.private.root`, and nothing
else is asked — not the entry's `root`, not the recipe's, not the project's,
organization's or site's, and not a branch workspace's `{workspace}/panta`.
A recipe's `root` describes the work, not whose matter it is; if it could win,
any recipe naming one would put your conversation back in the project's tree.
The template takes `work.root`'s vocabulary and refusals, and repeating
`{org}/{project}` in it gives you a forest that mirrors the organization's.
The run still starts from the checkout the matter resolves to, so an answer
still reads the change; ephor writes none of the answer's plan, results, logs
or proposal into that checkout, and makes no workspace for the matter. Three
things are refused by name before anything is written, at `dispatch --item`,
`ask`, `lay` and the key alike, and `work offers` shows the same refusal on the
entry, with no workspace and no root
([§FS-018-private-sources.2](functional-spec/FS-018-private-sources.md#2-the-private-root-answers-first-and-alone)):

- a listed source with no `root` declared — the refusal names the source and
  `work.private.root`, and the feed is untouched;
- a `root` that renders inside the project's registry root, which holds its
  checkouts and its `panta` — the refusal names `work.private.root`, the path it
  rendered, and the project root. A `..` in it is taken where it lands, made or
  not, so `~/me/../rhei/private` is inside `~/rhei`;
- a `branch` template on the recipe or entry that would make a workspace for the
  matter (§8.15) — a new checkout among the project's, named from the matter
  (`answer/{title}` is the correspondent's name), and made by the project's own
  checkout command, if it binds one, with the whole message in hand. The refusal
  names the source, the recipe or entry with its template, and the workspace;
  neither git nor the command is run. A workspace already on disk is used as it
  is, and so is a branch the matter has of its own. Answer a private matter
  through an entry with no `branch`.

Neither falls back to the ladder above, because the ladder is the leak. The
board finds your plans there as it finds any other (§8.13), and the record
keeps each plan's root, so `ephor work` and `work run --item` reach them too.

`work.runner` is what runs a plan there. It comes bound: unset, it is the
runtime ephor ships wired and ready, and naming another is how somebody who
works differently points work at theirs
([§4.2.0](#420-pointing-work-at-a-different-runtime),
[§DA-001-runtime-bound-default](decisions/architectural/DA-001-runtime-bound-default.md#da-001-runtime-bound-default-the-runtime-is-a-bound-default-not-a-named-coupling)).
`ephor work run` invokes it as a summons from the checkout the work is about —
`<runner> run <work root> --rhei <plan>… [--agent <agent> [--agent-mode
<effort>]]` — and reads its exit code the one way (`75` is parked, not failed).
The agent flags appear only when a chosen hand could not be written on the
tickets themselves; see the hands paragraphs below. With nothing on `PATH` under that name, every
part of dispatch except the running still holds: tickets are written, read and
reopened, and only running refuses, naming the runner it looked for
([§7.5](#75-why-something-is-not-offered)).

**`.ephor/<plan id>/` is ephor's own hidden corner in a work root** — the
dossier, the item and the values ephor carries for a plan it asked a workflow to
render, written before the plan is (§8.15). A dotted name is not a plan, so
enumerating the root steps over it; and because ephor never writes that plan
itself, the corner is also what names it as one ephor caused to exist, so the
tasks seam does not offer it back as the project's own work
([§4.2.5](#425-the-projects-own-tasks)). Delete it and nothing ephor needs is
lost — the plan is the record — but that plan becomes a task of the project
again.

**The roster's own settings** come from the person's configuration directory
and then this work root's overlay at `.agent-grounds/<runner>/settings.json`,
with `.agents/<runner>/settings.json` the deprecated name it still answers to
([§4.3.3](#433-where-the-toolchain-keeps-its-own-files)). The old name produces the same roster; dispatch says which file
it read in a note beside the work, in prose and in `--json` alike.

**Who does which action** — `work.hands` maps an action's id to the hand that
does it, with `default` answering for every id it does not name
([§FS-006-project-interface.9](functional-spec/FS-006-project-interface.md#9-offers-the-projects-actions)).
A hand id is one of the names the roster prints
([§4.3.2](#432-what-a-project-can-do--capabilities)), optionally at one of the
efforts it declares. Every printed id is unique: where a model profile in the
runtime's settings claims an agent's very name, the profile holds it and the
agent standing alone is listed as `@<agent>`:

```jsonc
{
  "work": {
    "hands": {
      "default": "sonnet",
      "rebase": "luna:high",
      "fix-gate": { "agent": "our-agent", "model": "our-proxy-model" }
    }
  },
  "projects": {
    "widget": {
      "work": {
        "hands": { "default": "review-deep" },
        "permitted_hands": ["review-deep", "sonnet"]
      }
    }
  }
}
```

Seven steps answer *who does this*, each displacing the ones under it: what
you picked for this dispatch alone, the `hand` the action or recipe carries,
this project's entry for the action id, this project's `default`, the site's
entry for the action id, the site's `default`, and — where nobody named
anyone — whatever the runtime picks unasked. That is the runtime's own
resolution order mirrored deliberately, so the two cannot come to disagree
about one configuration.

**Picking for one dispatch.** The first step has two spellings of one
operation: `t` on a menu entry that hands work over (§7.6), and `--hand
<hand>[:<effort>]` on `ephor work dispatch` and on `ephor rebase --dispatch`
(§8.11). Either displaces every table for exactly that dispatch and is
remembered by nothing — the next dispatch of the same action resolves from
the tables again. A pick outside the project's `permitted_hands` is refused
like any other named choice.

**A pin may name alternates.** Every place above that writes one hand takes an
ordered list of them instead, best first — a JSON array in the tables, commas
on `--hand` — and one name *is* that list with a single member, so nothing you
have written already means anything different:

```jsonc
"hands": { "default": ["north-fast", "south-fast"], "rebase": "luna:high" }
```

```console
$ ephor work dispatch --hand north-fast,south-fast
```

An array is a list of hands and never a pair spelled out positionally; the long
form is the object `{ "agent", "model" }` and nothing else. The seven steps are
untouched by this: they still answer exactly once, and what the answering step
hands on is the list it carried rather than a name. The order is yours and it
ranks by *fitness* — the first name is the right hand for this work, and each
name after it is what to do when the one before it cannot be had. Which of them
finally gets the ticket is decided from evidence, in §8.29 below, and that stage
may pass a member over but never reorders the survivors.

`permitted_hands` is checked against **every** member, and one unpermitted name
refuses the whole list with that name in the message — never filtered down to
the members that are permitted. A policy that quietly used your second choice is
indistinguishable from one that was never asked.

The long form `{ "agent", "model", "effort" }` is for a pair the runtime's
registry never listed — a proxy serving a model it does not know about. It is
accepted **with a note** rather than refused, because ephor cannot prove such a
pair invalid. A name the roster does have is checked against it: a typo, or an
effort the hand does not declare, is refused before anything is written. A
missing name is refused with the requested id and current roster still shown,
plus the direct remedy: a model profile bearing that name and an agent carrier
in the Rhei settings `models` registry makes it a nameable model-carrying hand.
It is not accepted as ordinary text, so execution-target validation and
`permitted_hands` keep applying.

**Naming a hand without an effort** is settled by what the hand declares. A
hand declaring no efforts is asked plainly — there is nothing an ask could
drop. One declaring exactly one is asked at it, and dispatch says so in a
note: a single declared effort is a fact about the hand, not a choice left
open. One declaring several is refused with the list — name one, as
`<hand>:<effort>` — because the runtime's two spellings disagree about what
an effort-less ask would mean: a per-ticket selector without a mode runs
without one, silently, while a bare per-run `--agent` flag lets the state
machine's own mode fall in and fails the run outright where the agent does
not declare that mode. Neither is what you chose, so ephor never emits
either.

**A hand that names an agent and no model of its own** — which is every hand
on a machine whose runtime settings declare no model profiles — has no line
in the plan language, and the cheapest fix is not ephor's at all: **declare a
model profile in the runtime's own settings**

```jsonc
// ~/.config/rhei/settings.json
{
  "models": {
    "luna": { "provider": "openai", "model": "gpt-5", "default_agent": "pi" }
  }
}
```

and the agent-only hand becomes a model hand: `"rebase": "luna:high"` now
writes the runtime's own target line onto each ticket it dispatches — per
ticket, with no ephor machinery involved beyond what dispatch already does.
If you stop reading here, that is the whole fix, and the better one.

Without a model profile the hand still binds
([§FS-005-dispatch.14](functional-spec/FS-005-dispatch.md#14-who-does-the-work-is-chosen-and-defaulted-per-project)):
the ticket pins nothing — dispatch says so in a note — and `ephor work run`
carries the choice as the runtime's own `--agent` / `--agent-mode` flags,
resolved when the run is invoked, which is the same moment the runtime reads
its own settings. The two per-ticket lines rank differently against those
flags, and ephor follows the runtime exactly. A ticket carrying a full
`**Target:**` line cannot be re-aimed — the runtime resolves it from the
line alone, and the run's agent flags are invisible to it — so such a ticket
rides beside a flagged run untouched. A ticket carrying `**Model:**` alone
can be: the flags would supply its carrier, and one run advances several
tickets. So the flags ride a run only when every open, unclaimed ticket
without a line of its own resolves to the same hand and none pins a bare
model: a plan whose tickets disagree runs unflagged, and `work run` says the
hand went unbound for that run. The inbox's run key
([§8.7](#87-the-work-screen)) binds the same way: it
resolves the hand exactly as `work run` does, over the one plan it runs.

`permitted_hands` narrows a project to the hands that may work on it at all,
which is what a repository under a policy about which models may see its code
needs. Anything outside the list is refused with that reason wherever it was
named — the tables, the action's pin, your own choice at the moment of asking
— never silently dropped. What a narrowing cannot bind is the runtime's unasked
pick, so a project that narrows and names no `default` is told that much.

With no table anywhere, nobody is named and the runtime picks exactly as it
does today. With nothing on `PATH` under `work.runner` there is no roster to
name a hand from: a configured hand resolves to nothing, says so in the
workable rung's own words, and the ticket is written all the same.

ephor creates it when it is missing: the manifest, a `.gitignore` that ignores
the directory itself so your repository stays clean, and a state machine as
`states.yaml` — the project's `projects.<id>.work.states` where it sets one,
else the site's `work.states`, else the shipped machine. **An existing
`states.yaml` is never replaced** — edit it for a different agent, model or
timeout. A project that already holds plans of its own and declares no machine
is refused rather than filled in, since a state machine governs every plan in a
project; `ephor work states --project <id>` prints the machine that project's
new roots get, for installing deliberately, and the refusal names that command
([§FS-011-command-line.7](functional-spec/FS-011-command-line.md#7---json-is-the-same-answer-not-a-second-one)).

Fresh plans use the machine in the neighboring `states.yaml` and emit no
`**States:**` declaration. Older plans carrying the declaration remain readable
without migration ([§FS-005-dispatch.6](functional-spec/FS-005-dispatch.md#6-dispatch-is-offered-where-it-would-work-and-refuses-where-it-would-not)).

The shipped machine is two agent passes:

```
fix ──► review ──► done
```

- **`fix`** does what the ticket asks, in that checkout, and writes a report:
  what changed and why, what was run and what it said, what could not be done.
  It commits locally and touches nothing outward.
- **`review`** reads that report against the ticket and the actual diff, fixes
  what is small and wrong, and writes a verdict whose first line is
  `VERDICT: done | partial | blocked`.
- ephor reads that line back onto the row.

`review` requires the report `fix` writes, so work that produced nothing stops
at the boundary instead of arriving at `done` with an empty result.

### 8.5 A script in front of the agent

The most useful thing to put in front of an agent working a failing gate is
usually what a *script* can fetch — the log, the failing job, the forge's
analysis. A state machine can run one before the agent: rhei calls it a
**program state**, and it needs no agent at all.

For that, the script has to be told which item it is about, and prose is not an
input. So every ticket also carries the item as structured metadata
([§FS-005-dispatch.8](functional-spec/FS-005-dispatch.md#8-the-ticket-carries-the-item-as-data-not-only-as-prose)),
under the same names a shell action gets in its environment:

```markdown
# Rhei: #24407 Fix condition metadata checks

---
metadata:
  tasks:
    fix-gate-1:
      project: "widget"
      org: "acme"
      org_root: "/home/you/c"
      source: "forge"
      kind: "pr"
      id: "forge:widget/24407"
      url: "https://forge.example/widget/pull/24407"
      state: "open"
      repo: "widget"
      number: "24407"
      branch: "you/ABC-42-retry"
      workspace: "/home/you/c/widget/you/ABC-42-retry"
      root: "/home/you/c/widget"
      title: "…"
---
```

A key whose value is empty is not written at all, so a project the registry
places in no organization carries no `org` and one whose organization declares
no `root` carries no `org_root` — exactly as a matter with no branch carries no
`branch`. That is the opposite of the environment above, and deliberately:
nothing reading a ticket has an environment to inherit a missing name from, so
absence here says what it means
([§FS-005-dispatch.8](functional-spec/FS-005-dispatch.md#8-the-ticket-carries-the-item-as-data-not-only-as-prose)).

Where the recipe kept its brief in a file (§8.3), two more keys join them on
that ticket — `instruction`, the path as it was rendered, and
`instruction_sha256`, a hash of the bytes as read, which `sha256sum` over the
file on disk matches. They are the one thing here that identifies the *ask*
rather than the item, so they are per ticket and never in the dossier: a hash
above tickets that were given older words would name somebody else's text
([§FS-005-dispatch.34.2](functional-spec/FS-005-dispatch.md#342-which-text-a-ticket-was-given-is-recorded-on-the-ticket)).

A state reads those as `{meta.<key>}`, names its output with
`{output.<name>.path}`, and the next state declares the same file as an
`input` — which is how a script hands its answer to an agent:

```yaml
  collect:
    program:
      command: "~/.config/ephor/ci-failures.sh"
      env:
        PROJECT: "{meta.project}"
        SOURCE: "{meta.source}"
        ITEM: "{meta.id}"
        REPO: "{meta.repo}"
        NUMBER: "{meta.number}"
        CHECKOUT: "{meta.workspace}"
        REPORT: "{output.failures.path}"
    poll: { interval: 10m, max_attempts: 36 }
    outputs:
      - name: failures
        path: "runtime/ephor/{task_id}.failures.md"

  fix:
    agent: claude-code
    inputs:
      - name: failures
        path: "runtime/ephor/{task_id}.failures.md"
    instructions: |
      What failed is in {input.failures.path} — read that first.
```

**The exit code picks the next state**, which is what makes a script a decision
and not just a fetch:

| Exit | `config/ci-failures.example.sh` means | Goes to |
|---|---|---|
| `0` | the failures are in the report | `fix` |
| `3` | the gate is green; nothing to fix | `gate-green` (final) |
| `75` | the gate is still running | `collect` again, after `poll.interval` |
| other | the forge could not say; the report says why | `fix` anyway |

Order the transitions so the specific codes lead — the first match wins — and
give the polling state a `poll:` block: `rhei run` then releases its slot
between attempts, so a gate that takes three hours does not hold a worker.

Two things to know about programs, both learned the hard way:

- A program's working directory is the **plan directory**, not the checkout,
  and `RHEI_CHECKOUT_ROOT` is not exported to it. Pass the checkout explicitly
  as `{meta.workspace}` rather than assuming a layout.
- The *agent's* working directory is the checkout, which the runtime finds as
  the git repository enclosing the plan — so for a **multi-repo workspace**,
  whose root holds several repositories and may not be one itself, ephor runs
  the runtime **from the checkout it recorded** rather than leaving it to that
  lookup. The root of a multi-repo project is the directory its repositories
  sit in, and that is where the work runs.
- Artifact paths resolve relative to the plan directory too, so a script that
  writes to `$REPORT` as given lands exactly where the next state's `input`
  expects it.

**Waiting for every subtask, then landing.** A super-task cannot wait for its
subtasks in the runtime's language: `**Prior:**` points from a task to its
prerequisites, so the edge runs the wrong way, and a task in a terminal state
may not hold non-terminal descendants. The join is a **peer** whose
`**Prior:**` names every subtask — it becomes ready exactly when all of them
have finished — and the plan itself is the super-task.

What "finished" means turns on one rule worth knowing: a prerequisite in **any**
final state satisfies its edge *except* one whose state is named `cancelled`.
So a machine that spells its give-up state `gave-up` will let the join fire
over work that was abandoned; spelling it `cancelled` is what makes "wait for
all of them" mean *all of them succeeded*. The runtime then says so plainly —
`Task land-1 waiting on Task cause-2 (cancelled)`.

Write the join with a program rather than an agent: the `**Prior:**` list has
to be complete and spelled right, which is not a thing to improvise.
`config/plan-join.example.py` does it, and copies the item's metadata onto the
ticket it writes, since `{meta.*}` belongs to the ticket ephor dispatched.

**A question only a person can answer.** An agent that meets a product
decision, or a trade-off it cannot weigh, should stop rather than guess. Give
it a state the runtime will not leave on its own —

```yaml
  needs-human:
    description: A question only a person can answer; the ticket waits here.
    gating: true
```

— and let it route itself there: the agent writes `NEEDS-HUMAN: <question>` as
the first line of its artifact, and the program that reads that artifact exits
`2` for it. `rhei run` then finishes everything else in the plan and stops at
this ticket ([§FS-005-dispatch.9](functional-spec/FS-005-dispatch.md#9-work-that-stops-for-a-person-says-so-where-the-person-is-looking)).

ephor reads `gating` out of the machine, so the item's row says
`⚠ fix-gate · waiting on you · cause-2` ahead of anything else, and the work
screen prints the question and the command that resumes it. Press `H` on the
matter or work screen to review its files and choose one of the machine's
declared transitions (§8.7.2). Answer **in the plan** where the workflow asks
for a written artifact — `e` opens it in your editor. The runtime command is
also available:

```bash
rhei transition <ticket> --from needs-human --to propose
```

The question and its answer stay next to each other in the file that is the
record of this item's work, where the next round can read them.

A poll with `waiting_on: owner` reads `⚠ waiting on owner · <step>` on the
matter's row; another declared person appears by that name. The poll resumes
when the answer arrives, so it offers no manual gate transition or advance
command. A real gate alongside it still has its own review and action.
With no person wait, a running or polling step leads an unstarted step that
depends on it; a machine poll has no person warning. The row and the location
naming one current task point at the same step
([§FS-005-dispatch.9](functional-spec/FS-005-dispatch.md#9-work-that-stops-for-a-person-says-so-where-the-person-is-looking)).

**A failure that was never the change's fault.** A runner dies, a mirror is
unreachable, the same flake lands again — and what the item needs is not a fix
but another run
([§FS-005-dispatch.11](functional-spec/FS-005-dispatch.md#11-a-failure-that-is-not-the-changes-fault-is-restarted-not-fixed)).
A loop that cannot make that move pays for it twice: a model diagnoses
something that was never wrong, and a commit gets landed whose only purpose was
to make the gate start again.

So restarting is its own state, its own ticket, and its own marker. Whichever
state notices — triage while classifying, or `analyze` and `critique` through a
`NOT-OURS:` first line that `route.example.sh` exits `3` for — **opens a ticket
in `restart-gate` and leaves the list of what to restart beside it**. The list
is a declared input, so the state is handed what to do rather than working it
out:

```yaml
  restart-gate:
    program:
      command: "~/.config/ephor/restart-gate.sh"
      env:
        JOBS: "{input.jobs.path}"
        GATE_RESTART: 'acme-cli gate review --platform bitbucket
                         --project ACME --repo "$EPHOR_GATE_REPO"
                         --pr "$EPHOR_GATE_NUMBER"'
        MAX_RESTARTS: "2"
    inputs:
      - name: jobs
        optional: true
        path: "runtime/ephor/{task_id_local}.jobs.md"
```

Four things are worth knowing about that shape:

- **The path is `{task_id_local}`, not `{task_id}`.** Whoever decided the
  failure was not the change's fault also authored the ticket, so it knows the
  local id — the qualification prefix is applied at load time and may not be
  authored.
- **The format is exact**, because a program that guesses at a job name
  restarts the wrong thing. One job per line, two fields: `<repo> <job-key>`,
  or `<repo> -` for that repository's whole gate. Anything else stops the
  restart and names the line.
- **The list is `optional`** so that a ticket arriving without one is refused
  by the program, which can say what is missing, rather than by an input check
  that can only decline to move.
- **It restarts downstream too.** A gate spanning several repositories fails
  downward, so after the named jobs every repository the forge reports as not
  green gets its whole gate restarted. One that is green again by the time the
  state runs is left alone — somebody already re-ran it, and restarting it
  would re-red a passing gate.

`restarted` is a *successful* final state, so it satisfies the join and `land`
runs, finds nothing to push, and re-enters `collect` to wait out the run the
restart started. The budget is counted **out of the plan** rather than with
`visits` — every round opens a new ticket and a per-state counter resets with
it — and past `MAX_RESTARTS` the ticket parks for a person, because at that
point the infrastructure is the thing that is wrong.

`config/ci-failures.example.sh` and
`config/ephor-work-ci.example.states.yaml` are a working pair: the script
refreshes the project, reads the gate out of `ephor feed --json`, asks
`ephor failures` when something failed, and exits with one of the codes above.
Copy both, point `work.states` at the machine and `program.command` at the
script, and give the recipe `"state": "collect"` so tickets start there.
`config/ci-green.example.states.yaml` is the fuller machine, with triage,
review and restart wired together.

### 8.6 A moved item reopens its own work

ephor fingerprints an item when it dispatches — last activity, state, gate, how
much conversation. When any of that changes, the work is **stale**, and
`ephor work sync` appends a ticket to the *same* plan saying what changed,
ordered after the last one:

```markdown
### Task answer-1: answer the conversation — #17 …
**State:** fix
**Prior:** Task fix-gate-1

Since the previous ticket: 1 new message; the jobs pass now, but the forge
still refuses the merge. The item above has been rewritten to what it is now.
```

What is asked for is chosen against the item **as it is now**, preferring what
was asked last while that still applies: a pull request whose gate went green
and whose reviewer asked a question is no longer a red gate. Where nothing
applies any more — it merged, it closed — the work is not reopened, and the
ledger goes on saying the item moved past it. What the report then says is
read from the plans, so it is one of three things and each names the verb
that fits it: the work is still going in a named plan at a named task and
nothing is offered; a plan the record names cannot be read, so what the work
came to is unknown and `ephor work forget --missing` is the verb; or nothing
is open at all and `ephor work forget --done` clears it
([§FS-005-dispatch.35](functional-spec/FS-005-dispatch.md#35-what-a-ledger-entry-may-be-forgotten-for-is-read-from-the-plans)).

### 8.7 The work screen

`w` on any item:

```
 ephor — work — #17 Humanize durations in the log reader
  the plan
    /home/you/c/demo/panta/forge-demo-17-4c68d162.rhei.md

  what has been asked for
    ✓ fix-gate-1    fix the red gate  [done]
        done — the ticket is answered and the change is right
    ⚙ answer-1      answer the conversation  [fix]

  ⟳ since that was asked: 1 new message
    s reopens it with what changed

  what can be asked for
  ▸ 1 💬 answer the conversation

      #17 … is waiting on an answer from me.
      The conversation is above, last message last. …
```

| Key | Does |
|---|---|
| `1`-`9`, `Enter` | open work under that recipe |
| `a` | ask for something no recipe covers |
| `s` | reopen work whose item has moved |
| `c` | take a ticket back (§8.7.1) |
| `R` | hand **this item's plan** to the runtime |
| `e` | read the plan in `$EDITOR` |
| `H` | review human gates, their local files and declared transitions (§8.7.2) |
| `L` | read the newest job ephor ran here (§8.14), where it ran one |
| `o` | open the item in the browser |
| `j` `k` | move between recipes · `f`/`b` page · `;` ops · `Esc` back |

Under each finished ticket is the first line of its verdict. A ticket whose
verdict is `blocked` says `finished blocked · <path to its verdict>` there
instead: it is over, and the path is where its reason is; `H` opens it
([§8.7.2](#872-reviewing-a-human-gate)).

The recipe rows show the words each would actually send, rendered against this
item — dispatching is cheap to press and expensive to run — and the hand each
would go to, resolved the way dispatch will resolve it (§8.4), in the same
sentence the action menu's entries carry. To pick a different hand for one
dispatch, use the menu's picker (`x`, then `t` — §7.6) or `--hand` on the
command line.

`R` leaves the interface entirely: the runtime's own dashboard takes the
terminal while it works, and coming back re-reads the plans. With no runtime
bound it is not offered at all — the footer drops it, and pressing it says why
rather than handing the terminal to a command that cannot start. Everything
else on the screen is unchanged: the ticket is written, read, reopened and
edited whether or not anything can run it.

The key is a place a run starts, so it makes the same ordered decision as the
command line: a work root whose state machine will not read, or whose checkout
stands on the wrong branch, is refused before a live run in its working tree is
considered. Only a root that passes those checks can answer `a run is live in
this checkout: <id>`. The key is still taught, and the way past a busy tree is
`ephor work run --item <id> --force` from a shell; that flag never lifts a root
refusal.

It is the same run `ephor work run` starts, over this one plan: the hand is
resolved before the terminal is ceded and rides the run as the runtime's own
agent flags where it names an agent and no model ([§8.4](#84-where-work-goes-and-what-runs-it)).
The header line above the run names who is getting it — `rhei run — <item> ·
agent pi at high` — and anything the resolution had to say, such as a hand
that went unbound, waits for you on the message line when the run returns
rather than scrolling away with it.

#### 8.7.1 Taking a ticket back

The same recipe pressed twice, an ask on the wrong item, a question the item
moved past — not every ticket should run to its end. `c` on the work screen
takes one back
([§FS-005-dispatch.16](functional-spec/FS-005-dispatch.md#16-work-that-should-not-go-on-is-cancelled-and-the-plan-says-so)):
the open tickets are numbered, `j`/`k` or a digit picks one, and a one-line
prompt asks why — the reason becomes the ticket's result, `Enter` on an empty
line records that no reason was given, `Esc` keeps the ticket.

`c` on a ticket's own row in the inbox does the same thing with no picking at
all: the row *is* the ticket, so the prompt asks straight away
([§6.2](#62-reading-a-row),
[§FS-005-dispatch.23](functional-spec/FS-005-dispatch.md#23-work-stands-on-rows-of-its-own-beneath-the-row-it-is-about)).

```
  what has been asked for   — which one to take back?
  ▸ 1 ⚙ fix-gate-1    fix the red gate  [collect]
    2 ⚙ fix-gate-2    fix the red gate  [collect]

┌ cancel fix-gate-2 — why? ────────────────────────────────────────┐
│ asked twice by mistake▌                                           │
│ the reason becomes the ticket's result · enter cancels it · esc keeps it │
└──────────────────────────────────────────────────────────────────┘
```

Afterwards the ticket reads `⊘ fix-gate-2 … [cancelled]` with the reason
beneath it, and the matter's work row says `⊘ fix-gate · cancelled` where that
is the last word on the item. **Nothing is deleted** — the plan is the record,
and taking an ask back is a decision it keeps.

Cancelling is **the runtime's move, in its own words**: ephor asks the bound
runner for the transition into `cancelled` — `rhei transition <plan> --task
<ticket> --from <state> --to cancelled --result "<why>"` — captured, and
tells you what it answered. It never rewrites a `**State:**` line by hand,
because the plan language reserves a ticket's state to the runtime's verbs
once the ticket is written (the compare-and-swap, the artifact checks, the
callbacks, the audit trail;
[§DA-005-cancel-is-the-runtimes-move](decisions/architectural/DA-005-cancel-is-the-runtimes-move.md#da-005-cancel-is-the-runtimes-move-cancelling-a-ticket-asks-the-runtime-and-never-rewrites-the-state-line)).
So with no runtime bound `c` is not offered and says why, exactly as `R` does;
the plan stays hand-editable for anyone who wants to make the move themselves.

Three things are refused before the runtime is asked, in one sentence each:
a ticket **a live run holds** — the run's to finish; wait for it or stop it
where it is running — a ticket that is **already over**, and a machine that
**declares no final `cancelled` state** (ephor's shipped machine and the
examples beside it declare one and a `from: "*"` transition into it; a
machine of your own must too — `ephor work states` prints ephor's to copy
from). What the runner itself refuses comes back in its own sentence.

Order follows from the state's name. `cancelled` is the one final state that
satisfies no `**Prior:**` — which is why the join in
[§8.5](#85-a-script-in-front-of-the-agent) relies on it — so a ticket
ordered after one you cancel will not start, and the message names it:
`⊘ fix-gate-1 cancelled — fix-gate-2 is ordered after it and will not start
while it stands cancelled`. Cancel that one too if you mean to; ephor does
not decide for it. The next ticket ephor writes — a reopen, an ask — is
ordered after the last one *not* cancelled, so ephor's own chain never hangs
off abandoned work.

From the shell:

```bash
ephor work cancel --item github-prs:acme/widget#42 fix-gate-2 --why "asked twice"
ephor work cancel --item ID fix-gate-1 fix-gate-2          # several at once, each reported
ephor work cancel --item ID fix-gate-2 --dry-run           # what would be cancelled, nothing moved
```

#### 8.7.2 Reviewing a human gate

`H` on a matter in the navigator or on its work screen opens the same local
review. This includes tasks from a project's own task store, as well as work
ephor laid about another matter. Source tasks at a gate are marked as needing
your response
([§FS-005-dispatch.9.1](functional-spec/FS-005-dispatch.md#91-a-human-gate-is-reviewed-and-moved-where-its-matter-is-read)).

`j`/`k` selects a declared transition or file. Each transition names the task,
current state, destination and any condition. Destination names come from the
workflow: it may offer approval, revision or dismissal under whatever names it
declared. `Enter` asks for your decision reason; typing it and pressing `Enter`
confirms that transition. `Esc` cancels the prompt without moving the task.
The bound runtime checks the expected state and runs its guards and callbacks.
A refusal stays visible; a successful move rereads the gate. No run starts and
no message is posted by this screen itself.

`f` jumps to the files. `Enter` opens a selected file in a read-only text view;
`j`/`k` and Page Up/Down scroll, and `Esc` returns to the file list. The list
includes plan/task files, declared inputs and outputs, local Markdown links
from task/result files, and runtime results that exist. Declared artifact paths
resolve from the owning execution root; Markdown links resolve from their
containing file. Missing files, unresolved templates and non-text files
say why they cannot be read. Text previews stop at 256 KiB. Viewing local
materials never inserts them into a reply or sends them to a provider.

`H` reloads the review; `Esc` returns to work. The same operations are commands:

```bash
ephor work review --item <matter-id> --json
ephor work review --item <matter-id> --file 1
ephor work transition --item <matter-id> --ticket <qualified-ticket> \
  --from <current-state> --to <declared-destination> --result 'Reviewed locally'
```

The review numbers its files from one and lists the qualified ticket ids the
transition command takes. `--json` is also supported for a file reading and a
transition outcome.

**A prepared gate is answered in its own form.** Where the bound runtime
prepares gate briefs, each gate in the review carries one: its title, a
summary, the file to read first, the questions the workflow asks, and the
routes the runtime will take on the answers
([§FS-005-dispatch.9.3](functional-spec/FS-005-dispatch.md#93-a-prepared-gate-is-answered-in-its-own-form)). `Enter` on a gate row of the
Waiting screen opens that form directly; the review marks such a gate
*answered in its form*, and where the workflow asks required questions of its
own, choosing a transition there opens the form rather than asking for a reason.

The form shows the gate's title, its state and how long it has waited, the
matter, the ticket and its visit, how many tasks the gate holds where the
runtime lists its gates, the summary, and the file to read first with its line
position; `f` lists the brief's attachments and then the other files ephor
finds for that ticket, the plan and machine it shares with another gate
included. Under **Your answer** each
question is marked `✓` answered, `?` required and unanswered, or `·` optional,
with a count of how many are answered. `tab` moves the keys between the file
and the form, `j`/`k` move, `space` (or `Enter`) chooses: one option of a
choice, any of several, yes or no, or a line to type for a text answer, which
`Enter` keeps and `Esc` drops. `e` writes a text answer in your editor, on a
private temporary file removed once it is read back. `Backspace` takes an
answer back.

`s` submits, and asks the runtime first: its dry run says where the ticket
will move, by which route, and where the answer will be recorded, and that is
the confirmation, with how many held tasks the move releases where the count
is known. `Enter` there sends the same answer for real; `Esc` goes back
to the form. Ephor never decides where an answer leads and never decides
whether the form is complete — what the runtime refuses stays on the form,
beside the question it names. A field the runtime does not report is shown as
*unknown*. `Esc` on the form returns to wherever it was opened from.

The same answer goes through the command line, from a file or from standard
input; the dry run is the same call with one flag more:

```bash
ephor work gate answer --item <matter-id> --ticket <qualified-ticket> \
  --from <current-state> --answers answers.json --dry-run --json
ephor work gate answer --item <matter-id> --ticket <qualified-ticket> \
  --from <current-state> --answers - < answers.json
```

The answer document is the runtime's: its `version`, the brief's `digest`
copied unchanged as `request_digest`, and the answers by question id, the way
`ephor work review --json` lists them under each gate's `brief`. The command
exits non-zero when the runtime refuses, and says why. `--json` prints the
runtime's verdict whole, under its own field names, with `item` beside it and,
on a refusal, `says`. `ephor work transition`
refuses at a gate whose workflow asks required questions of its own and names
this command instead. Where the runtime prepares no briefs, the review carries
none, the Waiting screen opens the review as before, and `ephor work gate
answer` refuses and names `ephor work transition`.

How a workflow prepares the questions in the first place is `ephor guide gate`
(§8.20).

**A finished blocked ticket is read here, never decided.** A ticket that
finished with the verdict `blocked` is over, so it is no gate: it has no
transition and nothing waits on it. Its reason is still the thing to read, so
the review lists its verdict and its runtime result after every live gate's
files, labelled `<ticket> · finished blocked · verdict` and `… · result`, in
plan order
([§FS-005-dispatch.9.2](functional-spec/FS-005-dispatch.md#92-a-finished-blocked-verdict-is-read-beside-the-gates-never-as-one)).
Where no gate is live, the review still says so and lists them under it:

```text
$ ephor work review --item gdev:graal
No work is waiting at a human gate for this matter.
  file 1: gdev-graal-24550-e13a1739.fix-gate-1 · finished blocked · verdict — …/runtime/ephor/gdev-graal-24550-e13a1739.fix-gate-1.verdict.md
  file 2: gdev-graal-24550-e13a1739.fix-gate-1 · finished blocked · result — …/runtime/results/gdev-graal-24550-e13a1739.fix-gate-1.md
$ ephor work review --item gdev:graal --file 1
VERDICT: blocked — a person has to decide or do something first

Collection could not run because the VPN was down; a person must restore the VPN and re-run collect.
```

In a review that also has a live gate, the gate's transitions and files come
first and stay as actionable as ever; the finished files after them only open.
`--json` carries them in `files` while `gates` holds only the live ones, and
`ephor work list --json` carries the same files on the ticket as
`outcome_files`. A result the ticket never wrote is listed with its problem. A
finished ticket with no readable verdict, another verdict, or a cancellation
adds nothing and reads exactly as it did.

#### 8.7.3 Retiring a finished matter's work

A matter can finish on the forge while the work laid about it never does. The
issue closed because a pull request merged from a branch somebody else made,
the checkout went, and the plan is still in the work root with a ticket at
`fix`. That ticket is open work, so the matter stays on the feed with work rows
under it for as long as the plan is kept. Cancelling runs the machine's hooks
against an issue that is already closed, forgetting drops ephor's record and
leaves the plan owned by nobody, and `forget --done` skips the entry because a
ticket is open. **Retiring puts the work away**
([§FS-005-dispatch.36](functional-spec/FS-005-dispatch.md#36-a-finished-matters-work-can-be-retired-and-the-record-says-where-it-went)):

```text
$ ephor work retire --item github-issues:acme/widget#301
github-issues:acme/widget#301 — moved 1 plan(s) to /home/you/.local/share/ephor/archive/widget/github-issues-acme-widget-301-…/20261112T101500.123Z
  moved /home/you/c/widget/fix/issue-301/panta/github-issues-acme-widget-301-….rhei.md → …/1-widget-panta/github-issues-acme-widget-301-….rhei.md
    answer-1 · fix
  left /home/you/c/widget/fix/issue-301/panta/github-issues-acme-widget-301-….rhei.md.lock
  record /home/you/.local/share/ephor/archive/widget/github-issues-acme-widget-301-…/20261112T101500.123Z/retirement.json
```

The plans move unchanged. No ticket changes state, no line of a plan is
rewritten, no hook fires, and the forge is only asked questions. The ledger
keeps the entry and says where its work went (§8.10), so the work rows read
`retired → <archive>` from then on. Nothing retires by itself: an issue closing
is a condition retiring checks, never a trigger, and it is one matter at a time.

**Which matter.** `--item ID` names it. `--project P --branch B` names it by
branch, and so does standing in its checkout with neither: the ledger entries
that record the branch and the matters the checkout's open plans belong to must
come to exactly one, and where they come to none or two the command names them
and asks for `--item`.

**When it is allowed.** The forge is asked at the moment of retiring, never the
cache
([§FS-005-dispatch.36.1](functional-spec/FS-005-dispatch.md#361-it-is-allowed-only-where-the-forge-says-the-matter-is-over-and-nothing-is-open-from-its-branches)).
An issue must be closed, or have a merged pull request the forge links as
closing it. A pull request must no longer be open. And no pull request may
still be open from any branch the work could be on, whoever pushed it: a fork
whose branch has the same name counts. Those branches come from the checkout,
from what the ledger, the plans and the lay records name, and from the heads of
the pull requests that close the issue. The project's default branch, and a
recorded branch whose recorded checkout is a directory of checkouts rather than
a checkout, are set aside with the reason. `--pr-branch NAME` adds one more
branch to check, and nothing else. A list the forge cut short is never read as
empty.

**What is taken.** Every open plan that something says is this matter's and
nothing says is another's
([§FS-005-dispatch.36.2](functional-spec/FS-005-dispatch.md#362-what-is-taken-is-every-open-plan-the-record-and-the-checkout-witness-as-this-matters)):
the `id` its tickets record, its lay record under `.ephor/`, and the ledger
dispatches whose plan it is. A plan nobody claims is refused unless
`--admit PATH` names it, beside `--item`, and the record says it was admitted
by you. `--admit` never takes a plan somebody else claims. A plan whose every
ticket is final stays where it is, listed as `left final`. A placement already
gone is listed as `already gone`. A plan that cannot be read refuses the whole
move.

**While a run is on it, nothing moves.** Retiring takes the runtime's own locks
for every root it moves from, without waiting, and holds them until the ledger
is saved
([§FS-005-dispatch.36.3](functional-spec/FS-005-dispatch.md#363-it-holds-the-runtimes-own-exclusion-and-asks-the-runtime-to-move-nothing)).
A lock already held, a root the runtime lists as live, or a recovery marker
refuses: `<root> is held by a live run; retire again when it ends`. A plan in a
root shared with other matters is blocked by a run on any of them. It never
breaks a lock, stops a run, or asks the runtime for a transition.

**Where it goes.** Under `$XDG_DATA_HOME/ephor/archive/`
(`~/.local/share/ephor/archive/`), one directory per retirement
([§FS-005-dispatch.36.4](functional-spec/FS-005-dispatch.md#364-the-archive-is-ephors-data-outside-every-root-and-nothing-tracked-moves-into-it)):

```text
archive/<project>/<item-slug>/<UTC stamp>/
  retirement.json                the record
  1-<project>-panta/             one directory per root, in the order read
    <plan>.rhei.md               a single plan file, or a workspace's content
    .ephor/<plan-id>/            its lay record
    states.yaml                  a copy of that root's machine
```

A single plan's lock file stays at its old path, and a workspace keeps the
runtime's own `.rhei/` directory and every lock where they were: what stays has
no plan index, so nothing reads it as a plan. Every file the runtime keeps in a
shared root for each of a single plan's tickets stays there too: under
`runtime/`, its result, its logs, spawns and session reports, its snapshot
sessions, its worktree reference, its exports and its accounting, and its entry
in the snapshot cache under `.rhei/cache/snapshots/`. So does every file ephor's
own machine and drafts keep there under `runtime/ephor/`: each ticket's report,
verdict, failures and reply, and the plan's own reply, drafted or posted. A
workspace takes the runtime's files with it, but a workflow's answer is drafted
in the root it was laid in, and stays there. The record's `left` names each.
Every move is a rename, so the archive must be on the same filesystem as the
plans, and outside every root, store, project and worktree a reader walks. A
path git tracks is never moved. Each of those refuses before anything moves.

**The record is written first.** `retirement.json` is written `pending` before
the first move, the ledger save is the commit, and then the record says
`committed`
([§FS-005-dispatch.36.5](functional-spec/FS-005-dispatch.md#365-the-record-is-written-before-the-move-and-a-retirement-left-half-done-is-finished-or-undone)).
A failure before the save puts everything back and marks it `rolled-back`. A
retirement cut short is found by the next `work retire` of the same matter,
which finishes it where the ledger already has it and undoes it where not. A
restore never writes over a path something has taken since. The record names
the matter, when, where, by whom and `--why`; what the forge said; every branch
checked and every one set aside; what each guard found; and each plan with its
witnesses, its open tickets and where it went.

**A refusal is an answer.** One sentence, exit 1, and nothing moved. Under
`--json` it is the `work-retire` shape with `refused` naming the guard:
`eligibility`, `forge`, `open-pull-request`, `branch`, `witness`, `unreadable`,
`live-root`, `tracked`, `archive`, `recovery` or `runtime`
([§FS-005-dispatch.36.6](functional-spec/FS-005-dispatch.md#366-it-is-one-command-about-one-matter-an-action-and-an-answer-a-program-reads)).
`--dry-run` asks the forge, reads every plan and probes every lock, and writes
nothing, not even a lock file: it says `would move` where it would have moved.

**It is a key too.** `⌫ retire the leftover work of this finished matter` is in
the action menu of a finished matter that still has work, and of a branch that
belongs to exactly one (§7.1). It asks before it runs.

### 8.8 By hand

Recipes are for the work that repeats; most work does not. `a` on the work
screen takes one line and makes an ordinary ticket of it — same dossier, same
plan, same order, your words as the brief:

```
┌ ask for something ───────────────────────────────────────────────┐
│ bump the retry timeout to 30s and re-run the flaky test▌          │
│ becomes a ticket with the dossier · enter opens it · esc cancels  │
└──────────────────────────────────────────────────────────────────┘
```

An ask is **refused for nothing but being unrunnable**. Selectors say what
ephor volunteers, not what you may ask for: a merged pull request, an item no
recipe covers, a second ask on work already running are all fair.

From the shell:

```bash
ephor work ask --item github-prs:acme/widget#42 "bump the retry timeout to 30s"
ephor work ask --item github-prs:acme/widget#42 < ask.md      # composed in an editor
ephor work ask --item ID --state review "…"                   # start elsewhere in the machine
```

### 8.9 Commands

```bash
ephor work                                  # = work list
ephor work list [--project P] [--open] [--json]
ephor work dispatch [--project P] [--item ID] [--recipe R] [--kind K]
                    [--again] [--hand H] [--updated-within DAYS]
                    [--ranking PATH] [--limit N] [--dry-run] [--act] [-- RUNNER_ARGS…]
ephor work ask --item ID [WORDS…] [--state S] [--dry-run]
ephor work sync [--project P] [--dry-run] [--act] [-- RUNNER_ARGS…]
ephor work cancel --item ID TICKET… [--why WORDS] [--dry-run]
ephor work retire [--item ID | --project P --branch B] [--admit PATH]… [--pr-branch NAME]…
                  [--why WORDS] [--dry-run]
ephor work run [--project P] [--item ID] [--due [--max-concurrent N] [--except ROOT|ITEM]…]
               [--watch] [--force] [--act] [-- RHEI_ARGS…]
ephor work workflows [--project P] [WORKFLOW] [--json]
ephor work lay ENTRY --item ID [--values FILE]… [--set INPUT=VALUE]… [--hand H] [--dry-run]
ephor work process (--item ID [--entry E] [--set INPUT=VALUE]… | --all [--project P]… [--act])
                   [--dry-run] [--json]
ephor work dismiss --item ID --reason WORDS [--json]
ephor work forget [--item ID | --done | --missing]
ephor work states [--project P] [--json]
```

- **`list`** reads each ticket's state out of its plan every time — every plan
  the record says is that matter's, the one ephor wrote and every one a
  workflow laid beside it. The ledger
  never caches it — a watch reporting on itself is the one thing this must not
  do. `--open` hides work that is finished and current, so a matter whose laid
  workflow plan is still going is open work and is shown
  ([§FS-005-dispatch.35](functional-spec/FS-005-dispatch.md#35-what-a-ledger-entry-may-be-forgotten-for-is-read-from-the-plans)).
  The one task a row names is a gate or a person wait first, then the task a
  live run holds wherever it sits in the plan, and only with neither the last
  open task — so a laid workflow whose supervisor is running reads as
  supervising, not as its unstarted last step
  ([§FS-005-dispatch.15.2](functional-spec/FS-005-dispatch.md#152-what-a-run-is-doing-is-read-from-the-runs-own-stream)).
- **`dispatch`** is the sweep: every item that matches a recipe and has no work
  yet. It takes the *first* matching recipe unless `--recipe` names one. A
  recipe named for one `--item` that the item does not offer is refused with
  its reason — the selector field that refused, `kinds` included, the template
  field the item lacks, or that no recipe by that name is configured — as a
  `refused` row under `--json` and the same sentence as a `note:` in prose,
  exiting 1
  ([§FS-005-dispatch.27.1](functional-spec/FS-005-dispatch.md#271-a-recipe-asked-for-by-name-and-not-offered-says-why)). It
  skips items that already have work — naming `--recipe` asks for that work
  specifically and lands as another ticket; `--again` overrides the skip
  entirely. Issues with an open GitHub prerequisite are skipped until it
  closes. `--hand <hand>[:<effort>]` is your pick of who does it, for this
  invocation alone (§8.4). Eligible items dispatch newest `updated_at` first
  unless a **ranking** orders them: `work.ranking` (below) or `--ranking PATH`
  for this run alone names a file of item ids, one per line, most important
  first — ranked items go first in the file's own order, everything else
  follows in the order it already had. `--limit N` bounds how many items are
  actually dispatched (opened, or would-open under `--dry-run`); an item a
  filter or existing work steps over costs nothing against it. A ranking file
  that is absent, empty, or unreadable falls back to today's order rather than
  failing, and the sweep says which of the three happened, along with any id
  the file named that matched nothing
  ([§FS-005-dispatch.26](functional-spec/FS-005-dispatch.md#26-an-ordering-already-made-can-be-read-and-a-limit-bounds-what-runs)). Pass runtime arguments after `--`; dispatch gives the vector unchanged and in order to every autorun this invocation starts, does not remember it for later sweeps, and supplies none when omitted, as before.
- **A named move or a sweep.** A move is yours when it names the matter:
  `--item` on `dispatch`, `ask` and `lay`, `run --item` without `--due`, or a
  key on the matter's row. Everything else is a sweep, whoever typed it —
  `dispatch` without `--item`, `sync` whether it would open work or reopen it,
  `run --due` with or without `--item`, a plain `run` with or without
  `--project` and `--act`, and the sweep `dispatch --item` runs after it
  writes. The difference matters for a source you listed as private
  (§4.2): **no sweep writes or starts work on its matters**. `sync` and a bare
  `dispatch` report such a matter as `passed-over`, with `hold:
  {"kind": "private", "source": "chatgw"}` beside a sentence naming the source,
  and write nothing — not even where the matter moved under work you laid.
  `run --due` passes a root over with the same hold where every ticket that
  would have made it due is about a private matter, naming each one; a root that
  also holds other due work runs that work alone, and the run is never pointed
  at a plan holding a private ticket. A plain `run` does the same, its
  `passed-over` row carrying `hold` and `reason` as the sweep's do, and keeps
  everything else it is: blind to `autorun`, and held by no ceiling. Whose a ticket is, is read off the ticket
  itself, so a ticket laid in a project's root before you listed its source stops
  autorunning too. Your named moves are untouched: `dispatch --item` writes
  under your private root (§8.4), and `run --item` or the run key starts it
  ([§FS-018-private-sources.3](functional-spec/FS-018-private-sources.md#3-only-a-named-move-writes-or-starts-work-on-a-private-matter)).
- **`run`** groups by work root and names the plans ephor's record says are
  that work's, so a runtime project you keep in the same checkout for your own
  work is not swept in. One root at a time: tickets in one root are about one
  checkout, and two agents in one working tree edit the same files. Pass
  runtime flags after `--`.
  `--item <id>` runs the whole of one matter's work — the plan ephor opened and
  every plan a workflow laid beside it, whether or not that entry said
  `autorun`, since a reader typing a name is the reader who was always meant to
  start it (§8.15.1). Both kinds in one root come out as **one run** naming both
  plans, because two would refuse each other. The key inherits none of the
  ceilings, budget refusals or back-offs `--due` reads below: you are present
  and deciding, so a full budget warns and refuses nothing for each selected
  group whose root passed validation. A root refused before ordinary start
  handling is excluded from that lookup; if every selected root is refused
  there, no budget warning is printed. A valid root remains warning-eligible
  when a live run later refuses it. The one rule that survives is one live run
  per checkout, refused by name and lifted by `--force`. Three answers you can tell apart
  ([§FS-005-dispatch.30](functional-spec/FS-005-dispatch.md#30-a-run-asked-for-by-name-reaches-the-whole-of-that-matters-work)):
  an id **no work is recorded about** is refused by name on the error stream and
  exits `2`, naming `work dispatch` and `work lay` as the verbs that would give
  it work; a matter the record knows **holding nothing a run would advance**
  names the matter, says its work holds no task that is open, unclaimed and not
  parked, and exits `0`, with that sentence in the reading's `says`; a matter
  **holding work** prints the run lines. With no `--item` the same reading runs
  over every matter the record knows in the projects you gave, so a plain
  `ephor work run` starts laid plans too.
  It **starts the run detached** and prints the id it was given
  ([§FS-005-dispatch.20](functional-spec/FS-005-dispatch.md#20-a-run-of-the-runtime-starts-beneath-the-screen-and-is-watched-by-attaching));
  `--watch` keeps your terminal and watches the run here, which is also what a
  runner with no detached shape does unasked, saying so. A plan whose checkout
  a live run holds — its own root's, another root's over the same tree, or one
  this invocation just started — is **refused by name**: `a run is live in this
  checkout: <id>`. `--force` lifts that refusal alone, and nothing with `--due`.
  A work root **nothing may be started in at all** is refused by name too, and
  `--force` does not lift it: one whose `states.yaml` will not read, so nothing
  in it can be judged runnable, and one whose checkout is standing on a branch
  other than the one the record says the work belongs on, which is named. Both
  count in `refused` and exit non-zero, because a reader who asked for a matter
  by name must never be told its work holds nothing when the truth is that the
  root was never looked into. This root refusal is settled before live-run
  safety on both the command line and the work screen; `--force` skips only the
  later live-run refusal.
  `--due` is the other question entirely: not "run this item's work" but
  "start whatever should be running and is not"
  ([§FS-005-dispatch.24](functional-spec/FS-005-dispatch.md#24-work-nobody-has-to-start-starts-itself)).
  It reads the world rather than the ledger — every work root, the plans in
  it, the machine's own words about their states, and the runtime's lock — and
  starts a detached run on each root holding an open, unclaimed, unparked
  ticket from a recipe that said `"autorun": true` — or a plan a workflow
  entry that said it laid down, whose tasks are read where the runtime wrote
  them and judged by the machine beside them — or by the root's, where they
  keep none (§8.15.1). A root whose **checkout** a live run holds gets nothing
  — its own root's run, or another root's over the same tree, including one
  taken earlier in the same sweep — so the sweep is safe to run as often as you
  like and starts one run however many times you invoke it. A root whose start
  failed rests before
  it is tried again, longer each consecutive time, so a runner that refuses
  cannot become a spawn loop. A root whose last run **started and advanced
  nothing** rests the same way and for the same reason, because the start
  worked and so nothing was remembered of it: the sweep reads what that run
  said of itself — did any pass it recorded report progress, did any slot it
  released end in a completing outcome — and either is enough to count as
  movement, while an outcome word this reader does not recognize leaves the
  reading inconclusive and rests nothing. The interval is the same arithmetic a
  failed start rests under — five minutes, then ten, doubling to a two-hour cap
  — though only its first two steps are ever reached here, because the rest
  ends before the cap can bite: past three consecutive runs that
  advanced nothing the root is not started at all until one advances there or
  you start one by hand, and every sweep says so in the row where it used to
  say `started`. A run that moves something drops the memory at once. None of
  this ever refuses a run you asked for by name — `ephor work run --item <id>`
  on a root the sweep has given up on still runs it, and `--force` neither
  lifts this nor needs to. `--except <root|item>` is the same skip with no
  judgement in it: give it a work root on disk, or the id of a matter whose
  work lives in one, as often as you like, and each named root is left out of
  this one sweep and named back in the row and in `--json`. A value that is
  neither is refused quoting it, and so is `--except` without `--due`. What it
  will not do is narrow the width the `--act` gate is counted over
  ([§FS-011-command-line.10](functional-spec/FS-011-command-line.md#10-a-mutating-verb-above-one-project-reports-and-acts-under---act)): a
  sweep reaching four projects that excludes every root but one is still a
  sweep over four. Where the runner has no detached shape the sweep
  starts nothing and says so: a run nobody asked for must not take a terminal.
  Nothing is due unless a recipe or a laying entry asked for it — silence
  still means you press the key. Three nested ceilings bound the roots in
  flight: `work.max_concurrent` across the whole site,
  `organizations.<org-id>.work.max_concurrent` across the projects the registry
  puts in that organization, and `projects.<id>.work.max_concurrent` inside
  both. Omitted ceilings are unlimited and zero starts no new runs. All three
  are evaluated and a start is refused by whichever is full first, outermost
  named first. A project ceiling written above its organization's or above the
  site's is a `note:` naming the project, the ceiling above it, and both
  numbers — it is not refused and it is not rewritten, and the ceiling above it
  still bounds its total, and the site number a pair is measured against is
  the configured one. A ceiling of `0` above is a pause rather than a budget,
  so the numbers under a paused site or organization are not noted. An
  `organizations` id no registry row places a project in is a `note:` too:
  whatever is written there reaches nobody, and a ceiling may not quietly be
  nothing. Beside those,
  `work.max_active` and `projects.<id>.work.max_active` bound only the live
  roots something runs in, or is about to
  ([§FS-005-dispatch.24.4](functional-spec/FS-005-dispatch.md#244-a-live-root-holds-an-agent-slot-while-something-in-it-runs-or-is-about-to)). A root costs a `max_concurrent` slot but no
  `max_active` one while it is only waiting: no agent, program or poll attempt
  of its run holds a ticket, no open ticket sits in a poll of a minute or less,
  and at least one sits at a gate or in a poll that waits more than a minute
  between attempts. The line is fixed: `61s` and `30m` free their root
  between attempts, while `1m`, `60s` and `0s` hold it, whoever the poll
  waits on. Such a root is *parked* where a person is what it waits on —
  gating, or a poll declaring `waiting_on` — and *polling* where only a
  machine is: a poll on CI, the merge queue or a release tag. A ticket the run
  has not taken up yet neither holds the slot nor gives it back, so a root
  holding nothing but such tickets counts as active, and so does a root whose
  machine, plan or poll interval cannot be read, since a misreading must not
  hand out capacity. They read exactly as the ceilings above: omitted is unlimited and
  zero starts no new runs. On this command, `--max-concurrent N` replaces the
  configured aggregate roots-in-flight ceiling for this one sweep while
  organization and project ceilings remain in force; a project ceiling above
  that one-sweep number is your own choice and is not noted, and there is no
  flag for `max_active`. Already-live roots consume capacity,
  including roots outside a `--project` filter. New starts consume a
  slot only while their runtime lock remains held, so a refused or immediately
  completed start leaves room for the next root. Candidates follow
  `work.ranking`, with every unranked root retaining the previous deterministic
  order. An eligible root omitted only because a ceiling is full, or because a
  live run in another work root holds its checkout, is printed as `passed-over`
  with the reason naming the key or that run (also under `--json`) and does not
  increase `failed`. A root not live whose every ticket that would have made it
  due sits in a tree an open gate holds — a supervisor above a subtask in a
  gating state — waits on a person: it is passed over naming the gated ticket
  and its state, takes no slot and no no-advance strike, drops any no-advance
  rest or stop it had, and is due again on the first sweep after the ticket
  leaves its gate
  ([§FS-005-dispatch.24.3](functional-spec/FS-005-dispatch.md#243-a-root-waiting-on-a-person-is-passed-over-not-started)).
  The reading says how many roots are live and how
  many of those are parked and how many polling, in prose and under `--json`,
  so a full ceiling never hides that a person is holding one of the slots; the
  prose line and a `max_active` refusal name the polling roots only where there
  are some, so a site with no machine waits reads as it always did. Ceilings
  gate starts, not runs already under way: several free roots resuming at once
  — an author answering, a build finishing — can carry active roots above
  `max_active` until one finishes. Beside all four,
  `max_spend` and `max_tokens` bound what this sweep and the one at the end of
  `work sync` may *spend* in a trailing window, at the same three scopes and
  asked after the two above them (§8.3).

  Under `--json`, every `passed-over` row also carries `hold`: the first hold
  that stopped the root, as data, beside a `reason` whose wording is unchanged
  ([§FS-005-dispatch.24.2](functional-spec/FS-005-dispatch.md#242-a-passed-over-row-names-its-hold-as-data)).
  A script selects on `hold.kind`, never on the words of `reason`, which are
  for a reader and may change. The kinds, in the order the sweep asks them:

  | `kind` | held because | members beside `kind` |
  |---|---|---|
  | `private` | every ticket that would have made it due is about a matter a source you listed as private reported (§4.2) | `source`, as listed; `tickets`, each `{ticket, state}` held |
  | `excluded` | your `--except` named the root | `except`, the value as you gave it |
  | `person` | every ticket that would have made it due is held by a gate in its own tree | `tickets`, each `{ticket, state}` gated |
  | `rested` | the last run advanced nothing; tried again later | `run`, `count`, `until` |
  | `stopped` | three runs in a row advanced nothing; started again only by hand, by a run that advances, or once found waiting on a person | `run`, `count` |
  | `tree` | a live run holds the checkout | `root` it was started from, `run` where it published an id |
  | `pools` | a plan needs pools that cannot be had together ([8.19](#819-what-a-provider-has-left-and-which-alternate-gets-the-ticket)) | `plan`, `pools`, `pool`, `until` where known |
  | `concurrency` | `max_concurrent` or `max_active` is full | `scope` (`site`, `organization`, `project`), `id` below the site, `key`, `limit`, `count` |
  | `budget` | `max_spend` or `max_tokens` is full | `scope`, `id`, `key`, `limit`, `total` where measured, `until` except under a ceiling of `0` |

  The vocabulary is open: more kinds may come, so read one you do not know as
  *not startable*. Only the first hold is named, so a `concurrency` row under
  `--max-concurrent 0` may stand over another ceiling that is full as well;
  a free slot starts a root held by `concurrency`, and not one held by
  `budget`. A sweep above one project without `--act` asks only a private
  matter, `--except`, a root waiting on a person and the no-advance holds, so
  its rows carry only `private`, `excluded`, `person`, `rested` or `stopped`,
  and its `would-run` rows carry no `hold` at all. `private` comes first because
  nothing a sweep could wait for lifts it: only your named run does. A plain
  `run`, which names no matter, asks `private` and nothing else, so it is the
  one hold its rows carry.
- **`workflows`** and **`lay`** are the runtime's own workflows, offered as
  actions (§8.15). `lay` writes a plan of its own beside the matter's and runs
  nothing; `--dry-run` shows what would answer every input first. Where the
  entry says which branch its work belongs on (§8.18) and that workspace is not
  there, `lay` makes it before writing — and `--dry-run` makes nothing at all
  and names the workspace it would have made.
- **`process`** is what `Enter` on a new Waiting row does (§6): the matter's
  proposal — or the entry `--entry` names — laid exactly as `actions run` or
  `lay` would lay it, recorded against the matter, and then a start asked of
  the sweep's own admission for that matter's roots alone. What the admission
  holds back is laid all the same, says `queued` and the admission's own
  reason, and the next sweep starts it whatever its recipe asked
  ([§FS-005-dispatch.24.5](functional-spec/FS-005-dispatch.md#245-work-processed-from-waiting-waits-for-its-slot)). A held matter, one with work already, and a workflow with
  an input nobody answered are refused, the last naming the `--set` it wants.
  `--all` is `A`: every unambiguous new row, with the others listed as left
  for you; above one project it is a sweep and acts only under `--act`.
- **`dismiss`** records that a matter needs no rhei, with the reason, which
  takes it out of New. Nothing is written to lift it: the matter moving lifts
  it, by the same comparison that reopens work
  ([§FS-019-waiting.7.4](functional-spec/FS-019-waiting.md#74-x-records-that-a-matter-needs-no-rhei)).
- **`forget`** drops ledger entries only. Ephor deletes no plan: they are the
  record of what was done. What it prints about each entry is read from that
  entry's plans and from the disk, not from the entry's own path: a plan still
  on disk *stays at* its path, and one something else removed — with the
  checkout it sat in, say — *was already gone*, named by the path it was at
  ([§FS-005-dispatch.35.1](functional-spec/FS-005-dispatch.md#351-what-forget-says-it-left-is-read-from-the-same-plans)).
  `--json` keeps `item` and `plan` and says the same per plan in `plans`.
  `--done` drops entries whose plans are all finished, the matter's own and
  every one a workflow laid beside it; a plan it
  cannot read is not a finished one, so `--missing` is the verb for an entry
  whose plan is gone, and `--item` names one entry whatever its plans say
  ([§FS-005-dispatch.35](functional-spec/FS-005-dispatch.md#35-what-a-ledger-entry-may-be-forgotten-for-is-read-from-the-plans)).
  Neither sweep drops an entry that still has something open, and nothing is an
  exception to that: `--missing` takes the entry whose unreadable plan is all it
  has left, and leaves one whose other plan holds a task that is not final. What
  a plan **ephor itself wrote** and lost is an exception to is the sentence
  above it — its absence is ephor's own record of something gone, so it counts
  as finished rather than as unread, and `--done` takes the entry where nothing
  else of that matter's is open.
- **`retire`** puts a finished matter's open work into an archive and keeps the
  ledger entry, which says where it went (§8.7.3). It is the third way of
  taking work back: `cancel` moves tickets through the runtime and keeps the
  plan, `forget` drops the record and leaves the plan where it is, and `retire`
  moves the plan and keeps the record. Once a matter's work is retired,
  `forget --done` reads the archived plans, `forget --missing` takes the entry
  only once its archive is gone, `forget --json` names a retired plan by
  `retired_to`, and `cancel` is refused for a ticket in a retired plan, naming
  the archive.
- **`states`** prints the site's state machine — its `work.states`, or the
  shipped one when it sets none — or with `--project` the one that project's
  new work roots get: its own `work.states`, else the site's, else the shipped
  one. That is byte for byte what ephor installs into a new root of the
  project; an existing root keeps its own `states.yaml`. Standard output is the
  machine and nothing else, so it can be redirected into a root; without
  `--project`, a `note:` on standard error names each project that overrides
  the site's machine. `--json` adds `project`, `tier` (`project`, `site` or
  `shipped`) and `overrides`, every overriding project with its path
  ([§FS-011-command-line.7](functional-spec/FS-011-command-line.md#7---json-is-the-same-answer-not-a-second-one)).

### 8.10 The ledger

`~/.local/state/ephor/work.json`, keyed by item id — the same key unread
tracking uses:

```json
{ "version": 1,
  "entries": {
    "github-prs:acme/widget#42": {
      "project": "widget",
      "title": "Retry window",
      "root": "/home/you/c/acme/widget/panta",
      "rhei": "github-prs-acme-widget-42-922ddbdc",
      "plan": "/home/you/c/acme/widget/panta/github-prs-acme-widget-42-922ddbdc.rhei.md",
      "dispatches": [
        { "ticket": "fix-gate-1", "recipe": "fix-gate", "at": "2026-08-12T06:10:00Z",
          "snapshot": { "updated_at": "…", "state": "open", "passed": 12,
                        "failed": 2, "running": 0, "blocked": false, "messages": 3 } },
        { "ticket": "", "recipe": "review-change", "at": "2026-08-12T09:31:00Z",
          "plan": "github-prs-acme-widget-42-review-change-47d86789",
          "snapshot": { "…": "…" } }
      ]
    }
  } }
```

A dispatch carrying a `plan` laid a workflow down beside the matter's own
plan rather than a ticket inside it (§8.15); its `ticket` is empty because
there is none.

A retirement (§8.7.3) adds two fields and changes none. The entry gains
`retirements`, one per retirement, oldest first, and each dispatch whose
placement it took gains `retired_at`:

```json
"retirements": [
  { "at": "2026-11-12T10:15:00.123Z",
    "record": "/home/you/.local/share/ephor/archive/widget/…/20261112T101500.123Z/retirement.json",
    "archive": "/home/you/.local/share/ephor/archive/widget/…/20261112T101500.123Z",
    "plans": [
      { "from": "/home/you/c/acme/widget/panta/github-prs-acme-widget-42-922ddbdc.rhei.md",
        "to": "/home/you/.local/share/ephor/archive/widget/…/1-widget-panta/github-prs-acme-widget-42-922ddbdc.rhei.md" },
      { "from": "/home/you/c/acme/widget/panta/github-prs-acme-widget-42-review-change-47d86789",
        "absent": true } ] } ]
```

A dispatch keeps its `root`, `plan` and `branch` as written, so the ledger
still says where the work was laid. Every reader takes a dispatch with
`retired_at` as moved to where its retirement says: its row reads `retired →
<archive>`, it is not open work, and it is not missing while the archive is
there. Where the archive is gone the row says `retired; archive missing at
<path>`, and the placement counts as missing from then on. A dispatch that was
retired is not work already handed over, so new work about the matter is a new
plan, whose first ticket says where the earlier work is kept. An older ephor
reads the ledger and ignores both fields.

It answers one question — has this been handed over? — and holds the
fingerprint that answers the next: has the item moved since. An entry whose
plan has been deleted is reported as missing, never repaired.

### 8.11 Rebasing a branch that has fallen behind

A rebase is two git commands and a question. The commands are the same every
time and a model is not needed to type them, so ephor runs them first and hands
over only the question ([§FS-005-dispatch.12](functional-spec/FS-005-dispatch.md#12-work-an-algorithm-can-finish-does-not-start-with-a-model)).

```bash
ephor rebase                                  # the working directory
ephor rebase --project widget --checkout ~/c/widget/you/ABC-42-retry
ephor rebase --onto release/24 --checkout .   # some other base
ephor rebase --upstream --checkout .          # onto the branch's published copy
ephor rebase --item forge:widget/42 --dispatch    # and open a ticket on conflict
ephor rebase --item forge:widget/42 --dispatch --hand luna:high   # …to that hand
```

It fetches and replays **every repository in the checkout** — the project
type's `repos` where the registry names them, otherwise every git working tree
directly under it — onto the project's `main_branch`, and reports per
repository. Nothing is stashed: a repository with uncommitted work is named and
left alone. A declared repository whose working tree is not on disk is named
too — in the summary and per repository in the report — and gates nothing:
retrying the rebase will never replay a tree that is not there, the missing one
holds none of your change, and the condition was as true before you ran it as
after. It is a fact about the checkout rather than an outcome of the run, and
the command whose exit code answers for it is `ephor checkout`, which completes
a workspace that is missing repositories. Nothing is pushed either; a replayed
branch cannot fast-forward,
and forcing is a decision that belongs to a state that says so
([§8.5](#85-a-script-in-front-of-the-agent)).

**`--upstream`** replays onto the other ref: each branch's own published copy,
resolved per repository from its `HEAD`
([§FS-004-quick-actions.8](functional-spec/FS-004-quick-actions.md#8-a-branch-that-trails-its-own-published-copy-is-offered-the-rebase-onto-it)).
That is a different ref in every repository, so it takes no branch name and
excludes `--onto`. It is what answers the checkout a poly-repo workspace
actually leaves behind: a branch grown with `git worktree add -b`, pushed, and
carrying no tracking configuration — where bare `git rebase` refuses to start
at all. In a checkout that pushes somewhere other than it fetches from — a
fork, named by `remote.pushDefault` or `branch.<name>.pushRemote` — the copy is
looked for on the fork first and the fork is fetched too, so a fixup a reviewer
pushed there since you last fetched is what you replay onto. A repository that
has published nothing is reported as *nothing published* and the run still
succeeds; there was simply nothing to replay onto.
Replaying onto your own copy rewrites commits that copy already has, so landing
it needs the same leased force push the rebase onto main does.

| Exit | Means | The machine sends it to |
|---|---|---|
| `0` | every repository that is here is on the base — replayed, already there, or with nothing published; a declared one that is not here is named | land it |
| `3` | one stopped in a conflict, left mid-rebase with the files named | an agent |
| `1` | uncommitted work, no repository, or git refused | a person |

**What becomes of a stopped tree is the caller's, and only that much is.**
There is one replay, and the disposition of a conflict is an argument to it
([§FS-005-dispatch.12](functional-spec/FS-005-dispatch.md#12-work-an-algorithm-can-finish-does-not-start-with-a-model)) — never a second implementation, which would eventually disagree with
the first about what a clean rebase is. A replay somebody is waiting on
**leaves** the conflict standing in the working tree, because that is the
state resolving it needs: the reader's key, a program state, `--dispatch`, the
interface, and every `ephor rebase` on the command line. A replay nobody is
waiting on **restores** it — aborts that repository's rebase, puts it back on
the commit it was on, and reports the conflict instead — and the hourly sweep
([§8.11.1](#8111-sweeping-every-idle-checkout-onto-main)) is the only caller
that asks for it. Under `--json` the conflicted repository carries `restored`
saying which, and the report says it in prose too, because a reader sent to
find a conflicted working tree that is not there would doubt the report.

Under **neither** value is a repository found *already* stopped in a rebase
touched. It is reported and left exactly as it was: the rebase standing there
is not this replay's, and aborting it would destroy a resolution somebody had
begun, which is the one thing worse than the drift any of this corrects.

Each argument can arrive as an environment variable instead — `CHECKOUT`,
`PROJECT`, `ONTO`, `UPSTREAM` (set to any non-empty value), `ITEM`, `HAND`,
`REPORT` — which is how a program state passes it `{meta.*}`. The refusal of
`--upstream` with `--onto` holds in these spellings too: the flag parser
cannot see the environment, and silently preferring one would run a different
rebase than the state asked for. `config/ci-green.example.states.yaml` wires
the whole path:

```
rebase ──0──► land-rebase ──► rebased        (FORCE_WITH_LEASE=1 on land.sh)
   └───3───► resolve-conflicts ──► verify-rebase ──► land-rebase
   └─nonzero─► needs-human
```

**What it replayed is one outcome told twice.** Your terminal is handed
prose — a headline, one indented line per repository, and git's own words
indented under the line they belong to — while `--report <path>` and the
`report` field of `--json` carry the same account as the markdown document they
were declared to be
([§FS-011-command-line.11.1](functional-spec/FS-011-command-line.md#111-what-a-terminal-is-handed-carries-no-markup-it-does-not-render)).
Every repository is called what the registry calls it — its role, failing that
the handle its row gave it, and only failing that its path — in both tellings
and in the ticket a conflict opens, while the `repo` field a program reads goes
on carrying the path it opens a directory with
([§FS-011-command-line.11.2](functional-spec/FS-011-command-line.md#112-a-report-names-a-repository-for-its-reader)).
A project whose one repository is the root of its checkout is therefore never
introduced by a full stop.

`land-rebase` is a landing state of its own precisely because it forces:
`land` proper never does, and a replayed branch is the one case where the push
has to rewrite what the remote already has. It is `--force-with-lease`, so a
remote that moved under you refuses the push instead of overwriting somebody
else's commits.

The `⤴ rebase onto …` entries in the action menu run exactly this command,
and run it as a job: the interface stays where it is and the replay is watched
from its row ([§8.14](#814-jobs--what-ephor-runs-beneath-the-screen)).

Give the `rebase` recipe `"state": "rebase"` in your `status.json` for tickets
to start there; with the shipped two-state machine they start in `fix`, where
the brief tells the agent to run `ephor rebase` itself and resolve what it
stops on.

#### 8.11.1 Sweeping every idle checkout onto main

Everything above is one checkout. Given a scope selector, the same replay is
swept over **every branch checkout** of every project the selector names
([§FS-004-quick-actions.6.1](functional-spec/FS-004-quick-actions.md#61-the-same-replay-over-every-checkout-nobody-is-holding)):

```bash
ephor rebase --org foundation            # what it would do, and nothing else
ephor rebase --org foundation --act      # do it
ephor rebase --workspace widget --act    # one project's branches
```

A selector is what enters it and nothing else. A bare `ephor rebase` inside a
checkout is what it always was, byte for byte; the three wide forms exited 2
before this and sweep now, which is the one thing about this verb that changed
for a caller. `--project` keeps the meaning it has — *which project the one
checkout belongs to* — and is **refused beside a selector**, exit 2, as are
`--checkout`, `--item`, `--dispatch`, `--hand`, `--onto` and `--upstream`: each
of them names one checkout or one matter, and a sweep has neither. Every one of
those command lines exits 2 today as well, so nothing that works now gains a
refusal. `--report` needs no such refusal and writes the sweep's own report.

**It writes only under `--act`, at any width.** The gate elsewhere counts
projects, because one project resolved is what those command lines did before
the rule ([§3.2](#a-sweep-that-writes-reports-first---act)). That reason does
not carry here: `rebase`'s byte-for-byte was one *checkout*, so
`ephor rebase --workspace <one project>` would replay every branch checkout in
it, which is not the act the count was protecting. A `rebase` that sweeps
nothing is outside the rule entirely, and refuses the flag by name.

**What it enumerates**, and the four questions asked before any git runs. The
project's main-branch checkout is not swept — that directory is `ephor update`'s,
and where both could claim it `update` wins, because branch drift is the whole
subject here. Of the rest, a checkout is **passed over** — said, with its
reason, never silently skipped — when:

1. **a live run holds the tree.** The one that matters: an agent mid-edit in a
   working tree rebased under it loses work nothing recovers. The same reading
   the `work run --due` sweep makes, over the tree rather than over the kind of
   caller, and never forced — `--force` is the reader's word about a run they
   asked for by name, and it reaches no sweep
   ([§FS-005-dispatch.24](functional-spec/FS-005-dispatch.md#24-work-nobody-has-to-start-starts-itself));
2. **the branch has an open pull request that is not a draft.** A branch under
   review is somebody's to move. A draft does not protect it, because a draft
   is not yet anybody's to review;
3. **a conflict ticket from an earlier sweep is still open about it.**
   Otherwise an hourly timer retries one conflict forever. The ticket's id is
   the branch's — a readable slug and a fingerprint of the exact name, so that
   `clash/here` and `clash-here` are two tickets rather than one checkout
   passed over on the other's.

**The review answer comes from what the watch already knows** — a cached
matter, not finished, whose head branch is this branch — freshened once per
project where the cache has aged past the TTL, the way a `status` reading is,
and never once per branch. A run held at the gate freshens nothing: fetching
calls the forge and rewrites the cache, and a run that is only reporting writes
nothing, so it reads what the last `ephor refresh` left. Where there is still
no current reading — no cached feed, or a history **that could have carried a
pull request** that is stale, failed or never answered — **none of that
project's checkouts is replayed**: it is reported as not reached and the sweep
exits non-zero. *Could not tell* is not *no*, and the branch that question
protects is exactly the one nobody is present to protect by hand. Which
histories those are is read from the source's name and the capability: the
whole answer of `github-prs`, `github-ci` and `github-threads`, and a forge
extension's `pull-requests` and `notices`, because an extension declares
`pull_requests` among its capabilities and *could not tell* governs there too.
"Never answered" is judged from the project's bindings, as its age is
([§FS-011-command-line.12](functional-spec/FS-011-command-line.md#12-a-feed-read-from-a-cache-past-its-ttl-says-so)): a bound source with no history in the
cache has not answered, however fresh the rest of it is.

**A narrowed refresh does not make pull requests safe to replay.** After
`ephor refresh graal --source gdev --only issues` the project is still as old
as its pull-request history, so an unheld sweep still finds it past the TTL
and refetches it whole before it reads; a held sweep freshens nothing and
refuses on a pull-request history that is stale, failed or never answered
([§FS-011-command-line.9.2](functional-spec/FS-011-command-line.md#92-a-refresh-narrowed-to-one-source-or-one-capability)). A source that reports
messages, a status line, or the project's own tasks stops nothing however it
failed — it could never have answered the question, and one expired credential
on such a source would otherwise stop every rebase in that project, hourly,
forever. For the same reason an open pull request whose draft state the forge
never reported protects the branch. One project that cannot be read stops that
project and no other.

**The sweep's own report is told the same twice**, and a replay nested inside
it follows the sweep's destination rather than its own: the sweep printing to a
terminal gathers the checkouts it stopped on under a section of their own and
nests each replay as prose indented one level under that line, and the same
sweep writing `--report <path>` or filling the `report` field of `--json` nests
each as markdown
([§FS-011-command-line.11.1](functional-spec/FS-011-command-line.md#111-what-a-terminal-is-handed-carries-no-markup-it-does-not-render)).
The nested report's reader is the document it arrived in, so no caller reads
its form off anything but its own destination.

**A conflict puts the tree back and is always reported.** The sweep asks the
replay for the restoring disposition ([§8.11](#811-rebasing-a-branch-that-has-fallen-behind)),
so a checkout it stopped on is left on the commit it was on with a clean
working tree, and the conflict is in the sweep's own report, in prose and under
`--json` alike. One checkout is not put back: one the sweep found *already*
stopped in a rebase somebody else began. Nothing touches that tree, so its row
reads `conflicted and left as found` rather than `conflicted and put back`, and
the reading's `restored` is `false`.

Where the project's work configuration names a `rebase-sweep` recipe, the
conflict is **also** a ticket, in that project's own work root and in one plan
named after the sweep, with one ticket per conflicted checkout appended by
every later sweep. The ticket closes with what became of the tree — restored,
or left as it was found and the conflict still standing in it — without which a
reader sent to find a conflicted working tree finds a clean one, or a clean one
and finds a conflict, and doubts the ticket either way. A ticket that could not
be opened does not swallow the report: the row says what stopped it, in prose
and as `note` under `--json`.

The recipe is the sweep's alone, and the manual owes you what it looks like:

```json
{
  "projects": {
    "ephor": {
      "work": {
        "recipes": [
          {
            "id": "rebase-sweep",
            "description": "resolve the sweep conflict",
            "state": "fix",
            "needs_checkout": false,
            "brief": "A rebase onto main stopped in this checkout. Resolve it."
          }
        ]
      }
    }
  }
}
```

`rebase-sweep` is a **reserved id**: the sweep looks it up by name, and no
matter is its subject — it is about a checkout, and the feed has no row for a
tree. So it is never offered as an action on an item, whatever its `when` says,
and `ephor work offers` names it among the recipes it excluded with that as the
reason. Its `state` has to be one the work root's machine declares, or the
write-up refuses and says so on the row.

Having no matter is also what its `brief_file` may name (§8.3). The sweep reads
the file like every other writer of a brief, but the path renders only from the
names a *checkout* can answer — `{project}`, `{root}`, `{workspace}`,
`{branch}`, `{org}`, `{org_root}` — and one it cannot, a `{title}` where there
is no item, is refused by name. A file it cannot read is the case above: the
conflict is still reported, the reason is on the row, and no ticket is opened
([§FS-005-dispatch.34.3](functional-spec/FS-005-dispatch.md#343-every-writer-of-a-brief-reads-the-file-the-sweep-included)).

**Forty checkouts become one exit code**, and conflict wins, which is the
precedence one rebase already has.

| Exit | Means |
|---|---|
| `0` | every checkout is replayed, level, passed over, or refused — all good ends |
| `1` | a project's review reading could not be had, so it was not swept at all |
| `3` | a checkout conflicted, and the report says what became of its tree |

A refusal is a good end here and only here: uncommitted work is reported and
left alone, and a tree somebody is working in has uncommitted work most of the
time — an hourly unit that went red for that would read failed on every machine
anybody uses, and an exit code that is always `1` says nothing. The refused
checkout is still a row with its reason.

The counts are in the report either way, and under `--json` the reading carries
one row per checkout with `outcome` — `replayed`, `level`, `passed-over`,
`conflicted`, `refused`, or `would-replay` for a run held at the gate — each
nesting that checkout's own `rebase --json` where a replay ran.

**And it runs with nobody watching**: `systemd/ephor-rebase-sweep.{service,timer}`,
hourly ([§10.1](#101-timers)).

#### 8.11.2 Giving back what builds took

Every branch checkout keeps the build output it made. `ephor clean` asks each
project's own **clean verb** of every branch checkout on disk that nobody is
holding, and says what came back ([§FS-017-clean](functional-spec/FS-017-clean.md#fs-017-clean-an-idle-checkout-gives-back-what-its-builds-took-through-the-projects-own-verb)):

```bash
ephor clean                       # every project in the registry: what it would summon where
ephor clean --act                 # run it, and measure each checkout before and after
ephor clean --workspace widget --act --json
```

The verb is the project's, bound the way a check verb is (§4.2.3): `./clean.sh`
at the checkout's root, a manifest's `clean` key, or your
`projects.<id>.clean` — site configuration over manifest over probe, resolved
in each checkout. It runs there as a summons with the branch's `EPHOR_*`
environment; `0` is cleaned, `75` parked, anything else failed. A project that
binds none is **not guessed for**: each of its checkouts is passed over with
"no clean verb declared", and the *cleanable* rung (§7.5) says the same.

The checkouts are the ones the rebase sweep walks (§8.11.1), with the same two
held back: the main branch's checkout, said once per project, and a checkout a
live run holds, passed over with the run named. Without `--act`, at any width,
it lists the command and where it would run and names no bytes. Under `--act`
each row says what was reclaimed, measured on disk without following symbolic
links or counting a hard link twice, and the report ends with the total. A
failed verb is reported and the sweep goes on; the run exits `1` where any verb
failed or any project was not reached, `0` otherwise.

### 8.12 An answer comes back as a proposal

Often the next move on a matter is not a change but a reply. The shipped
`answer` recipe asks for one, and it needs no checkout: the plan is written at
the branch workspace where one resolves and at the forest root where none
does, so a conversation is answerable on a project whose branch is not on this
machine ([§FS-005-dispatch.13](functional-spec/FS-005-dispatch.md#13-a-communication-is-work-too-and-its-answer-comes-back-as-a-proposal)).

The reply is asked for as a file of its own — `{reply}` in a brief expands to
it, `<work root>/runtime/ephor/<plan>.<ticket>.reply.md` — and **nothing posts it**. Each
request owns its file and saved conversation binding; a newer request supersedes
older output even before writing any words. Producers must use `{reply}`. The
run writes it, ephor reads it back, and the thread screen shows it under the
conversation it answers:

```
▍ Ada  2h ago
▍ does the retry window reset between attempts?

▍ proposed reply — not posted
▍ Yes — it resets per attempt; the test in retry_test.rs covers it.
▍ p posts it · e edits it first · /home/you/c/demo/panta/runtime/ephor/…reply.md
```

`e` opens it in `$EDITOR` — what you leave there is what goes out, and leaving
it empty withdraws it. `p` posts it through the same provider a reaction goes
through, and then the card says `posted` and the key stops being offered: the
file is moved aside after its sent confirmation is saved durably. That confirmation
suppresses the draft even when moving its file fails.

A draft answers the thread as recorded at hand-off. Refresh never substitutes a
new target. A newer message, a change to a message the draft saw, or an
accepted send on that thread (your own included) makes an unsent draft stale.
Other threads, reactions and task ticks do not stale it. Old drafts with no
binding stay readable, editable and copyable, but cannot post.

**A stale draft is shown against what moved since it was drafted**
([§FS-005-dispatch.13.2](functional-spec/FS-005-dispatch.md#132-a-stale-draft-is-shown-against-what-moved-since-it-was-drafted)).
Dana asked whether the fence can be done for €100, a run drafted "I accept
€100", and before anyone sent it Dana edited the question to €150. `ephor
thread` says so, and says what you can do about it:

```
── a run drafted this reply, unsent ──
    I accept €100 and can start on Monday.

    Bound thread 0 target: {"issue":7}

    Draft is stale: dana edited [0] after it was drafted

    Since the draft:
      dana edited [0]
        - Can you do the fence for €100?
        + Can you do the fence for €150? (edited: the posts went up)

    Draft it again: `ephor work dispatch --item mail-me:k-B --recipe answer --again`
    Or type your own: `ephor reply mail-me:k-B '<words>'` — the old words stay at …/answer-1.reply.md
```

That review lists every message that arrived after the ones the draft saw, not
only the first; your own among them, as `you wrote [2]`, and a send accepted
here that no refresh has shown yet; every message the draft saw whose words
changed, with its words before and after; and every message it saw that is no
longer shown. A window that slid looks exactly like a deletion, so ephor calls
such a message neither edited nor deleted. While the thread still begins with
what the draft saw, word for word, everything after it has arrived; otherwise
messages are lined up by author and time, in order. Where they cannot be lined
up one to one — a missing time, two messages with one author and time, a
changed order — the review lists nothing and the refusal keeps its sentence:
the bound thread is missing, reordered or ambiguous. The stale reason stays one
line and names the review's most telling entry, adding `(and N more)` where the
review lists more.

There is no override, and the two ways on are yours to take; looking at a stale
draft takes neither:

- **A new draft** is the reopen of a moved matter
  ([§FS-005-dispatch.5](functional-spec/FS-005-dispatch.md#5-an-item-that-moved-reopens-its-work)) under the recipe that laid the draft:
  `ephor work dispatch --item ID --recipe RECIPE --again`, or `n` on the thread
  screen. It is offered while that recipe still applies. Where it does not —
  your own reply means nothing awaits you any more, say — the draft says why no
  new draft is offered instead. The reopened ticket names what moved by author
  and position (`dana edited [0]`) and quotes nobody's words outside the
  dossier, and once it exists the stale draft is superseded.
- **Your own words** are `ephor reply ID 'words'`, against the newest recorded
  sendable thread. On the thread screen `r` opens `$EDITOR` on a scratch file
  of its own; when it closes with words in it the status line asks once,
  naming the thread and the target, and `y` sends them through the same move —
  any other key keeps them unsent, and the next `r` reopens them as they are.
  On a stale draft `e` does what `r` does, starting from the draft's words
  where none are kept, and the draft file stays as it was. `p` on a stale draft
  still refuses with the stale reason.

The `ephor reply` refusal prints the same review and ways on under its reason.
`thread --json` carries the review as the draft's `since`, beside `redraft`
(its `recipe` and `command`) or `redraft_refused`, and a refused
`reply --json` outcome carries the same `since`.
Readers and senders sharing a site must use the same version: older binaries
cannot preserve these binding and recovery guarantees. Workflow hand-offs use
their distinct laid-plan name and a `workflow` suffix for the reply request;
the advertised `{reply}` path is authoritative there too.

Every drafted or typed send first saves its exact prepared words, target and
original source context in the site's `replies/` records. A row lock prevents
overlapping moves. If acknowledgement is lost, a carrier declaring repeat
reconciliation allows `p` or the same typed command to **retry saved send** with
the original target and words, even after new mail, refresh or restart. Editing,
withdrawing or superseding a draft cannot change a pending send. Changed typed
words refuse. An acknowledged intentional repeat is a new send; an unchanged
confirmed descriptor on a reconciling carrier requires refresh first.

Native and nondeclaring carriers hold uncertainty. A carrier's explicit `unknown`
also holds it, even when it declares reconciliation. Check the channel and, if
necessary, resolve its own ledger first. Then record your decision with
`ephor reply ID --resolve sent` or `--resolve not-sent`; the thread screen offers
`S` and `N`. These decisions accept no words and send nothing. `sent` confirms
and suppresses the associated draft; `not-sent` releases the hold for a separate
send subject to the ordinary checks. A local decision does not resolve a gateway
ledger. Saved unresolved rows remain addressable when absent from the cached feed.

A carrier that definitely did not deliver answers `refused` with a note, and the
send ends there rather than waiting. The move fails with *Reply not sent:
`<note>`* (under `--json`, `ok` is false and `says` carries it), the saved send
is recorded as not-sent, and the row reads as it does after `--resolve
not-sent`: the draft is kept, unconfirmed, and nothing advances. Nothing replays
the ended send; your next send, typed or drafted, is a new one under the
ordinary binding and freshness checks. A nonzero exit, a timeout or a malformed
answer is never a refusal, so on a reconciling carrier those still leave the
send pending for retry ([§FS-005-dispatch.13.3](functional-spec/FS-005-dispatch.md#133-a-send-the-carrier-refused-is-ended-not-held)).

`thread`, its JSON and the screen show the saved position/target, stale reason
and review, pending prepared words, unknown note and retry versus resolution choices.
`reply --dry-run` rehearses sending, replay or `--resolve` with the same refusals
and actual target/words, creating no state or lock files and never calling the
carrier's reply method. Checks use recorded conversations; refresh is still the
only way to fetch new messages. Rehearsal cannot promise a future disk write
([§FS-011-command-line.4](functional-spec/FS-011-command-line.md#4-a-conversation-and-the-moves-inside-it)).

`p` appears only where the channel **said** it can carry a reply
([§FS-007-matters.4](functional-spec/FS-007-matters.md#4-a-channel-says-what-it-can-do)) — a
forge declares the `replies` capability and puts a `reply` descriptor on the
threads that take one ([§11.1](#111-a-forge-out-of-process)). Where it does
not, the card is still there and names the file: the proposal is what you copy,
which is the offer narrowing rather than the feature failing.

### 8.13 The operations board

`;` from anywhere in the interface opens the board; `Esc` (or `;` again)
returns exactly where you were, and every screen's footer says so. The
exceptions are the things you are already inside — a prompt, an open action
menu, the thread screen's reaction picker — where `;` is a keystroke meant for
them. It is the answer to "what is ephor doing right now", in one place
([§FS-005-dispatch.15](functional-spec/FS-005-dispatch.md#15-every-operation-is-visible-in-one-place)):

```
 ephor — operations
  beneath the reading
    ⟳ Refreshing graal (3/7)…

  operations
  ▸ ▶ demo · ~/c/demo/you/ABC-42-retry/panta   running · quiet 12m · dashboard (o)
        ⚠ acmeforge-app-101-e48f01f0.answer-2  · Retry window on app 101  [needs-human]  waiting on you
        ⚙ acmeforge-app-101-e48f01f0.fix-gate-1  · Retry window on app 101  [fix]  running
        ‖ acmeforge-app-101-e48f01f0.answer-1  · Retry window on app 101  [fix]  queued
        ✓ 2 finished
    ✋ demo · ~/c/demo/panta   claimed, not scheduled
        ✋ forge-demo-17-4c68d162.fix-1  · Humanize durations  [fix]  claimed by luna — free it: rhei release forge-demo-17-4c68d162.fix-1
```

Within one operation the tickets read in order of urgency: what waits on you
first — it is the one part of the work nobody else will move
([§FS-005-dispatch.9](functional-spec/FS-005-dispatch.md#9-work-that-stops-for-a-person-says-so-where-the-person-is-looking))
— then what a dead run dropped, then what runs, then claims, then the queue.
Each ticket line carries the matter's own title beside the ids, so a row
means something before you open it. And a ticket is a ticket at any depth:
a subtask the runtime split off reads from the plan like its parent —
`widget-42.fix-gate-1.1` is a row of its own when it parks.

**A live row names its run.** A run publishes a descriptor beside its lock, so
the row carries the id it calls itself, `a` puts the runner's own surface on
it, and — where the runner has one — the row shows the command that *stops* it,
in the runner's own words. Shown, never run: a key that stopped a run would be
a channel to the run ephor promised never to hold
([§FS-005-dispatch.20](functional-spec/FS-005-dispatch.md#20-a-run-of-the-runtime-starts-beneath-the-screen-and-is-watched-by-attaching)).
`ephor operations --json` carries the same four facts — `run`, `control_url`,
`attach`, `stop`.

**Watch-only.** The board starts nothing and stops nothing — attaching is
reading, and everything that would change a run belongs to the run itself.
What ephor runs *itself* is started by the menu entry you pressed and merely
shown here ([§8.14](#814-jobs--what-ephor-runs-beneath-the-screen)); jobs list
first, above the runtime's roots, because a job is usually the thing you asked
for a moment ago:

```
  operations
  ▸ ▶ demo · rebase onto master (1582 behind as of Nov 21)   job · e reads it
        ⚙ replaying substratevm-enterprise-gcs onto origin/master
```

**Rows are execution roots, and liveness is the runtime's lock.** The runtime
holds a lock per execution root for exactly as long as a run is live there,
and the OS releases it if the run dies — so the board probes the lock (without
ever waiting on it) instead of guessing from output. A run deep in a long tool
call is legitimately silent: that is the `quiet` badge, never a death notice.
Because the lock is per root and ephor's work root is per branch workspace,
two items in one workspace are one operation, and a ticket in a root a run
already holds reads as **queued**.
A live run that holds no slot, whose runtime says nothing in the root is
ready, and with a ticket waiting at a gate or on a poll whose next attempt is
still ahead, reads `paused` in place of `running`, marked `⏸` in place of `▶`,
with what it waits on and when it next looks, exactly as on the Waiting screen
([§FS-005-dispatch.15](functional-spec/FS-005-dispatch.md#15-every-operation-is-visible-in-one-place)). A poll ticket under it stays `queued`: the
live run reaches it at that next look.

**Claimed is not running.** An `**Assignee:**` on a ticket means somebody took
it and the runtime skips it. With no run live on its root, the board shows it
as *claimed, not scheduled*, with the runner's own release command beside it —
reported, not offered as a key.

**Work parked for you keeps its row.** The usual end of a run that parks a
ticket is the run exiting — nothing else was schedulable — so the lock goes
free and no assignee marks the spot: parking is a transition, not a taking.
The ticket stays on the board all the same, *waiting on you*, until you move
it ([§FS-005-dispatch.9](functional-spec/FS-005-dispatch.md#9-work-that-stops-for-a-person-says-so-where-the-person-is-looking)).
A run that died mid-slot leaves a row too, but not that one: the journal it
left still names the ticket it was holding, and that ticket shows as
**dropped by a run that died** — a parked ticket is a question about the
work, a dropped one is a run that wants starting again, and conflating them
would send you reading a plan when what it needs is a fresh run. What a
dead run held is not trusted
blindly, either — a journal entry no run ever released stops counting the
moment the ticket's own state says it moved on, so a crashed run's ticket
never reads *running* under a run that came later. And a work root whose
`states.yaml` cannot be read is not guessed at: running, claimed, and
dropped still show — the lock, the journal, and the plans carry those on
their own — but nothing there is called queued or finished on the word of a
machine that is not there, and the row says so itself, naming the plans it
happened to: `no states.yaml — nothing judged queued or finished in
widget-42`. That is the root's own machine, and it answers for the plans the
root holds directly. A plan that is a **store of its own** — one the runtime
rendered as a directory, its index in a directory of its own, which is what a
laid workflow lands as (§8.15.1) — is judged by the machine in force *there*,
on this board exactly as in `ephor work run --due`: a task its own machine
parks reads *waiting on you* on both, and neither calls it queued. Where such
a plan keeps no `states.yaml` beside it, the root's machine answers for it as
well — that is the machine the runtime itself resolves it against, and its
`**States:**` line names one the project holds. Only a `states.yaml` that is
there and will not read leaves a plan judged by nothing, and the row's note
names that plan too.

| Key | Does |
|---|---|
| `j` `k` | move between operations (the view follows the selection) |
| `Enter` | the matter's thread — or the plan, where the operation has no matter — or, on a job, its log |
| `e` | read the plan in `$EDITOR`; on a job, its log in `$PAGER` |
| `a` | watch the run on this root by attaching to it (§8.17) |
| `o` | open the run's dashboard, where a live run published one |
| `r` | refresh underneath, exactly as everywhere else |
| `Esc` `;` `q` | back to where you were |

The refresh reports here **additionally** — the header line on whatever screen
you are reading keeps carrying it
([§FS-001-forge-interface.7](functional-spec/FS-001-forge-interface.md#7-a-fetch-runs-beneath-the-reading-never-in-front-of-it)).
With no runtime bound the board is the refresh row, ephor's own jobs, and the
workable rung's sentence, which is the shape most installations see — correct,
not broken. A job needs no runtime: it is ephor running a command.

The board, and every work row in the feed, keeps itself current: between
key reads ephor glances at the plans and run artifacts it already knows by
name (a clock gates the stats, a changed timestamp gates the re-read), so a
ticket the runtime parks for you resurfaces when it parks
([§FS-005-dispatch.15.1](functional-spec/FS-005-dispatch.md#151-the-board-keeps-itself-current))
— no refresh needed, and no forge asked anything. A run *starting* writes no
file that glance would notice — the OS takes its lock and that is the whole
event — so while the board is open the locks are probed too, and a root that
came alive gets its row. Rows arriving above the cursor do not move it: it
stays on the operation it was on, not on the line number that operation had.

**The rows are found by looking, never by remembering.** The board
enumerates the work roots themselves — the configured `work.root`, resolved
at each project's checkout, again in every branch workspace on disk, and
again at its organization's root where the template reaches above the
project (§8.4) — so
a plan written by hand, a project's own planning tickets, and a run somebody
started in another terminal on a root ephor never dispatched into all appear,
judged by the same artifacts as dispatched work
([§FS-005-dispatch.15](functional-spec/FS-005-dispatch.md#15-every-operation-is-visible-in-one-place)).
An operation ephor never dispatched has no matter behind it, so `Enter`
opens its plan — titled in the plan's own words — instead of a thread.
The walk runs when the board is built (opened, or rebuilt because the
glance saw something move), never on the bare 2-second tick, and is bounded
by the registry's own places: between builds the tick stats only what the
last walk found.

### 8.14 Jobs — what ephor runs beneath the screen

Some menu entries need nobody watching. A replay across a poly-repo checkout
weeks behind its base is minutes of output that asks nothing and decides
nothing; handing it the whole interface costs you the watch and then asks for
a keypress to give the screen back. Those entries run as **jobs**
([§FS-005-dispatch.17](functional-spec/FS-005-dispatch.md#17-a-move-that-needs-nobody-runs-beneath-the-screen)).

Press `⤴ rebase onto master` and the menu closes onto the row you were on,
with one line in the status bar:

```
⤴ rebase onto master (1582 behind as of Nov 21, 2025): started · press ; for the board
```

**It is its own process, in its own process group.** Quitting ephor does not
take it down, and neither does closing the terminal — a move that needed
nobody watching does not suddenly need somebody staying. Start one, quit,
come back tomorrow: `ephor job list` still answers.

**Watch it from `;`.** A live job is a row on the operations board with the
last line of its log under it, so *still going* and *stuck* are not the same
word. `e` or `Enter` on the row opens the log in `$PAGER` — with `less` that
is `less +F`, following the job as it writes; `q` stops following, `F`
resumes.

**When it ends, it says so under the row it ran on.** The outcome lands on the
branch row it replayed, or on the row of the matter it was started about —
beside the distance it just changed — rather than in the status bar, which
names no branch and is gone at your next keypress. Where that row is not on
the screen at all — a branch with no item filed under it, or the projects
summary — the project's own row carries it. The line stays until you open that
row (`enter`, `o`, `x`, `w`, `c`) or a later job on the same subject replaces
it, and the job's row leaves the board — an inbox of every finished thing is
the pile the board exists to avoid. What the move changed is picked up with
it: the branch's distance from its base is re-measured, and a conflict handed
over is a ticket that was not there before.

**Afterwards it stays with the item.** The work screen (`w`) lists what ephor
ran there, with what each came to, and `L` reads the newest one's log.
Records are swept a week after they end.

```bash
ephor job list          # what is running, and what recently ran
ephor job list --live   # only what is running now
ephor job list --json   # the same, for a script
ephor job log <id>      # everything one job wrote, in order
```

A job is a directory under `~/.local/state/ephor/jobs/` — `job.json` (what it
is), `log` (what it wrote), `lock`, and `outcome.json` when it ends — and that
is the whole record. A job whose supervisor runs in a window of your own
(§8.16) has no `log`: what its program wrote is on a screen you were watching
and is not duplicated into a file, so its record names the window instead and
`ephor job log` on it says so. **Liveness is the lock**, probed and never waited on,
exactly as it is for a run: a job that died holds no lock and wrote no
outcome, and is reported as *died* rather than as running, because "it
started" is a claim about the past. Jobs are found by listing that directory,
so one started by another ephor — a second terminal, a session that has since
exited — is a row like any other.

**The chain travels with the job.** An entry that needs the branch workspace
runs its `checkout` as the job's first step, and the directory the checkout
was supposed to make is verified rather than trusted: if it did not appear,
the job ends there naming the step, and the action after it never runs.

**Your own entries keep the terminal unless they ask not to** — `lazygit`, an
editor, a pager are legitimate menu entries, and one of those started beneath
the screen is a program nobody can type into. Write `"background": true` on an
action or an offer that needs no reader (§7.2). ephor's own `⤴ rebase` entries
set it themselves. An entry that *is* such a program has a third place to run:
`"window": true` puts it in a window of your own, beside ephor rather than in
its place (§8.16).

### 8.15 Workflows the runtime offers

A recipe is one ticket in your own words. The runtime carries something
larger: **workflows** — parameterized plans that lay down tasks of their own,
under a state machine of their own, with fan-out, review loops and human gates
nobody had to write here. A workflow is an entry in the same action menu as
everything else.

Ask what there is:

```bash
ephor work workflows                    # what the runtime offers here
ephor work workflows changeset-review   # and what that one takes
```

The list is the runtime's, asked at the moment of asking rather than kept as a
copy — for the same reason the roster is (§8.4). With no runtime bound there
are no workflows, said in the *workable* rung's own words.

**An entry makes a workflow an action.** It is the same entry shape actions
and offers already use, with `workflow` where a `command` would be:

```json
{ "id": "review-change", "icon": "⌥", "description": "review this change",
  "workflow": "changeset-review",
  "root": "{root}/panta",
  "when": { "kinds": ["pr"] },
  "requires_checkout": true,
  "inputs": { "change_ref": "{branch}" },
  "hands": ["smart_target"] }
```

Three places it may live, narrow beating broad:

| Where | Who it is for |
|---|---|
| `.ephor.json` beside the workflow itself | travels and versions with the workflow |
| the project's manifest, under `actions` | everyone working on this project |
| `actions` in your `status.json` | you, everywhere |

A workflow the runtime ships ranks with what ephor ships, one the project
keeps with the project's offers, one you keep with your own — the provenance
the menu already orders by. Wherever it lives, the entry may also say
`"branch"`: which branch the work it lays down belongs on, for a matter that
has none of its own (§8.18), and `"root"`: the whole work-root template for
what it lays down. The entry template overrides project, organization and site
placement and is rendered after branch resolution.

Each successful hand-off records its root, checkout and branch. If later work
about the same matter lands elsewhere, listing, status, due sweeps, named and
plain runs, repeat detection, cancellation and proposal lookup continue to
read every committed root. If the ledger cannot be committed, ephor restores
the entire unsaved hand-off batch—including existing plan and bootstrap bytes,
workflow output and carried files—so a fresh process never finds an
unlisted partial hand-off.

**`"autorun": true` makes it work nobody has to be present for** (§8.15.1).

#### 8.15.1 A workflow nobody has to lay down, or start

An entry may say `"autorun": true` beside its `when`, in any of the three
homes, and it means on a workflow what it means on a recipe (§8.3): the
deliberate act moves one step earlier and is made once, when you adopt the
entry
([§FS-005-dispatch.28](functional-spec/FS-005-dispatch.md#28-a-workflow-entry-can-ask-for-the-same-thing-a-recipe-can)).

```json
{ "id": "fix-task", "icon": "⛬", "description": "fix this task end to end",
  "workflow": "supervised-ticket-fix",
  "autorun": true,
  "when": { "kinds": ["task"] },
  "inputs": { "ticket": "{title}" } }
```

`ephor work dispatch` then lays it down about every matter it applies to that
**no recipe covers and that has no work at all**, and `ephor work run --due` —
which the work-sync timer runs — starts what it laid. The selector is the one
every entry has (§8.15), so **finished work never matches** here either: a
merged pull request or a closed issue that Recent still shows for its loose end
(§6.1) is news, and the sweep lays nothing about it — the key is still yours to
press. Both halves are the same
sweep everything else goes through: the ranking orders what is laid (§8.9),
`--limit` bounds it beside the tickets, `--dry-run` says what it would lay and
writes nothing, and an entry that cannot be laid — a required input nobody
answered, a hand a narrowing refuses — is reported as a refusal with nothing
written and the sweep goes on.

**Recipes keep their priority.** A matter a recipe covers gets the ticket it
always got; the entry gets its turn where nothing else applies. So an entry
about issues you opened is preempted by the shipped `implement` recipe (§8.3)
— if the workflow is what you want there, replace that recipe by writing one
under the same id, which is how recipes have always been overridden.

**A matter that already has work is left alone**, `--again` included: a second
plan about one matter is something `ephor work lay` is asked for, never
something a sweep decides. The record of the laying is what says so, and it is
also what the due sweep reads to know which entry asked — a plan you laid by
hand, or one that was simply found in a work root, is still yours to start,
whatever its tasks are called. The `<recipe>-<n>` ticket ids ephor writes into
a matter's own plan say which recipe asked for them; a workflow's own tasks
are named in the runtime's language, where the same spelling says nothing.

Say nothing and nothing changes: the entry is a menu row, laid by you and
started by you.

**A private matter waits for your key, whatever the entry says.** Where the
source that reported a matter is one you listed as private (§4.2), neither half
of the sweep runs on it: `work dispatch` without `--item` reports the matter as
`passed-over` with the `private` hold and lays nothing, and neither `run --due`
nor a plain `run` starts a plan laid about it — each finds whose the plan is in
the item ephor carried beside it (§8.4). The same is true of an autorun recipe. Laying it is
`work lay <entry> --item <id>`, which writes under your private root, and
starting it is `work run --item <id>` or the run key
([§FS-018-private-sources.3](functional-spec/FS-018-private-sources.md#3-only-a-named-move-writes-or-starts-work-on-a-private-matter)).

**Choosing the same workflow action again is not a request for a second
plan.** When that entry's newest ledger record is for the matter as it still
stands and its exact plan is still present, the action refuses before it
answers inputs or asks the runtime to render anything
([§FS-005-dispatch.19](functional-spec/FS-005-dispatch.md#19-a-workflow-the-runtime-offers-is-an-action-and-its-inputs-are-answered-here)):

```text
review-change already laid /work/acme-widget-42-review-change/index.rhei.md for github-prs:acme/widget#42; start that work with `ephor work run --item github-prs:acme/widget#42` (use `ephor work lay review-change --item github-prs:acme/widget#42` to lay another plan)
```

The entry id is the identity: another entry may name the same runtime
workflow without being a repeat. A matter that moved since the newest matching
record, or a record whose plan can no longer be found, follows the ordinary
laying path. `ephor work run --item <id>` is the supported way to start all
work already laid for the matter; `ephor work lay <entry> --item <id>` is the
explicit request for another plan.

**Answering the inputs.** Six steps, each displacing the ones after it:

1. what you answered explicitly for this laying alone — `--set <input>=<value>`,
   or the line you typed in the interface;
2. what the repeatable `--values <file>` options say, merged left to right;
3. what the entry's `inputs` says;
4. ephor's answer for an input that names who does the work;
5. the workflow's own default;
6. nobody — a required input still unanswered, which is asked for rather than
   written with a hole in it.

Each `--values` file is a YAML or JSON mapping, read relative to the directory
where the command was invoked. Later files replace earlier values for the same
input; explicit `--set` answers replace all file values. Lists, records, numbers,
and flags keep their types, and a value for an execution-target input still goes
through the roster and permitted-hand policy. The answer listing calls these
answers **a values file**, so the human and JSON accounts distinguish them from
explicit answers (`you`). A missing, unreadable, malformed, non-mapping, or
runtime-rejected values input is refused before any workflow workspace is made.

A string is rendered with the matter's own fields, exactly as a brief is
(§8.3), plus `{dossier}` and `{item}` — the paths of two files ephor writes
beside the plan, one the dossier as prose and one the identifiers as JSON, for
a workflow whose first task wants to read them. Anything that is not a string
is passed on as it stands, so an input wanting a number, a flag or a list gets
one; strings nested inside a list or a record are rendered too.

**Who does it is your answer, not the workflow's.** Most of a workflow's
inputs are its agents, each defaulted to whatever model its author happened to
be running. An input the workflow declares an execution target for — or one
your entry lists under `hands` — resolves through the seven steps of §8.4
instead, so `work.hands`, your pick at the moment of asking and
`work.permitted_hands` all mean here what they mean everywhere. Configuration
names a hand by its roster id, as `<hand>` or `<hand>:<effort>`:
`"inputs": { "review_targets": ["luna", "sol"] }` is two hands, resolved and
rendered into whatever the runtime spells them as. A
hand a narrowing does not permit is refused with that reason — the workflow's
own default included, since a default is a naming.

For a particular model, declare a model profile with an agent carrier in the
runtime's `models` settings registry, then use the profile's roster id in the
input. With the shipped binding, that registry is normally in
`~/.config/rhei/settings.json`. A raw runtime selector or an `{agent, model}`
object in a hand input is refused with the input's name and this recovery.
This applies to `--set`, `--values`, and the entry's literal `inputs` alike;
the configuration pins elsewhere that accept an explicit object still do
([§FS-005-dispatch.19](functional-spec/FS-005-dispatch.md#19-a-workflow-the-runtime-offers-is-an-action-and-its-inputs-are-answered-here)).

An accepted agent-only pick such as `--hand codex:xhigh` supplies no
model-carrying selector. Where a target answer stays at the workflow default,
the human account names that input, its unchanged value and its source, and
explains why. An explicit answer from you, a values file or the entry keeps
its precedence and is reported with that source instead. Choose a model-carrying
profile with `--hand` to supply a target, or answer the input explicitly with
roster ids using `--set` or `--values`. Listing the input under entry `hands`
does not give an agent-only pick a model
([§FS-005-dispatch.14](functional-spec/FS-005-dispatch.md#14-who-does-the-work-is-chosen-and-defaulted-per-project)).

**Laying one down.**

```bash
ephor work lay review-change --item github-prs:acme/widget#42 --dry-run
ephor work lay review-change --item github-prs:acme/widget#42
ephor work lay venue-intake --item … --set conference='ECOOP 2027'
ephor work lay review-change --item github-prs:acme/widget#42 \
  --values .values-project.yaml --values .values-local.json
```

`--dry-run` prints what would answer every input and where each answer came
from, plus the runtime's own account of what it would render, and writes no
plan. Without it, what lands is a **plan of its own beside the matter's** —
`<matter>-<entry>` in the same work root, never a ticket inside the matter's
own plan. Which means the operations board (`;`) finds it by looking like
every other plan there, and a workflow and a ticket about one change queue
behind the root's one run rather than editing the same tree at once.

Laying one down writes files and nothing else. Running it is the move after,
from the board, with `R` on the item's work screen, or with
`ephor work run --item <id>` — which starts it whether or not the entry said
`autorun`, because silence about autorun means the reader starts it and this is
the reader
([§FS-005-dispatch.30](functional-spec/FS-005-dispatch.md#30-a-run-asked-for-by-name-reaches-the-whole-of-that-matters-work)).
An explicit second laying of the same entry is
`<matter>-<entry>-2`: two runs of one workflow about one item are two records,
not a correction of the first.

**Answering the inputs on screen.** In the interface, a workflow entry is an
ordinary row in the action menu, and choosing it opens **one screen with every
input on it** — not only the ones nobody answered. Each row carries the answer
the five steps reached and where it came from (`← the entry`, `← the hand`,
`← the workflow`, `← you`), so what you are about to get is in front of you
before anything is written:

| Key | Does |
|---|---|
| `j` / `k` | move between the inputs; the last row lays it down |
| `G` | to that row |
| `Enter` | answer the row: a set to pick from, or a line to type |
| `Space` | on an input wanting several, take one — the order you take them in is the order they are written |
| `→` | into the efforts column of the hand under the cursor |
| `e` | everything resolved, in a file, in `$EDITOR` |
| `p` | what the runtime says it would write, before it writes it |
| `Esc` | close what is open; on the screen itself, leave without laying anything down |

Where the values an input can take are known, the row is **chosen** from them
rather than typed: a `true/false` input has two, an input naming who does the
work has your roster — already narrowed, already saying who is unavailable and
why — and an input whose own check is a plain set of words (`^(none|branch|
worktree|fork)$`) has those words. An input wanting several hands is answered
with several. Everything else is one line typed on its row, starting from
whatever is already in it. What no row can carry — a record, or a list of them
— is `e`, which is the same file `$EDITOR` opened before: everything ephor
resolved, each unanswered input named with what it wants. Leave that file
alone and nothing changes.

A required input nobody has answered is marked `!`, and the last row says it
cannot go until something answers it. Nothing is written until you press Enter
on that row.

### 8.16 A window of your own

ephor has one terminal and is sitting in it. Handing it over works everywhere
and stays the floor. But if you are inside a multiplexer, or in a terminal that
opens windows on request, there is a better move: the program in a window of
its own, ephor still on screen, and *open* from then on meaning **bring that
window forward**
([§FS-005-dispatch.22](functional-spec/FS-005-dispatch.md#22-a-window-of-the-readers-own-where-one-is-bound)).

The window is a **seam**, with the anatomy every seam has: two commands, one
that opens a window running a given command and prints a handle for the window
it made, one that brings a handle forward. Which one fills it is `window` under
`defaults` in `status.json`:

```jsonc
{
  "defaults": {
    "window": "tmux"        // or "wezterm", or "kitty"
  }
}
```

```jsonc
{
  "defaults": {
    "window": {             // or a pair of your own — anything that can do the two verbs
      "open":  "my-terminal --new-window --title {title} -- {command}",
      "focus": "my-terminal --raise {handle}"
    }
  }
}
```

`{title}` and `{command}` are filled in the open template, `{handle}` in the
focus one, each quoted as one shell word; every other brace is left alone, so a
product's own format language survives. A template that has no `{title}` in it
is fine — one of the three shipped bindings has no title option on its spawn,
and the window it opens is named by whatever runs in it — but an `open` with no
`{command}`, or a `focus` with no `{handle}`, is refused where it is written.
`open` must print the handle on standard output and exit **when the window
exists**, not when the program in it ends. A binding that opens the window and
prints nothing is not a failure: the program is running in it, and what ephor
cannot then do is bring it forward.

**Unset, ephor recognizes where it is running.** Each of the three shipped
bindings sets a variable for exactly this purpose (`$TMUX`, `$WEZTERM_PANE`,
`$KITTY_WINDOW_ID`), and ephor reads it — it never spawns one of them to find
out. Over SSH, tmux remains eligible while automatic WezTerm and kitty
recognition is suppressed, even with a forwarded display; the terminal-floor
line says why. Outside SSH the existing tmux, WezTerm, kitty order remains.
Display variables alone never select a window. An explicit `window` binding
always wins, so deliberate GUI forwarding is configured rather than inferred
(§4.5). Where nothing is bound and nothing is recognized there is no window,
and the terminal is handed over as it always was, with the outcome line saying
so.

**An entry may ask for a window.** Write `"window": true` on an action or an
offer whose program is something you type into — an editor, a pager, a coding
agent's own session (§7.2). It then runs as a job whose supervisor lives inside
that window: it holds a lock like any job (§8.14), its record keeps the
handle, and the window is its inspection where a log would have been, because
what it writes is on that screen and nowhere else. Such a job has **no log** —
`ephor job log` on one says where the program went rather than answering with an
empty file, and `outcome.json` still says how it ended. That is what makes an agent
started from the menu a row that says *running* and opens to the agent, rather
than a program ephor handed the terminal to and forgot.

**ephor never closes a window and never ends what is in it.** It opens one and
brings one forward. A window you closed is a job that ended, and the lock says
so without being asked.

### 8.17 What is already going, where it could be started again

The menu says what can be done about a row; the board says what is being done.
Kept apart they forget each other — you open the menu on an item whose rebase
is already replaying, press it, and either get refused by a lock or start a
second one. So **every entry that has work going about its subject is marked
running, and set apart**
([§FS-005-dispatch.21](functional-spec/FS-005-dispatch.md#21-what-is-already-going-is-shown-where-it-could-be-started-again)):

```
 actions — Widen the retry window
  running
 1   ▶ ⚙  fix the red gate       12m · acmeforge-app-101-e48f01f0.fix-gate-1 [fix]
 2   ⤴  rebase onto master (3 behind as of Jul 28)
 3   ✎  leave a note about it
```

The running rows stand first, under a line that says so, a step further in, in
one colour used for nothing else on that screen. Each says how long it has been
going and what it is at right now — the job's own last line, the ticket a run
holds and the state it is in, *waiting on you* where the ticket it opened is
parked, *queued* where the root's run will reach it.

**What counts as going is found by looking.** A command entry is running where
a job started from that entry, about this subject, still holds its lock — which
is why a job records which entry it came from and, on a branch row, which
branch — and the row that would make a branch workspace is running while the
job whose first step is making it is. An entry that hands work over is running
where the ticket it would open is open and its root is live, and where the
ticket it opened is parked, whether or not a run still holds the root: a
question standing on this subject is open work about it. An entry whose program
runs in a window is running while that window holds it. Nothing is remembered
from the keypress: a second ephor sees the same rows, and a job that died is not
running whatever started it.

**Pressing a running entry opens it; it never starts it again.** `Enter` (or
`l`) on such a row goes to the thing that is running — a job's log, followed as
it writes; a run of the runtime, attached; a program in its own window, brought
forward — and the footer says *open* rather than *run*. A second copy is not
what you meant, and where you do mean it the command line starts it and the
refusal is the lock's own sentence.

**Both surfaces say it.** `ephor actions [--json]` carries the same mark with
the same facts — what is running, since when, what it is at, and **the way in**:
a job's log path, a run's id with the runner's own attach command and its
control address, a window's handle. And `ephor actions open <id>` is that key as
a command:

```bash
ephor actions open rebase --item "$id"    # follows the job's log
ephor actions open fix-gate --item "$id"  # attaches to the run holding it
ephor actions open edit --item "$id"      # brings its window forward
```

It starts nothing. Where the entry has nothing going it refuses by name and
tells you which command would start it. And it opens **by the same binding the
key uses** (§8.16): with a window bound, `ephor actions open` and
`ephor operations attach` put the surface in a window of your own exactly as `a`
on the board does; with none, they take the terminal you typed them in. A job's
log is the exception — that is text this command prints.

**Watching a run is attaching to it.** A run of the runtime starts detached —
`R` on the work screen, and `ephor work run`, both print one line saying the run
began and what it is called — and what watches it afterwards is the runner's own
surface, opened on the run
([§FS-005-dispatch.20](functional-spec/FS-005-dispatch.md#20-a-run-of-the-runtime-starts-beneath-the-screen-and-is-watched-by-attaching)).
Leaving that surface **detaches and never stops the run**: the reflex that ends
a foreground command must not end a run another screen may also be watching.
Stopping stays out of the screen — the row carries the runner's own stop
command, shown and never run. Where the runner has no detached shape, the run is
watched as it always was, the terminal handed over, and the line says so.

### 8.18 A branch for work about an item that has none

An issue has no branch. On a project whose checkouts are one per branch, that
leaves work about the issue with nowhere to be done — the project root is the
directory those workspaces sit in, not a checkout of anything — so an entry
that *hands work over* can say which branch its work belongs on
([§FS-005-dispatch.25](functional-spec/FS-005-dispatch.md#25-work-about-a-matter-with-no-branch-can-mint-the-branch-it-needs)):

```jsonc
// beside a workflow, in the workflow's own directory
{ "id": "fix-issue", "description": "fix the issue",
  "when": { "kinds": ["issue"] },
  "branch": "fix/issue-{number}",
  "inputs": { "ticket": "{repo}#{number}" } }
```

The key is `branch`, and it is read on every entry that hands work over: a
configured action carrying `agent` or `workflow` (§7.2), a project's own offer
naming a workflow (§4.2.1), the entry beside a workflow (§8.15), and a recipe
(§8.3). It is refused on an entry that runs a command here — such an entry runs
in the workspace the project already has and says what it needs of one with
`requires_checkout`.

**What it may say.** The same fields a brief takes (§8.2) — `{number}`,
`{repo}`, `{kind}`, `{title}`, `{ticket}`, `{id_slug}`, … — and never `{branch}`,
`{workspace}` or `{reply}`, which are what it produces, nor `{soft_deadline}`
or `{hard_deadline}`, which you may move while the work is open (§8.3). A
template that will not do is refused by name rather than rendered into a
directory nobody meant, and the refusal says which of the four things is wrong
with it: it names one of those five; it names something that is no field of an item at all, and the
refusal lists the ones it may name; it names a field *this* item has not got,
so every item missing it would land on one shared branch; or what it renders is
not a name git will take as a branch. That last one is answered here rather
than left to the checkout — git's own refusal comes from inside the making, by
which time the directories leading to the workspace are already there.

**One of those fields serves every matter: `{id_slug}`.** Most of that
vocabulary is the forge's. A `{number}` and a `{repo}` belong to a matter a
forge filed, and a project's own task has neither — and every field a task does
carry, `{project}` and `{source}` and `{kind}` and `{state}`, is the same for
every task of the project, so a template built from those would put all of them
on one shared branch. `{id_slug}` is the matter's own id reduced to a name git
will take: lowercased over its ASCII alphanumerics with every other run
collapsed to a single `-`, and an eight-digit digest of the whole id on the end.
So a recipe over a project's own tasks (§4.3) gives each one the checkout its
work needs:

```jsonc
{ "id": "task-work", "description": "work a task in its own checkout",
  "when": { "sources": ["rhei"] },
  "needs_checkout": true,
  "branch": "task/{id_slug}",
  "brief": "Work {title}." }
```

```console
$ ephor work dispatch --project proj --dry-run
would open Widen the retry window
  task-work → …/proj/task/rhei-window-1-d8a9c768/panta/rhei-window-1-d8a9c768.rhei.md#task-work-1
would open Shorten the reset
  task-work → …/proj/task/rhei-window-2-dba9cc21/panta/rhei-window-2-dba9cc21.rhei.md#task-work-1
note: task/rhei-window-1-d8a9c768 is not checked out — the dispatch would make …/proj/task/rhei-window-1-d8a9c768 first.
note: task/rhei-window-2-dba9cc21 is not checked out — the dispatch would make …/proj/task/rhei-window-2-dba9cc21 first.

2 ticket(s) would be opened
```

**The digest is on the end because rendering is the resolution.** Nothing is
written down, so each matter's branch is decided from that matter's id and from
nothing else — and two ids that read down to one slug would therefore land in
one workspace, two unrelated matters in one tree. A digest that appeared only on
a collision would be worse than none, because a second matter arriving later
would silently change what the first already resolves to. So a task `retry-1` in
a plan called `window` and a task `1` in a plan called `window-retry` mint
`task/rhei-window-retry-1-17bbeb3b` and `task/rhei-window-retry-1-5ff4987f` —
two names you must look twice at, and two trees.

**The matter's plan file is named from the same field.** A plan file's stem
*is* what `{id_slug}` renders, held additionally to the one rule the runtime has
for a file stem: it must begin with an ASCII letter, and where the field's value
does not, the stem carries `item-` in front of it. Nothing else about it moves,
so `rhei:window.1` has its work in `rhei-window-1-d8a9c768.rhei.md` above. One
reduction, one digest, two grammars — and for the same reason as the branch: two
matters whose ids read alike are two plans rather than two matters' tickets in
one file.

**A plan named before the digest is carried over**, the first time after the
upgrade that ephor writes in that root — a `work dispatch`, a `work lay`, or a
sweep starting a run. A command that only reads moves nothing, and neither does
a `--dry-run` or a sweep the `--act` gate is holding: reading answers from
ephor's record, which says where the plan is today. The plan file, the results
and the artifacts named after its old stem, and ephor's own record of the name,
all move together, and what moved is said on the command's output and in
`--json` — so a path you had written down is a path ephor tells you about. A
root a run is holding is left alone and carried over the next such command with
no run in it. A workflow already laid keeps the name it was recorded under:
nothing recomputes a laid plan's name, so moving it would only break the one
path its reader has.

A dry run over a root that has not been carried over yet still tells you the
truth: it reads the plan ephor's record names, says the move it is reporting
across, and promises the ticket the real dispatch will in fact write. Three
shapes it will not resolve for you, because each is two records of work only
you can separate: one matter holding a plan at the digested name *and* at a
pre-digest name, which only a mixed pair of binaries can produce; one plan
file that two matters are both recorded at, which is what the naming this digest
fixes left wherever it fired; and a carry-over that would have to write over a
file already at the new name, because a rename never destroys what is there.
That last one is what you meet after separating the first: keeping one of two
plan files leaves the results and the artifacts of both stems beside it, and
those are held and named the same way rather than lost on the next write verb.
Each is named in full — the matters and the files — nothing about them is
moved, and every other project is carried over and handed its work as usual.

Because every matter has an id, a template naming `{id_slug}` is **never
withheld** for want of the field, and what it renders is always a name git will
take; the refusals above can still fire on the rest of the template. Which also
means a recipe naming it serves *every* matter its selector admits, where a
`{number}` template would have been quietly withheld — so keep `sources` and
`kinds` as narrow as the work is. And **prefer `{number}` where the matter has
one**: `fix/issue-95` is a name a person reads and
`acmeforge-acme-widget-95-4ef7cc9e` is one they tolerate. `{id_slug}` is for the
matter that has nothing else. No shipped recipe names it: `implement` keeps
`fix/issue-{number}`, because a store yields one matter per open task in every
plan it holds and a default here would grow a forest with the store rather than
with the work.

**And the minting stops at one generation.** The workspace a mint makes gets a
task store of its own and the dispatch writes its plan inside it, so a recipe
over this source would otherwise be offered its own plan back on the next
refresh and mint again. It is not: a plan ephor caused to exist is no task of
the project ([§4.2.5](#425-the-projects-own-tasks)). You get the one tree per
task you asked for and no generation after it.

**The item's own branch always wins.** A pull request keeps the branch the
forge recorded and an item the registry matched keeps the branch it matched;
the template applies only where the item has no branch at all. Rendering it
*is* the resolution — nothing is written down — so a second dispatch about the
same item renders the same name and lands in the same workspace, and one that
is already on disk is worked in as it stands.

**Saying it means the work needs the checkout**, and ephor makes it: the same
operation `ephor checkout` is (§7.1), with the same directory template, the
same trees grown from the project's main branch, and the same task store —
**including the project's own `checkout` command where one is bound** (§7.2),
which for an item with no branch is the only path there is, since there is no
workspace to offer the checkout on until a branch is named. A workspace that
command did not make is refused in its own terms, with nothing dispatched behind
it. The
workspace is made **after every refusal and before anything is written** — the
hand chosen, the machine vetted, the inputs answered — and **never on
`--dry-run`**. The machine vetted is the one the work root declares where there
is one, and the one ephor would install where the workspace is not there yet: a
directory that does not exist declares nothing, and making it in order to read
its machine back is the leaving-behind this rule is about. A dry run makes
nothing at all and says the branch, the directory and the plan path instead:

```console
$ ephor work lay fix-issue --item acmeforge:acme/widget#95 --dry-run --json
{
  "plan": "…/widget/fix/issue-95/panta/acmeforge-acme-widget-95-fix-issue",
  "report": "would check out fix/issue-95 at …/widget/fix/issue-95 first, …"
}
```

Where the project bound a `checkout` command, the dispatch's own note names it as
what would make the workspace, so a dry run does not imply ephor's git where
somebody else's slice is what is coming:

```console
$ ephor work dispatch --item acmeforge:acme/widget#95 --dry-run
note: fix/issue-95 is not checked out — the dispatch would make
      …/widget/fix/issue-95 first, with widget's own checkout command
      (`/w/site-checkout.sh`).
```

Nothing is written to the registry and nothing is pushed: the workspace is
found on disk like every other, and publishing the branch is the work's move.
A project with no `branch_root_template` is refused by name — nothing is minted
into a root that is itself the checkout.

**Without a template, checkout-needing work about an item with no branch is
refused.** `needs_checkout` / `requires_checkout` work on such an item used to
be written at the project root; it now refuses on the command line, naming
`branch` as the way out, which is what the menu has always done. Everything
with a branch of its own, and every project keeping one checkout at its root,
is placed exactly as before.

### 8.19 What a provider has left, and which alternate gets the ticket

A list of alternates (§8.4) is only worth writing if something can say the first
of them cannot be had right now. That something is a quota, and a quota is the
provider's fact rather than ephor's: ephor consumes a **report** about capacity
and never derives one
([§FS-005-dispatch.29](functional-spec/FS-005-dispatch.md#29-headroom-is-reported-to-ephor-and-vetoes-a-member-it-never-reorders)).

**The unit is a pool, and a pool is who serves the model** — a hand's provider
where the roster gives it one, and its agent id where it does not. Two hands
served by one provider spend one allowance whichever of them is asked, so
evidence about either is evidence about both. `ephor caps` prints the pools
under the roster, and `ephor caps --json` carries them as `pools`.

**Two channels report, and one costs nothing.**

The **ledger** needs no configuration. The one authoritative thing a provider
says about its own window is a refusal, and a refusal names the instant it
lifts; it arrives as a start that failed, which ephor already records in the
runner's own words. Where those words carry an instant ephor can read, that
start becomes a refusal on the hand's pool, held until the instant and cleared
by any observed success on the pool. Where they do not, **nothing about a pool
is claimed** and the failure stays what it was — that root's own doubling
back-off (§8.4). A failure ephor cannot date is not a window it may guess at.

The **bound verb** is richer and optional. `work.headroom` names one command
per pool:

```jsonc
{
  "work": {
    "headroom": {
      "north": "~/.config/ephor/headroom-north.sh",
      "south": "~/.config/ephor/headroom-south.sh"
    },
    "headroom_floor": 0
  }
}
```

It is summoned like every other command this interface names (§4.4): the
`EPHOR_*` environment in, the exit code and the file `$EPHOR_ANSWER` names out.
Its payload rides `data`, and never standard output:

```json
{ "v": 1,
  "data": { "windows": [
    { "name": "session", "remaining": 0.12, "resets_at": "2026-09-05T18:30:00Z" },
    { "name": "weekly",  "remaining": null, "resets_at": "2026-09-08T00:00:00Z" } ] } }
```

Probing is fetching, so it runs under `ephor refresh` on the same freshness
discipline as every other source, and never in front of a dispatch. Two worked
examples ship beside ephor rather than inside it, because how a vendor is asked
is volatile and ephor's release cycle is the wrong place for it to go stale:
`config/headroom.example.sh` for a subscription credential that publishes no
number, and `config/headroom-metered.example.sh` for one with a quota endpoint.

**A number nobody reported is unknown, and unknown is never zero.** A window
with no `remaining` is unknown; a pool with no readable window is unknown. This
is the load-bearing rule, because absent is the *ordinary* case: a credential
signed in through a vendor's own sign-in shows its usage to a person and
publishes no number a program may ask for, so a rule that read silence as
exhaustion would veto every pool on the machine and stop the loop it exists to
keep moving. Say `null` when you do not know.

**A pool's effective remaining is the least of its known windows.** An unknown
window is simply not among them, so one unreadable window never lowers a pool
another window reported healthy.

**The rule: known spent is passed over, and everything else keeps its place.** A
member is passed over exactly when its pool is known spent — an unexpired
refusal, or an effective remaining at or under `work.headroom_floor`, which is
`0` unless you name another. Survivors keep the order you wrote. Nothing is
sorted and no two members' numbers are ever compared: headroom **vetoes, and it
never reorders**
([§DA-009-headroom-vetoes](decisions/architectural/DA-009-headroom-vetoes.md#da-009-headroom-vetoes-headroom-is-a-report-ephor-is-given-and-it-vetoes-a-member-rather-than-ranking-the-list)),
because your order is a judgment about which hand is right for the work and a
rule that re-ranked it would be overruling the only judgment in it. Where
*every* member is vetoed the first still gets the ticket, carrying a note that
names the earliest instant any of their pools resets: a ticket that waits is
work you can see and start by hand, and work that silently never dispatched is
neither. The fallback lives inside the list — no later step of the seven is
consulted because a member turned out to be unreachable.

**Absence degrades to unknown, out loud.** A pool with no verb bound, a verb
that exits non-zero, output that will not parse, and an answer holding no
readable window are all unknown, with the reason shown beside the pool. None of
them is an error that stops a dispatch, and none is silent.

**A workflow that needs two pools at once is held.** A workflow's targets are
answered one at a time, so a cross-family discussion whose moderator is bought
against one provider and whose second voice is bought against another needs
**both** windows open to reach its end. No ordered list can say that, because a
list has a survivor and this work has none. So after the veto above has chosen
among whatever alternates each target named, ephor asks one further question
about the *work*: are all of the pools it resolved to available at once. Where
one of them is not, nothing is written at all — no plan, no record of one, no
claim on the matter — and the matter stays in the feed for a machine that has
what it needs
([§FS-005-dispatch.33](functional-spec/FS-005-dispatch.md#33-work-that-needs-several-pools-at-once-is-admitted-whole)).

The requirement is **derived**, not declared: it is the set of pools of the
hands ephor itself resolved for the work, so there is no key to write and
answering a target with a hand on another provider changes what the work needs
along with it. One clause is rendered once and each surface puts its own verb in
front of it:

```text
lay     ↷ acmeforge:acme/widget#42: 'two-family-review' needs the north and
          south pools at once; north is spent until 2026-09-05T18:30:00Z.
          Nothing was laid, and the matter is still anybody's.
menu    ⛬ two-family-review   blocked: needs the north and south pools at once;
          north is spent until 2026-09-05T18:30:00Z
start   ↷ /w/panta passed over: the plan 'two-family-review' laid needs the
          north and south pools at once; north is spent until
          2026-09-05T18:30:00Z. The plan stays where it is.
```

Four bounds on it, and they matter more than the rule:

- **A set of one is never held.** Work whose hands all land on one pool is the
  case the veto above already answers, and it keeps that answer entirely —
  including where every alternate is spent, which still writes the ticket and
  waits.
- **Unknown still holds nothing.** A pool nobody reported a number for holds no
  work at all, for the same reason it vetoes no member: absent is the ordinary
  case, and a rule that read silence as exhaustion would hold every
  cross-family workflow on the machine.
- **A run you ask for by name is warned, never held.** `ephor work run --item`
  prints the clause as a note and starts: the plan is in front of you and
  already laid. Only the unattended `--due` sweep is held.
- **There is no flag that overrides it.** The escape is to answer a target with
  a hand this site can have — `--set moderator=south-fast`, or an entry that
  names one — because the requirement follows the targets.

**A single-family site holds such work for good, and says so differently.** A
required target that resolves to no hand here at all has no window to wait for,
so the work parks until somebody answers it with a hand this machine has. Tell
that line from the spent one by what it names: the spent clause names a pool
and the instant it lifts, and this one names the *target* and says *nothing
here reaches* it, with no instant in it at all.

```text
↷ acmeforge:acme/widget#42: the hand pinned on 'two-family-review' names
  'east-fast', which is not a hand here (the roster has: south-fast, …);
  nothing here reaches 'east-fast', so work that needs it cannot be done here
  at all — answer that target with a hand this site has
```

**The choice is recorded where the work is.** Selection runs at every write
ephor makes — a dispatch and a laying — and the member it chose, with whatever
the choosing had to say, is written onto the ticket in ephor's own words beside
the dossier, rather than as a field of the runtime's plan language:

```markdown
**Who this went to.** 'south-fast' takes this, and it is not the first hand
named here. 'north-fast' was passed over: north reports 0 of its window left,
which lifts at 2026-09-05T18:30:00Z.
```

Mid-plan exhaustion needs nobody steering: the spawn fails carrying the instant,
the sweep that reads the failure writes the ledger, and the next write ephor
makes reads it and answers afresh. What is already pinned on a step is never
silently replayed onto it — a hand changing under you while you are still
reading the plan would be worse than a hand that waited — so where ephor answers
a pin again, you see it as a plan edit.

**What is reported grows by addition.** `ephor status` and `ephor capabilities`
gain a line per pool, and `ephor caps --json` gains the matching `pools` array.
Nothing already printed changes. The spawn count beside a pool is shown and is
never read into the rule: counting one's own spawns is deriving a quota under
another name, and it is wrong the first moment anything else spends from the
same credential.

### 8.20 Writing work ephor can read — `ephor guide`

Whoever writes a workflow, and an agent about to stop at a gate, needs to know
what ephor will show and what it expects back. A document answers for the
version it was written against; the binary on the machine is the version that
will read the work, so the explanation is a command
([§FS-020-guide](functional-spec/FS-020-guide.md#fs-020-guide-how-work-gets-into-the-shapes-ephor-reads-is-asked-of-the-ephor-that-will-read-it)):

```bash
ephor guide                # the topics
ephor guide gate           # how a workflow prepares the question its gate asks
ephor guide matter         # what makes a matter new, and how a workflow becomes its proposal
ephor guide monitors       # how a repository makes its numbers watchable
ephor guide gate --json    # the same, with the runtime's own request and answer schemas
```

`gate` is written in the bound runtime's plan language, with every command
spelled with the runner your site binds: the `gate:` block on a gating state,
the file it shows, the questions — written by the state before the gate as a
request, or declared once in the machine — in their four kinds, the routes
that turn answers into the destination, where the answer is recorded, and how
the next state reads it. It ends with one complete worked example and the
commands that check it: the runtime's own validation, brief and dry run, then
`ephor work review --json` and `ephor work gate answer --dry-run`
([§FS-020-guide.2](functional-spec/FS-020-guide.md#2-gate-how-a-workflow-prepares-the-question-its-gate-asks)).

`matter` is ephor's own: new and held, what processed means, and that a
workflow becomes the proposal for a kind of matter by an entry naming it whose
selector accepts the matter, first in menu order
([§FS-020-guide.3](functional-spec/FS-020-guide.md#3-matter-what-makes-a-matter-new-and-how-a-workflow-becomes-its-proposal)).
It also says how a source states a matter's deadlines — the keys
`soft_deadline` and `hard_deadline`, and the two ways a time is written — for
the reader asked to make a forge, a task store or a status command report one
(§15.2).

`monitors` is ephor's own too, for the reader asked to add a number to a
repository's watch: the four kinds, conditions and `warn` and who decides
health, the command and file bindings with their exit codes and environment,
the answer and one sample's fields, when a read is stale, `every` and `at`,
and that a monitor command never runs `ephor refresh`. It ends with one
complete worked example, a `scripts/kpis.sh` answering three monitors and
the `ephor.json` that declares them, which ephor's own tests copy out of the
text, validate and run, and then the commands that check the result and what
each one checks: `ephor validate --manifest` the shape alone, a refresh the
rest. It carries no schemas: they are `ephor schema manifest` and
`ephor schema answer`
([§FS-020-guide.6](functional-spec/FS-020-guide.md#6-monitors-how-a-repository-makes-its-numbers-watchable), §14).

Under `--json`, `gate` carries the request and answer schemas the bound
runtime prints when the command runs; ephor keeps no copy. With no runtime
bound, or one that prepares no gate briefs, there are none, and the view
carries the sentence why instead — the text form prints it after the prose
([§FS-020-guide.4](functional-spec/FS-020-guide.md#4---json-the-topics-the-text-and-the-runtimes-own-schemas)). The guide reads no forge and writes nothing, and it
answers even where no site configuration exists yet.

---

## 9. Burn — what this machine is spending

Everything ephor watches costs tokens. The agent command-line tools already
write down every one of them, and the runtime already meters its own runs, so
the fact is on disk in two places — and until now it was reachable from
neither ([§FS-013-burn](functional-spec/FS-013-burn.md#fs-013-burn-what-this-machine-spends-on-agents-is-a-reading-like-any-other)).

`$` from anywhere in the interface opens the burn page; `Esc` (or `$` again)
returns exactly where you were, the same way the operations board does
([§8.13](#813-the-operations-board)). `ephor burn` is the same reading on the
command line.

```
 ephor — burn
  burn   window 1h  ·  by project  ·  machine lens
    now  41.0k/min    ▂▃▂▅▇▆▅▃▂▁▂▃▅▆▇█▆▅   5-min spans over the window
      claude-opus-5          ephor              38.0k/min   live
      gpt-5.6-luna           tool-reports        3.1k/min   live · sub-agent

  project                              in       out   cache-r   cache-w  cost
    ephor                           412.0k     88.0k     31.2M      1.1M  $4.12
    grund                           102.0k     31.0k      8.4M    306.0k  unpriced
    other                            44.0k      9.0k      2.1M    102.0k  unpriced
  total                             558.0k    128.0k     41.7M      1.5M  $4.12

    what this machine burned, from the agent tools' own logs — B for what the runtime metered
```

### 9.1 Two lenses, and they are never added together

The two records answer two different questions and overlap in a way nothing
can subtract exactly, so ephor keeps them apart and says which one you are
looking at ([§FS-013-burn.1](functional-spec/FS-013-burn.md#1-two-lenses-and-they-are-never-added-together)).

**The machine lens** is what this machine burned, read from the agent tools'
own transcripts. It is the ground truth for a total: it covers your own
interactive sessions and runs the runtime started alike, because the runtime
shells out to the same tools. It answers `--by project`, `--by model` and
`--by session`.

**The work lens** is what a piece of work cost, read from the runtime's own
accounting records under each work root. Those records name the plan, the
ticket and the state that spent them, and a matter is reached through ephor's
own ledger — a plan was dispatched *for* a matter, so a matter's burn is the
burn of the plans dispatched for it ([§8.10](#810-the-ledger)). It answers
`--by plan` and `--by matter`.

A run measured by both appears in both. **Nothing sums them**, and no total
mixes them: a surface that added them would double-count every run the runtime
started, and you could not see that happening from the number. Asking for a
grouping is what selects the lens; the page says which one is answering, on
the page.

**The work lens says what it did not measure.** The runtime records an
invocation whether or not the tool it ran reported any usage, and some do not
— today a `claude-code` invocation records nothing, so the work lens is
codex-and-`pi`-only until [agent-grounds/rhei#121](https://github.com/agent-grounds/rhei/issues/121)
lands. Rather than showing a plan costing a third of what it cost, the reading
carries how many invocations recorded no usage and which agents did report, in
prose and in `--json` ([§FS-013-burn.2](functional-spec/FS-013-burn.md#2-the-work-lens-says-what-it-did-not-measure)).

### 9.2 What is counted

Four counters per record — input, output, cache-read and cache-write — kept
apart all the way to the screen, because a cache read and an input token are
priced an order of magnitude apart and one "tokens" number would hide which of
them moved ([§FS-013-burn.3](functional-spec/FS-013-burn.md#3-what-is-counted-and-the-two-ways-of-counting-it-wrong)).

Sub-agent transcripts are real spend and are counted, tagged so they can be
told from the session that spawned them — the live strip marks them
`· sub-agent`. A session that changes model mid-way has each part of its spend
attributed to the model in force at the time, never to one model for the whole
session. Provider stays beside model everywhere: not every model a tool runs
is served by the vendor whose tool it is, so traffic routed elsewhere is not
filed under the vendor's name.

**Every record finds a project, or lands in `other`.** Each record carries the
directory the agent ran in, and that directory is matched against the registry
— each project's root and each branch workspace its `branch_root_template`
names, longest match first, so a branch checkout inside a project root is
attributed to the project ([§3.1](#31-fields-that-matter-most)). A directory
under no registered root is not dropped and is not guessed at: it lands in a
project called `other`. Burn ephor cannot attribute is still burn, and a total
that quietly excluded it would be wrong in the one direction you could not
detect ([§FS-013-burn.4](functional-spec/FS-013-burn.md#4-every-record-finds-a-project-or-lands-in-other)).

### 9.3 The store

Reading the transcripts is a scan of everything this machine has ever run, so
it happens once and then only over what was appended
([§FS-013-burn.5](functional-spec/FS-013-burn.md#5-buckets-not-transcripts)).

**Cursors.** One per transcript file, recording the byte offset already read
and the size the file had then. A file whose size and modification time are
unchanged is not opened at all; one that has grown is read from its cursor;
one that has *shrunk* is read from the start, because it is not the file the
cursor was about.

**Buckets.** What a scan reads is aggregated into five-minute buckets and
written one file per day, holding counters and the keys they are counted under
— never transcript text. Every window is then a sum over buckets, so changing
the window re-reads nothing. Day files older than thirty days are deleted on
the next scan, so the store bounds itself without your running anything.

Both live under `~/.local/state/ephor/burn/`, beside the feed cache
([§1.3](#13-what-ephor-writes)). Deleting the directory costs nothing but the
next scan, which rebuilds it from the transcripts.

**Neither surface scans a transcript while drawing.** The page refreshes the
store from the same tick that watches the work artifacts, and the command
refreshes inline only when the store is more than thirty seconds stale. Both
are local file reads, so this is not a fetch: `refresh` remains the only verb
that asks the world ([§4.1](#41-commands)). `R` on the page, and `--rescan` on
the command, read again without waiting for the store to go stale.

### 9.4 Windows, groupings, and the current rate

Four windows — `1h`, `6h`, `24h`, `7d` — and five groupings: `project`,
`model`, `session`, `plan`, `matter`
([§FS-013-burn.6](functional-spec/FS-013-burn.md#6-windows-groupings-and-the-current-rate)).

**The current rate** is what the five-minute span in progress and the one
before it hold, over the time those cover. The span before it is in because
the one in progress may have started a second ago, and a rate that read nearly
zero on every five-minute boundary would be a number nobody could use.

Beside it are the sessions still going: those that spent anything in the last
few spans, with what each has spent per minute over them. A session counts as
going on what it spent, never on the rounded rate — one that spent a little
over fifteen minutes rounds to nothing a minute and is very much still going.

### 9.5 Dollars are opportunistic, and `unpriced` is never `$0.00`

Tokens are the reading. A cost is shown only where the log carried one
already; ephor computes no prices and ships no price book, so today dollars
come from Claude sessions that record their own cost and from nowhere else.

**Unknown and zero are different facts and stay different**, on the screen and
in `--json` ([§FS-013-burn.7](functional-spec/FS-013-burn.md#7-dollars-are-opportunistic-and-unpriced-is-never-000)). A group nothing priced prints
`unpriced`, never `$0.00`. In the machine form that is `cost_usd: null` with
`priced: false`, against `cost_usd: 0` with `priced: true` for a priced
nothing. A reader who sees a zero concludes something was free, and being
wrong about that is the whole reason the distinction is written down.

### 9.6 Keys

| Key | Does |
|---|---|
| `$` | open the page from any screen; again to close |
| `w` | cycle the window — `1h` → `6h` → `24h` → `7d` |
| `B` | cycle the grouping — project → model → session → plan → matter |
| `R` | read the transcripts again, without waiting for the store to go stale |
| `j` `k`, arrows | scroll |
| `g` | top |
| `f` `b`, PageDown/PageUp | page |
| `Esc` `h` `q` | back to where you were |

`B` and not `b`, because `b` is a page up on every screen that scrolls and a
key cannot mean two things on one page.

### 9.7 The command

```bash
ephor burn                                   # the last hour, by project
ephor burn --window 24h --by model           # a day, per model
ephor burn --window 7d --by matter --json    # a week of work, per matter
ephor burn --rescan                          # read the transcripts first
```

`--window` and `--by` are the page's two keys spelled as arguments, which is
the whole of the difference between the two surfaces
([§12.4](#124-the-machine-form)). `--json` prints the published `burn` shape:
`window`, `by`, `lens`, `from`/`to`, `totals`, `groups`, and a `now` carrying
the rate, the live sessions and the window's five-minute spans.

Burn reads every project the site is configured with in order to say which one
a session was working in, so `--org`, `--tag` and `--workspace` narrow nothing
here and are refused by name like every other verb that cannot honour them
([§4.3](#43-exit-codes)).

### 9.8 What this version leaves out

Written down rather than left as an absence
([§FS-013-burn.9](functional-spec/FS-013-burn.md#9-what-this-version-leaves-out)):

- **A price book.** Prices are site data and would belong beside the registry,
  not in the binary. Until there is one, everything the logs do not price is
  `unpriced`.
- **Per-invocation live detail.** The runtime emits a usage event per
  invocation into the stream ephor already tails; the live strip reads file
  times instead, which is enough to say what is going and costs no new
  coupling.
- **Drilling into a row.** A row groups; opening one to see what it groups is
  a second reading, and both surfaces would owe it.

---

## 10. Automation

### 10.1 Timers

```bash
mkdir -p ~/.config/systemd/user
ln -sf ~/f/ephor/systemd/ephor-refresh.{service,timer}      ~/.config/systemd/user/
ln -sf ~/f/ephor/systemd/ephor-work-sync.{service,timer}    ~/.config/systemd/user/
ln -sf ~/f/ephor/systemd/ephor-rebase-sweep.{service,timer} ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now ephor-refresh.timer
systemctl --user enable --now ephor-work-sync.timer
systemctl --user enable --now ephor-rebase-sweep.timer
```

`ephor-refresh` fetches every ten minutes. `ephor-work-sync` refreshes and then
reopens everything whose item has moved, half-hourly. When reopened work has
opted into autorun, synchronization starts its detached run; the final due
sweep starts opted-in work born anywhere else
([§FS-005-dispatch.24](functional-spec/FS-005-dispatch.md#24-work-nobody-has-to-start-starts-itself)).
A run started at either position outlives normal completion, explicit stop,
and restart of the service. Stop the run with the runtime's command displayed
on its live row, not with `systemctl --user stop ephor-work-sync.service`
([§FS-005-dispatch.20](functional-spec/FS-005-dispatch.md#20-a-run-of-the-runtime-starts-beneath-the-screen-and-is-watched-by-attaching)).
The process-only policy is unit-wide, so stopping the service also leaves any
other descendant already spawned by the current ephor command to finish.

Units linked as above follow the checkout: update it, then run
`systemctl --user daemon-reload`. If you copied the units instead, replace
those copies from the updated checkout first, then run
`systemctl --user daemon-reload`.

`ephor-rebase-sweep` replays every idle branch checkout onto its project's main
branch, hourly ([§8.11.1](#8111-sweeping-every-idle-checkout-onto-main)), so a
checkout nobody has opened for a day is usually current when somebody does. Each
pair stands on its own: enable this one and neither of the others, if that is
what you want. Edit the selector in the service file — it ships with `--org
foundation` — and note that it is the third unit here to pass `--act`, for the
same reason the second does: it is a sweep with nobody watching, and your
consent is at adopting the unit rather than at each run. It is ordered after
`ephor-refresh` so the pull-request reading it asks for is usually current;
that is ordering and not a guarantee, and a project whose reading it cannot
have has none of its checkouts replayed.

### 10.2 A shell prompt

```bash
ephor status --check          # exit 4 when something needs a response
ephor status widget --cached  # one project, no fetching
```

Use `--cached` in anything that runs often: without it, `status` refetches
whatever is older than the TTL and blocks until every provider answers.

### 10.3 CI steps ephor ships

Three steps ship, and they version with ephor
([§FS-009-shipped-actions](functional-spec/FS-009-shipped-actions.md#fs-009-shipped-actions-what-ephor-ships-for-ci-runs-from-the-repository-alone)):
pin the release you consume, as you pin any dependency.

| Step | Does |
|---|---|
| `setup` | installs a pinned ephor release, checksum-verified, and puts it on `PATH` |
| `validate` | holds this repository's `ephor.json` — and a committed registry, if it keeps one — to the published schemas |
| `check` | runs the check verbs this repository declares (§4.2.1), or one feature's smoke |

The rule that selects them: **a shipped step runs from repository-committed
material and workflow inputs alone**. None of them reads a registry of yours,
your bindings, or a credential for your sources — so none of them is the watch.
The loop stays on machines that have a site; shipping it hosted would be
shipping someone's configuration.

As whole jobs:

```yaml
jobs:
  materials:
    uses: agent-grounds/ephor/.github/workflows/ephor-validate.yml@v0.1.0
    with:
      version: "0.1.0"
      registry: infra/workspaces.json   # omit where you keep none

  gate:
    uses: agent-grounds/ephor/.github/workflows/ephor-check.yml@v0.1.0
    with:
      version: "0.1.0"
      per-feature: true                 # one job per feature your smoke lists
```

Pin `version` to the same release you pinned the workflow at. The jobs fetch
their own steps at `v<version>` — a reusable workflow's relative `uses:`
resolves against *your* checkout, not against ephor's — so a `version` that
disagrees with the `@ref` runs one release's steps against another's, and a
tag that does not exist fails at the fetch rather than three steps later.

Or as steps, when you are composing something of your own:

```yaml
      - uses: agent-grounds/ephor/.github/actions/setup@v0.1.0
        with: { version: "0.1.0" }
      - uses: agent-grounds/ephor/.github/actions/check@v0.1.0
        with: { verbs: "style smoke" }
```

`check` is the same command you can run yourself:

```bash
ephor check                        # the aggregate, or what else is declared
ephor check --verb style --verb smoke
ephor check --feature reflection   # one feature's smoke
ephor check --list-features --json # what a matrix fans out over
ephor validate --manifest .        # what `validate` runs
ephor --registry infra/workspaces.json validate --schema-only
```

It reads the project's declaration and nothing else, exits non-zero when a
verb fails, and treats `75` as parked rather than failed (§7.3). A project
that declares nothing is told so — with both ways to declare something named
— rather than passing an empty gate.

---

## 11. Extending ephor

### 11.1 A forge, out of process

Any `provider` name that is not built in names a **forge extension**: an
executable `ephor-forge-<name>` on `PATH` (or an explicit `"command"`), which
ephor runs once per capability with a JSON request on stdin and JSON on stdout
([§FS-001-forge-interface.2](functional-spec/FS-001-forge-interface.md#2-two-transports-one-interface)).
A shell script with `jq` is a complete implementation.

An explicit `"command"` must be a string naming **one literal executable**,
such as `"gateway-wrapper"` or `"/opt/my tools/gateway-wrapper"`. Paths
containing spaces work. ephor appends the protocol subcommand as one argument;
it does not split the string or evaluate it as a shell command. Arrays,
objects, numbers, booleans and null are refused before any capability probe
or invocation, with a diagnostic naming the source and its `command` field.
Only an absent `command` selects `ephor-forge-<name>` on `PATH`
([§FS-001-forge-interface.2](functional-spec/FS-001-forge-interface.md#2-two-transports-one-interface)).

For fixed arguments, point `command` at an executable wrapper, for example:

```sh
#!/bin/sh
exec gateway forge "$@"
```

This runs `gateway forge capabilities`, `gateway forge messages`, and so on.
The string `"gateway forge"` instead names an executable whose name contains
a space. If that literal executable cannot be found, ephor identifies the
source's `command` field and explains the wrapper remedy.

```text
ephor-forge-<name> capabilities   <<< '{"config":…,"project":…}'
ephor-forge-<name> pull-requests  <<< '{"config":…,"tickets":[…],…}'
ephor-forge-<name> issues         <<< '{"config":…,"tickets":[…],…}'
ephor-forge-<name> notices        <<< '{"config":…,"project":…,…}'
ephor-forge-<name> messages       <<< '{"config":…,"project":…,…}'
ephor-forge-<name> branch-gates   <<< '{"config":{…,"branches":[…]},"project":…,…}'
ephor-forge-<name> failures       <<< '{"config":…,"repo":…,"number":…}'
ephor-forge-<name> failures       <<< '{"config":…,"repo":…,"branch":…,"runs":[…]}'
ephor-forge-<name> restart        <<< '{"config":…,"repo":…,"number":…,"scope":"failed"|"all"}'
ephor-forge-<name> restart        <<< '{"config":…,"repo":…,"branch":…,"runs":[…],"scope":…}'
ephor-forge-<name> react          <<< '{"config":…,"target":…,"emoji":…}'
ephor-forge-<name> resolve-task   <<< '{"config":…,"target":…}'
ephor-forge-<name> reply          <<< '{"config":…,"target":…,"text":…}'
ephor-forge-<name> settle         <<< '{"config":…,"target":"<id>"}'
```

The whole provider block is passed through as `config`, so an extension takes
its own options. `capabilities` declares what the rest will answer, and ephor
degrades to that — but a capability probe that *fails* is a broken forge, not a
forge that does very little.

Each of the five fetches — `pull-requests`, `branch-gates`, `issues`,
`notices`, `messages` — is kept as a history of its own, with its own asked and
answered times ([§FS-001-forge-interface.6.1](functional-spec/FS-001-forge-interface.md#61-every-contribution-to-one-provider-answer-counts)), so each can be
refreshed alone: `ephor refresh --source <name> --only issues` probes
`capabilities`, then asks `issues` of every block that declared it and nothing
else ([§FS-011-command-line.9.2](functional-spec/FS-011-command-line.md#92-a-refresh-narrowed-to-one-source-or-one-capability)). There is nothing new to
implement for it. The subcommand receives the request a full refresh sends,
and a capability the extension did not declare is never asked; naming one is
refused before any data call.

A pull request the user is reviewing may carry `review`, the verdict *they*
gave (`approved`, `changes-requested`, `commented`), declared as `"review":
true`. Only the forge knows it: a reviewer list says who was asked, a
conversation says who spoke, and neither says who answered — an approval leaves
no message behind. Report it and a reviewing row can tell a change the reader
has dealt with from one they have not ([§6.2](#62-reading-a-row)); leave it out
and nothing else changes. `failures` is the one call a refresh never makes:
it is asked when a reader opens a red gate, so it may take as long as it needs.

`restart` runs the gate again, declared as `"restart": true`
([§7.1](#71-quick-actions)). The `scope` is the caller's word and never the
implementation's guess — `failed` is what is not green plus everything
downstream of it, `all` is everything the gate covers — because the two differ
by an hour of somebody else's machines. Answer with what you actually asked
for: `{"asked": 12}`, plus `"skipped"` for anything the forge cannot re-run.
Where a gate is started as a whole and executed elsewhere, **omit `asked`** and
answer `{"note": "…"}` in the forge's own words: reporting a zero there would
read as *nothing needed restarting*, which is the one thing it must not say. A
request the forge declines is a non-zero exit, never an empty answer.

`branch-gates`, declared as `"branch_gate": true`, is the gate of each branch
the source names: one entry per repository and branch, holding the newest
verdict of every workflow that ran there
([§FS-001-forge-interface.1](functional-spec/FS-001-forge-interface.md#1-capabilities)). Name a workflow by your
forge's stable id for it, never by its display name. Take *newest* by run
number or creation time, never by the last update. Pass over a run still going
or one that ended without a verdict, and count only runs the branch itself made,
not a pull request's:

```json
[ { "repo": "app", "branch": "main",
    "url": "https://forge.example/app/tree/main",
    "head_sha": "aa4484657d3fb2c3e8f459ba715f2d0df5d2e3f6",
    "updated_at": "2026-10-14T15:40:00Z",
    "workflows": [
      { "id": "11", "name": "CI",   "run": "901", "url": "https://forge.example/runs/901", "verdict": "red" },
      { "id": "12", "name": "Docs", "run": "902", "url": "https://forge.example/runs/902", "verdict": "green" } ],
    "gate": { "repos": [ { "repo": "app", "passed": 7, "failed": 1, "running": 0 } ] } } ]
```

`verdict` is `red` or `green`; `url`, `head_sha` and `gate` may be left out.
Whether the branch then needs you is ephor's: a row `<name>:<repo>@<branch>`
while any workflow is red, and nothing once none is. On that row `failures` and
`restart` carry `branch` and the red workflows' `runs` where a pull request's
carry `number`, and only to an extension that declared `branch_gate`. One that
did not is never asked `branch-gates` and never handed a branch, whatever its
block says about branches.

`react`, `resolve-task` and `reply` receive back, verbatim, the `react` and
`task` descriptors the extension put on a message and the `reply` descriptor it
put on a thread: they are its own, and ephor reads only `task.state` (`open` /
`resolved`) out of them. A message with no descriptor gets no key on the thread
screen, which is how a read-only implementation says so — there is nothing to
declare beyond leaving it out. `reply` carries the words a person settled on
and posts them as they stand ([§8.12](#812-an-answer-comes-back-as-a-proposal)).
It is sent only where the thread carries a `reply` descriptor **and** the
forge declared `"replies": true`; a descriptor alone is refused with *`<name>`
does not send replies*, and a dry run refuses it the same way
([§FS-001-forge-interface.1](functional-spec/FS-001-forge-interface.md#1-capabilities)).

`"reply_reconciliation": true` is optional and defaults false in both transports.
It promises durable operation lookup **before** checking descriptor freshness:
the same descriptor and payload return the earlier known remote acceptance
without delivering again, while changed payload on a used descriptor refuses.
Replies return `{"status":"accepted"}`, `{"status":"unknown","note":"…"}` or
`{"status":"refused","note":"…"}`; legacy `{}` still means success. Any carrier
may answer `refused`, with a string note, when it definitely did not deliver: the
send ends as not sent, and a refused operation does not make its descriptor
used. An operation whose delivery is unresolved never answers `refused`, and a
nonzero exit is never one ([§FS-005-dispatch.13.3](functional-spec/FS-005-dispatch.md#133-a-send-the-carrier-refused-is-ended-not-held)). Queue admission is insufficient for declaring
reconciliation. The request remains `target`/`text` with the original configured
context: ephor adds no operation field and promises no exactly-once delivery.
The queue-only [gateway example](../config/chat-gateway.example.sh) leaves this
capability undeclared ([§FS-001-forge-interface.2](functional-spec/FS-001-forge-interface.md#2-two-transports-one-interface)).

`notices` is the completeness net (§5.2): one entry per thing the forge itself
decided to tell the user, declared as `"notices": true`. `messages`, declared
as `"messages": true`, is how chat and mail reach the feed: the conversations
addressed to the user, each one **whole** — a stable `id`, `title`, `url`,
`updated_at`, the `room` it is in (absent for a direct conversation), its
`reasons`, and its `threads` in the shape a pull request's conversation has,
each thread with its own `reply` descriptor
([§FS-001-forge-interface.1](functional-spec/FS-001-forge-interface.md#1-capabilities)).
A conversation lands in Messages as `<name>:<id>`, and the `id` must not change
between refreshes: it is the row's key and what your read state is kept under.
What the extension says about a message is who wrote it and whether it was you
(`mine`); whether the conversation waits on you is ephor's to read off the
messages. `ephor schema forge` prints every shape.

A message may also name the **files on it**, as metadata: `attachments`, one
entry per file, each with a `name` and, where the venue knows them, a
`media_type`, a `size` in bytes and an `id` of the extension's own. The id is
handed back verbatim if a later move ever asks for that file, as `react` is,
and ephor reads nothing out of it; no reading and no dossier shows it. Leave
the list out where your venue does not report files, and send `[]` where it
looked and found none — the two read differently. An entry with no name, or a
size that is not a count of bytes, is a malformed answer; a key beyond these
is ignored. Which files count is the extension's call: a logo drawn into a
mail's signature is part of how the mail looks rather than something sent.
ephor fetches no file, ever — a refresh asks for none, and none reaches a run
([§FS-001-forge-interface.1](functional-spec/FS-001-forge-interface.md#1-capabilities)).

A `messages` source is usually a **gateway** over a record something else
keeps: an always-on listener writes what it hears to a spool, and the
extension reads the spool when ephor asks
([`config/chat-gateway.example.sh`](../config/chat-gateway.example.sh)). An
empty answer there means *nothing is waiting*, so it may be given only while
the extension can show the listener is still hearing the network
([§FS-001-forge-interface.6](functional-spec/FS-001-forge-interface.md#6-a-source-that-did-not-answer-says-so-and-says-which-kind-of-not)):

| Case | Answer | What the feed shows |
|---|---|---|
| never paired — no listener has recorded an account | non-zero exit, one line on stderr saying to pair it | the source failed, with that line |
| the listener cannot reach the network | non-zero exit, a line containing `connection refused` | the source **unreachable**; its last rows `(stale)` |
| the listener's last confirmed observation is too old, or was never recorded | non-zero exit, one line saying it cannot vouch for the spool | the source failed; its last rows `(stale)` |
| a quiet room — the listener is hearing, nobody spoke | `[]`, exit 0 | nothing waiting |

A listener process that is still running proves nothing, and neither does the
age of the newest message: a quiet room and a deaf listener leave the same
record. How the extension shows current observation is its own configuration
— the example takes `max_age_seconds` — and ephor reads none of it.

`settle`, declared as `"settle": true`, puts one of those conversations away at
the network it came from, whatever that means there — a mail thread archived,
a chat marked done ([§FS-001-forge-interface.1](functional-spec/FS-001-forge-interface.md#1-capabilities)). It is sent the conversation's own `id`,
exactly as `messages` reported it, as `target` — a string, where every other
write hands back an object — and answers `{}` once the network accepted; a
refusal is a non-zero exit with the network's reason on stderr. Settling a
conversation already settled is success, so a settle that timed out is simply
asked again. It is asked only when the reader presses `s` or runs `ephor
settle`, never because something was read, marked done or answered, and ephor
never reads a settled state back. Declare it only while a later message in a
settled conversation still reaches `messages`: where your venue keeps settled
conversations out of the view you read, read that view too, or leave the
capability out — the next message must bring the conversation back, saying why
([§FS-007-matters.5](functional-spec/FS-007-matters.md#5-an-event-moves-state-and-resurfacing-names-its-reason)), and one that lands nowhere is a
silent drop. A name ephor does not know, such as `archive`, declares nothing.

Policy is never an extension's business: what counts as answered, what needs a
response, how threads and gates roll up, how items match branches, what is
unread — all of that is ephor's, applied identically over every implementation.

### 11.2 A provider, in process

One module in `src/feed/providers/` implementing `Provider`, plus a match arm
in `providers::build_provider`. A provider may also offer **quick actions** on
items it produced, and answer `failures` and `restart` for a gate. Implementing the
`Forge` trait instead gets the whole item-building policy for free.

### 11.3 A state machine of your own

`ephor work states > my-states.yaml`, edit, and either drop it in a work root
as `states.yaml` or point `work.states` — or one project's
`projects.<id>.work.states` — at it. Start from `ephor work states --project
<id>` where you are changing what one project already runs. Recipes then name its states in
their `state` field; one naming a state the machine does not declare is refused
by name rather than written.

### 11.4 An agent of your own

Which agent and model each state runs on is the machine's business, not
ephor's: a state names one with `target: "<agent>[<mode>]:<provider>:<model>"`.
The runtime knows a handful of agents already; anything else — or any agent
that needs fixed flags — is a few lines in `~/.config/rhei/settings.json`:

```json
{ "agents": { "pi": {
    "command": ["/home/you/.local/bin/pi", "--provider", "openai-codex"],
    "prompt_flag": "-p", "model_flag": "--model", "skill_flag": "--skill",
    "modes": { "high": ["--thinking", "high"] } } } }
```

Two things to check before trusting one: the runtime spawns processes
directly, so a shell alias or function is not enough — give it the executable's
path. And **the agent must be able to write**: a state's output artifact is how
work advances, so an agent whose sandbox denies file writes leaves every ticket
stalled on *"required outputs are missing"* no matter how well it reasons.

---

## 12. Reference

### 12.1 Every command

```
ephor list | validate | ensure-agents | update            # the registry
ephor refresh | status | feed | mark-read | failures      # the feed
ephor restart --scope failed|all [--item ID|--branch B]   # run a gate again
ephor rebase [--org O | --workspace W | --tag T] [--act]  # one checkout, or a sweep
ephor clean [--org O | --workspace W | --tag T] [--act]   # each idle checkout's clean verb
ephor checkout | branches                                 # the checkout
ephor check | validate --manifest | schema                # the project interface
ephor actions [list] | actions run <id> | actions open <id>  # what may be done here
ephor thread <id> | react | tick | reply | settle         # a conversation
ephor reply <id> --resolve sent|not-sent                  # checked held outcome, no send
ephor work list | offers | dispatch | ask | sync | cancel | retire | lay | run | forget
ephor work workflows | states                             # what the runtime carries
ephor operations [attach <run>]                           # the board — alias: ops
ephor burn [--window 1h|6h|24h|7d] [--by project|model|session|plan|matter]
ephor monitors [--project P ...] [--window W] [--check]   # the Monitors page
ephor monitors show <project>/<id> [--window W]           # one monitor
ephor timing [PROJECT] [--all] [--check]                  # what is due, in time order
ephor deadline <ID> [--soft <WHEN>] [--hard <WHEN>]       # set, set aside or clear one
ephor job list | log <id>                                 # what runs beneath the screen
ephor tui                                                 # alias: inbox
```

Every one of these takes `--json` and prints the same answer as JSON
([§REQ-002-parity](requirements/REQ-002-parity.md#req-002-parity-every-ability-is-reachable-without-the-screen-and-every-answer-has-a-machine-form),
[§12.4](#124-the-machine-form)). The two exceptions are the two that are not
readings: `schema` prints a published JSON document already, and `tui` is the
interface itself.

Most of them are also an ability the interactive interface offers. `list`,
`validate`, `ensure-agents`, `update`, `check`, `schema` and `work states` are
not, and are not meant to be: they set the site up or ask a repository about
itself, which is work you do before there is anything to watch rather than
while watching it. Parity runs the other way for those — the interface is owed
a key for an *ability* it would otherwise be the only way to reach, not for
every command
([§REQ-002-parity.2](requirements/REQ-002-parity.md#2-parity-runs-both-ways)).

`check`, `validate --manifest` and `schema` are the three that need no site at
all.

A checkout is enough for those three, which is why CI can run them
([§FS-006-project-interface.11](functional-spec/FS-006-project-interface.md#11-the-interface-is-versioned),
[§10.3](#103-ci-steps-ephor-ships)).

### 12.2 Environment

| Variable | Effect |
|---|---|
| `EPHOR_REGISTRY` | registry path |
| `EPHOR_SCHEMA` | registry schema path |
| `EPHOR_STATUS_CONFIG` | feed config path |
| `EPHOR_HOME` | legacy config root (`$EPHOR_HOME/config/*.json`) |
| `XDG_STATE_HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME` | where state, config, the archive and your deadlines live |
| `NO_COLOR` | plain output |
| `PAGER`, `EDITOR` | used by quick actions, `e` on the work screen, and reading a job's log |

### 12.3 Files

| Path | What |
|---|---|
| `~/.config/ephor/workspaces.json` | registry |
| `~/.config/ephor/status.json` | feed, actions, work |
| `~/.local/state/ephor/feed/*.json` | one cache per project |
| `~/.local/state/ephor/seen.json` | unread tracking |
| `~/.local/state/ephor/work.json` | the work ledger |
| `~/.local/share/ephor/archive/<project>/<item>/<stamp>/` | one retirement: `retirement.json` and the work it moved (§8.7.3); the only copy, so never safe to delete |
| `~/.local/share/ephor/deadlines.json` | the deadlines you set, one entry per matter (§15.7); the only copy, so never safe to delete |
| `~/.local/state/ephor/replies/<row-digest>.json` | saved sends, confirmed draft identities and accepted thread generations (§8.12); forgetting work does not erase these |
| `~/.local/state/ephor/replies/<row-digest>.lock` | persistent row lock inode; unlocked when the move exits |
| `~/.local/state/ephor/jobs/<id>/` | one job: `job.json`, `log` (none for a windowed job), `lock`, `outcome.json` (§8.14) |
| `~/.local/state/ephor/burn/<date>.json` | five-minute token buckets, thirty days kept (§9.3) |
| `~/.local/state/ephor/burn/cursors.json` | how far each transcript has been read (§9.3) |
| `~/.local/state/ephor/monitors/<project>/` | `monitors.json`, each monitor's schedule, hold and episodes, and one `<id>.jsonl` of readings per monitor (§14); deleting it starts every graph again (§1.3) |
| `~/.claude/projects/**/*.jsonl`, `~/.codex/sessions/**/*.jsonl` | read, never written: what the burn page is built from (§9) |
| `<forest root>/ephor.json` | the project's own manifest, if it wrote one (§4.2.1) |
| `<checkout>/panta/` | work roots: plans, state machine, runtime artifacts |
| `<work root>/runtime/ephor/<plan>.<ticket>.reply.md` | one request's drafted answer, until you post it (§8.12); `{reply}` is authoritative |

### 12.4 The machine form

Nothing lives behind the screen alone. Every ability the inbox offers is also
a command, and every command that prints a reading takes `--json`
([§REQ-002-parity](requirements/REQ-002-parity.md#req-002-parity-every-ability-is-reachable-without-the-screen-and-every-answer-has-a-machine-form)) — which is what makes ephor
usable by the runtime it hands work to.

| The key | The command |
|---|---|
| `x` — what may be done here | `ephor actions --item ID` (or `--project P --branch B`) |
| `enter` / `1`–`9` — run one | `ephor actions run <id> --item ID` |
| `enter` / `l` on a row that says *running* — open it | `ephor actions open <id> --item ID` |
| `t` — pick who gets the work | `ephor actions run <id> --item ID --hand ada:high` |
| the freehand row | `ephor actions run --item ID --command '…'` |
| `C` — make the workspace a row says is missing | `ephor checkout --item ID` (or `--project P --branch B`) |
| `v` — the conversation | `ephor thread ID` |
| `+` — react | `ephor react ID THUMBS_UP --message 0` |
| `t` — tick a task | `ephor tick ID --message 1` |
| `p` — send the drafted reply | `ephor reply ID` (or `ephor reply ID some words`) |
| `r`, or `e` on a stale draft, then `y` — send your own words | `ephor reply ID 'some words'` |
| `n` on a stale draft — a new draft | `ephor work dispatch --item ID --recipe RECIPE --again` |
| `p` — retry saved send | `ephor reply ID` (or the same typed words) |
| `S` / `N` — resolve held reply after checking channel | `ephor reply ID --resolve sent` / `--resolve not-sent` |
| `s` — settle a conversation at its source | `ephor settle ID` (`--dry-run` says what it would ask) |
| `w` — what is being done about it | `ephor work offers --item ID` |
| `a` / `s` / `c` / `R` — ask, reopen, cancel, run | `ephor work ask` / `sync` / `cancel` / `run` |
| `enter` / `1`–`9` on *retire* — put a finished matter's work away | `ephor work retire --item ID` (`--dry-run` says what would move) |
| `z` — the tickets that are over | `ephor work offers --item ID --all` |
| `c` — the gate spelled out | `ephor failures --item ID` |
| `;` — the operations board | `ephor operations` |
| `a` on the board — watch a live run | `ephor operations attach <run>` |
| `$` — what this machine is spending | `ephor burn` |
| `w` / `B` on the burn page — window, grouping | `ephor burn --window 6h` / `--by model` |
| `R` on the burn page — read the transcripts again | `ephor burn --rescan` |
| `M` — what each project's monitors say | `ephor monitors` |
| `w` on the Monitors page — the window | `ephor monitors --window 30d` |
| `enter` on the Monitors page — one monitor in detail | `ephor monitors show PROJECT/ID` |
| `r` on the Monitors page — read every monitor of the row's project now | `ephor refresh PROJECT --monitors-now` |
| `p` on the Monitors page — process the row's open matter | `ephor work process --item KEY` |
| `T` — what is due, in time order | `ephor timing` |
| `D` — set, set aside or clear a matter's deadline | `ephor deadline ID --hard 2026-12-10` (`--soft`, `none`, `clear`) |
| `L` — what a job wrote | `ephor job log <id>` (`--follow` keeps up; with `--json` it waits and then answers) |
| `m` / `d` / space — mark read | `ephor mark-read --id ID` |
| `u` — only what is unread | `ephor feed --unread` |
| `r` — fetch | `ephor refresh` |
| `R` — fetch one source, or one capability of it | `ephor refresh --source NAME` (`--only CAP` for one capability) |
| the branch rows | `ephor branches [PROJECT]` |

Moving a cursor, folding a section, and opening your own pager, editor or
browser on a path a reading already names are presentation, and owe no
command. The list of both is in `src/api/parity.rs`, and `just check` fails on
a key that is on neither.

Under `--json` the reading is **alone** on standard output — notes, progress
and provider failures go to stderr, so a program never parses them by
accident. A command that changes something prints what it changed:

```bash
ephor actions run rebase --item "$id" --json   # {"ok":true,"says":…,"steps":[…]}
ephor rebase --project widget --json           # per repository: rebased, conflicted, dirty…
ephor work dispatch --item "$id" --json        # {"opened":1,"items":[{"ticket":…}]}
ephor work retire --item "$id" --json          # {"retired":true,"plans":[…],"record":…}
ephor schema views                             # what every one of them may print
```

A refresh narrowed by `--source` says what it asked. Each project's entry in
`ephor refresh --json` carries `answers`, one per history the run asked —
`{"source": "gdev", "capability": "issues", "ok": true}` — with `capability`
null for a source whose answer is one history; a history not listed was not
asked and kept its answer and its age. The document's `skipped` names the
selected projects that bind no source of that name. A plain refresh prints
neither, so what it prints is what it printed before
([§FS-011-command-line.9.2](functional-spec/FS-011-command-line.md#92-a-refresh-narrowed-to-one-source-or-one-capability)).

The shapes are published: `ephor schema views` prints the schema, and it is
the stability surface — a field is added freely, and renaming or removing one
is a release note, which the release writes itself as a compatibility notice
([§FS-002-release.1.4](functional-spec/FS-002-release.md#14-compatibility-notices-from-the-previous-tag-onwards)). It is also checked: the end-to-end suite runs every command
that takes `--json` and validates what it prints against its own entry, so the
schema describes the answer rather than merely naming it. `ephor feed`,
`ephor status` and `ephor list` print documents another schema already
describes (`ephor schema forge`, `ephor schema registry`), and their entries
point there rather than repeating it.

What held a sweep back is data too, never only words. `ephor work run --json`
puts `hold` on every `passed-over` row (§8.9), and `ephor work sync --json` and
a `work dispatch --json` without `--item` put the same object on a
`passed-over` row about a matter a source you listed as private reported:
`{"kind": "private", "source": "chatgw"}`, with no `tickets`, because no ticket
was written
([§FS-005-dispatch.24.2](functional-spec/FS-005-dispatch.md#242-a-passed-over-row-names-its-hold-as-data)). The vocabulary is open on all three, so a program
reads a `kind` it does not know as *held*, never as *done*.

A command that is **refused** answers too. Under `--json` it prints
`{"ok": false, "says": "…"}` on standard output — the same shape a move that
happened prints — and keeps the exit code it had. The reason is on stderr as
well, for whoever is watching; a script that reads only standard output still
learns that the thing did not happen and why.

`work retire` answers a refusal in its own shape instead. What stops it is a
fact about the matter, so it prints `work-retire` with `retired` false and
`refused` naming the guard, its sentence and the paths it names, and exits `1`
([§FS-005-dispatch.36.6](functional-spec/FS-005-dispatch.md#366-it-is-one-command-about-one-matter-an-action-and-an-answer-a-program-reads)).
Only a usage error, such as `--act`, is `{"ok": false}`.

A repeated workflow action uses that refusal shape and exits `1`
([§FS-011-command-line.1](functional-spec/FS-011-command-line.md#1-what-may-be-done-here-listed-and-run)).
In prose its only output is the reason on standard error:

```text
review-change already laid /work/acme-widget-42-review-change/index.rhei.md for github-prs:acme/widget#42; start that work with `ephor work run --item github-prs:acme/widget#42` (use `ephor work lay review-change --item github-prs:acme/widget#42` to lay another plan)
```

With `--json`, standard output carries the same sentence and no new `plan`
field:

```json
{"ok":false,"says":"review-change already laid /work/acme-widget-42-review-change/index.rhei.md for github-prs:acme/widget#42; start that work with `ephor work run --item github-prs:acme/widget#42` (use `ephor work lay review-change --item github-prs:acme/widget#42` to lay another plan)"}
```

Two names are ephor's own and configuration may not take them: `@command` is
the freehand row and `@workflows` is the row that opens the runtime's
workflows. An entry or a recipe whose `id` starts with `@` is refused when the
configuration is read, rather than quietly standing beside the row it shadows.

---

## 13. Troubleshooting

**A section is empty and I do not believe it.** Check the header and stderr:
a failed provider is always named, its last-good items are marked `(stale)`,
and the process exits non-zero. An empty section with no warning really is
empty.

**`ephor status` hangs.** It is refetching everything older than the TTL, in
series. Use `--cached`, or run `ephor refresh` on a timer.

**"Project 'x' has no feed configuration."** It is in the registry but not
under `projects` in `status.json`, or the two spell its id differently.

**"x is not checked out (… is missing)."** The item's branch workspace does not
exist. Configure a `checkout` command for the project and the menu will offer
to make it, or check it out by hand.

**"… is on no branch, and this work edits the change."** The item has no branch
of its own — an issue, usually — and the entry that would hand the work over
says it needs the checkout without saying which branch to make. Give it a
`branch` template (§8.18), or hand over work that reads the change rather than
editing it.

**An action shows "(unavailable)".** The reason is on the row: usually it
declares `requires_checkout` and the item is linked to no branch, so there is
no workspace to make. `Enter` on it does nothing on purpose — the menu stays
where it is, with the reason still under your eye. An entry that hands work
over can answer this by naming the branch its work belongs on: give it
`"branch": "fix/issue-{number}"` and ephor makes that workspace (§8.18).

**Dispatch says a recipe "starts in state 'x', which the machine … does not
declare".** The work root's `states.yaml` governs. Either use a state it has,
or install ephor's with `ephor work states --project <id> > <root>/states.yaml`
for a root of project `<id>` (the bare `ephor work states` where the root
belongs to no one project).

**Dispatch says a project "already holds plans of its own".** Another rhei
project is at `work.root` with plans and no state machine. Point `work.root`
elsewhere, or install a machine there deliberately.

**`ephor work list` says `⚠ plan missing`.** A plan the ledger points at was
deleted — the matter's own, or one a workflow laid beside it, which is a plan
ephor asked for rather than wrote and which is therefore never read as
finished. `ephor work forget --missing` drops the entry and `--done` will not;
dispatching again starts a fresh plan. Where another plan of the same matter is
still going the row says both — what that plan's task is doing, and that a plan
is missing — and neither verb drops it: the plan that is going is work, and
`--item` is the way to untrack it anyway.

**Work looks finished but the item moved on.** That is what `⟳` means. `s` on
the work screen, or `ephor work sync`, writes the next ticket.

**Cancel says the machine "declares no final 'cancelled' state".** The work
root's `states.yaml` governs, and cancelling moves the ticket into a state it
must declare. Add a `cancelled` state with `final: true` and a `from: "*"`
transition into it — `ephor work states` prints ephor's machine, which has
both — to that root's `states.yaml` and to the file `work.states` points at,
so the next root gets it too. An existing `states.yaml` is never rewritten
for you (§8.4).

**Cancel says the runtime "refused: … cannot leave state …".** That is the
runtime's own sentence, relayed. The shipped runtime enforces a state's
declared `outputs:` on every transition out of it, the edge into `cancelled`
included, so a ticket parked in a state whose artifacts were never written
cannot be moved through the verb until the runtime exempts cancellation the
way it exempts its own failure routes. ephor does not edit around it
([§DA-005-cancel-is-the-runtimes-move](decisions/architectural/DA-005-cancel-is-the-runtimes-move.md#da-005-cancel-is-the-runtimes-move-cancelling-a-ticket-asks-the-runtime-and-never-rewrites-the-state-line));
the plan is yours to hand-edit if you must.

**An agent never runs.** ephor writes tickets; the runtime runs them.
`ephor work run`, or `rhei run` in the checkout.

**`grund check` fails on a checkout I have not touched.** You have a different
`grund` than the one this repository pins, and the entrypoint blocks are the
pinned one's output rather than yours
([§FS-002-release.7](functional-spec/FS-002-release.md#7-a-pinned-checker-and-the-blocks-it-generates-move-together)).
The pre-commit hook calls whatever `grund` is on `PATH`, so it has to be that
release:

```bash
cargo install grund --version 0.18.0 --locked
```

That is the version CI installs and the version that wrote the `v19` block in
`CLAUDE.md` and `.claude/CLAUDE.md`. Nothing is promised about any other.

If you are already on that release and a bare `grund check` still fails, the
invocation is the difference rather than the version. The gate runs
`grund check --ignore local-section-citation`, and `just grund` — or `just
check`, which calls it — is the invocation that matches CI; run that rather
than the bare command. The held-out code flags a section number written on its
own in prose, of which this repository's documentation carries a body that
predates the rule: the grund 0.13.0 gate did not have it, so moving the pin is
what surfaced them. Each site needs its own decision between escaping the token
and writing the citation out, so they are held out together until that pass is
done, and the flag goes when it is.

---

## 14. Monitors — the numbers a project is watched by

The feed watches what happened: a pull request opened, a gate went red. Some
of what you keep an eye on is not an event but a quantity: whether the main
branch is releasable, how many reports wait, line coverage, a benchmark. A
**monitor** is one such quantity, declared in the protocol a project already
speaks. ephor reads each one at its own cadence, keeps its history, and draws
it on the Monitors page. When a monitor stops meeting its condition, the drop
becomes a matter in Waiting and is processed like any other
([§FS-021-monitors](functional-spec/FS-021-monitors.md#fs-021-monitors-a-quantity-a-project-declares-is-read-on-its-own-cadence-and-kept-and-its-drop-is-a-matter)).

A monitor something judges is a **status**: it is `ok`, `warn`, `down` or
`unknown`, and a drop is a matter. A monitor nothing judges is a **KPI**: it
is read, kept and drawn, and never becomes a matter. What judges a monitor is
almost always the one field `healthy`, so a KPI becomes a status by gaining a
condition and nothing else
([§FS-021-monitors.1.2](functional-spec/FS-021-monitors.md#12-a-kpi-is-a-monitor-nothing-judges)).

The whole protocol, with a worked example to copy, is one command away:
`ephor guide monitors` (§8.20).

### 14.1 Declaring a monitor

**In the repository.** `ephor.json` (§4.2.1) carries a `monitors` list. The
repository knows how often its number changes and what a read costs, so it
says how often each is worth reading
([§FS-021-monitors.4.1](functional-spec/FS-021-monitors.md#41-the-manifest)):

```json
{
  "v": 1,
  "monitors": [
    { "id": "releasable", "title": "Releasable", "kind": "boolean",
      "from": { "command": "scripts/kpis.sh" },
      "workflow": "release-readiness" },
    { "id": "reports-waiting", "title": "Reports waiting",
      "kind": "number", "unit": "count", "better": "lower",
      "healthy": { "max": 5 }, "warn": { "max": 0 },
      "from": { "command": "scripts/kpis.sh" } },
    { "id": "coverage", "title": "Line coverage", "kind": "number",
      "unit": "%", "better": "higher", "healthy": { "min": 80 },
      "from": { "file": "target/kpi/coverage.json" },
      "every": "1d", "at": "06:00" }
  ]
}
```

Only `id` is required, and a title defaults to it. The other fields are
`kind` (`boolean`, `number`, `level` or `series`), `unit`, `better`, `of`,
`levels`, `healthy`, `warn`, `from`, `every`, `at`, `timeout`, `drop_after`,
`recover_after`, `workflow` or `action`, and `description`. A boolean is
healthy when `true` and a level at its first level unless it says otherwise;
a number or a series has no default and is a KPI until something judges it,
and `"healthy": null` makes any monitor a KPI
([§FS-021-monitors.3.2](functional-spec/FS-021-monitors.md#32-each-kind-has-a-default-and-null-removes-it)).

**At the site.** A project's block in `status.json` takes the same
`monitors` list. It adds monitors to a repository that says nothing, which is
how you watch a repository without touching it, and it overrides a manifest's
monitor field by field by naming its id
([§FS-021-monitors.4.2](functional-spec/FS-021-monitors.md#42-the-site)):

```json
{ "projects": { "widget": {
    "monitors": [
      { "id": "coverage", "healthy": { "min": 75 } },
      { "id": "open-bugs", "title": "Open bugs", "kind": "number",
        "healthy": { "max": 20 }, "every": "4h",
        "from": { "command": "scripts/count-bugs.sh", "cwd": "repo:tools" } }
    ] } } }
```

The first entry changes the bound and keeps everything else the repository
said; `healthy`, `warn` and `from` are each taken whole from the home that
names them, never merged key by key, and the site may write `null` for
`warn`, `at`, `from`, `workflow` or `action` to set aside what the manifest
says ([§FS-021-monitors.4.4](functional-spec/FS-021-monitors.md#44-the-homes-overlay-field-by-field)). The detail view says which home each
part came from (§14.6).

**Install this ephor before writing the site key.** The site configuration
refuses a key it does not know, so an older ephor refuses the whole of
`status.json` once it carries `monitors`, rather than ignoring the key. A
manifest's `monitors` costs an older ephor nothing: it ignores what it does
not know.

A declaration ephor cannot use (a misspelt kind, a condition that does not
fit its kind, a `warn` that cannot hold with its `healthy`, an `at` that does
not fit its `every`, an id declared twice in one home) is shown with what is
wrong, reads as `unknown`, opens no matter, and costs that one monitor and
nothing else. `ephor validate --manifest` refuses one that does not fit the
declaration's shape, such as a misspelt kind, so a repository's own check
catches that first. The rest, a condition that does not fit its kind, a
`warn` with its `healthy`, an `at` with its `every`, are judged on the
monitor as every home declares it, so they show at the first refresh, in a
`note:` line and on the monitor's row
([§FS-021-monitors.4.6](functional-spec/FS-021-monitors.md#46-a-declaration-ephor-cannot-use-is-shown-and-not-read),
[§FS-021-monitors.3.5](functional-spec/FS-021-monitors.md#35-a-condition-that-cannot-hold-together-is-a-declaration-error)). A `warn` with no `healthy`
declared and no kind's default to narrow waits for its samples: it is read,
and a sample that brings no `healthy` either is an unreadable read that says
so ([§FS-021-monitors.3.5](functional-spec/FS-021-monitors.md#35-a-condition-that-cannot-hold-together-is-a-declaration-error)).

### 14.2 Where a value comes from — `from`

`from` names one of two things:

- **A command**, `{"command": "scripts/kpis.sh"}`. It is a summons like
  every other (§4.2.1): it runs through a shell with the `EPHOR_*`
  environment, and answers with its exit code and the envelope it writes to
  `$EPHOR_ANSWER`, which carries a `monitors` list of samples, one per
  monitor: `{"id": "coverage", "value": 82.4}`, with `at`, `detail`, `url`
  and `points` where it has them. Several monitors may name the same command,
  and it runs once per read however many there are, so one script can answer
  for ten numbers ([§FS-021-monitors.5.1](functional-spec/FS-021-monitors.md#51-a-command-is-a-summons-run-once-however-many-monitors-name-it)).
- **A file**, `{"file": "target/kpi/coverage.json"}`, in the same answer
  shape. ephor reads it and runs nothing, which makes it the cheapest
  binding: whatever already produces the number writes the file
  ([§FS-021-monitors.5.2](functional-spec/FS-021-monitors.md#52-a-file-is-read-and-nothing-is-run)).

Either is placed in the project's checkout of its default branch, or the
forest root where there is none; `cwd` may name the root as `root` or another
repository of the forest as `repo:<name>`
([§FS-021-monitors.5.3](functional-spec/FS-021-monitors.md#53-the-place)). Exit `0` is a read and `75`
is parked, as everywhere; any other exit, a missing file, or an answer with no
sample for the monitor is an unreadable read. A command gets 30 seconds, or
the `timeout` the monitor declares
([§FS-021-monitors.5.5](functional-spec/FS-021-monitors.md#55-exit-codes-and-the-timeout)).

A monitor command must not run `ephor refresh`: the refresh that runs it has
already claimed the monitors it reads, so the inner one would read none of
them.

A declaration with no `from` is read from whichever answer brings its
samples: a custom-status answer may carry `monitors` beside its items, and a
monitor is then read every time that source is
([§FS-021-monitors.5.6](functional-spec/FS-021-monitors.md#56-which-samples-an-answer-gives)).

### 14.3 Cadence is a floor, not a promise

`every` is how often a monitor is worth reading: `10m`, `4h`, `1d`, `1w`.
`at` pins its slots to the local clock, `06:00` or `Mon 06:00`. `every`
defaults to `10m`, to `1d` beside an `at`, and to `1w` beside an `at` that
names a day ([§FS-021-monitors.6.1](functional-spec/FS-021-monitors.md#61-every-and-at)). The manifest states the
cadence and the site may change it either way, or write `"at": null` to
unpin it. A monitor with no `from` is read whenever the answer that brings it
is, so it takes that answer's cadence: the manifest's `every` and `at` for it
set no slot, though a pairing that does not fit is still an error, and only
the site may state a cadence for it, which its freshness is then judged by
([§FS-021-monitors.6.8](functional-spec/FS-021-monitors.md#68-the-cadence-of-a-monitor-read-from-the-answer-that-brings-it)).

A refresh is the tick. ephor reads a monitor no more often than its cadence
and no sooner than a refresh comes, so a slot is read up to one refresh
interval late: on a machine whose timer refreshes every thirty minutes, a
`10m` monitor is read about every thirty minutes
([§FS-021-monitors.6.5](functional-spec/FS-021-monitors.md#65-cadence-is-a-floor-between-reads-not-a-promise)). A fast monitor needs a
fast refresh, and how often refresh runs is yours to arrange (§10.1).

To read every monitor of a project now, whatever its cadence, run
`ephor refresh <project> --monitors-now` (§4.1), or press `r` on its row of
the page. A read out of cadence counts toward a drop or a recovery and never
moves the schedule ([§FS-021-monitors.6.7](functional-spec/FS-021-monitors.md#67-reading-out-of-cadence)).

### 14.4 When a value goes missing

A value holds until the slot after the reading that brought it, plus a grace
of a quarter of the interval and at least an hour: a `10m` monitor's value
holds for 1h 10m, a daily one's for 30 hours
([§FS-021-monitors.7.1](functional-spec/FS-021-monitors.md#71-a-value-holds-until-the-next-slot-plus-a-grace)). When a slot passes with no new
reading the monitor is **late**: it keeps its health and the page names the
cause. Once the value no longer holds it is **unknown**, whatever the cause.

| Cause | What happened | Whose problem |
|---|---|---|
| `unreadable` | the read failed: a bad exit, a timeout, a missing file, an answer the schema refuses, or no sample for the monitor | the project's |
| `parked` | the command exited `75` at every try since the slot | the project's, once it outlasts the grace |
| `stale` | the read worked, but brought the measurement already held, or one measured more than an interval before | the project's |
| `overdue` | nothing tried: no refresh read the project since the slot | the watch's |

([§FS-021-monitors.7.2](functional-spec/FS-021-monitors.md#72-four-causes)). A status that turns unknown
opens a matter of its own, so a broken read is not mistaken for a passing
one, unless the cause is `overdue`. That one means ephor did not look, which
is no fault of the project, so it is never laid on the project: the page's
header, Waiting's overview line and `ephor doctor` say it instead
([§FS-021-monitors.7.5](functional-spec/FS-021-monitors.md#75-overdue-is-the-watchs-own-failure)). A monitor with no reading yet
is `not read yet` until its first interval and grace have passed, and
`ephor monitors show` says what its last read found from that read on:
`last read … (failed: no sample for coverage)`, or `(stale: measured …)`
([§FS-021-monitors.19](functional-spec/FS-021-monitors.md#19-the-detail-view)).

### 14.5 Drops, matters and recovery

A status drops by readings in a row: `drop_after` failing readings make it
`down`, 1 unless it says otherwise, so a red main branch is news at once.
`recover_after` passing readings end the drop: 2 for a monitor read more
often than hourly, so one good reading in a flap does not close the matter,
and 1 otherwise ([§FS-021-monitors.10.1](functional-spec/FS-021-monitors.md#101-drop_after-and-recover_after)). Only readings count: a
parked or stale read moves nothing. `warn` is drawn amber and is never a
matter.

Every drop is an episode, and every episode is a matter of kind status, keyed
`monitor:<project>/<id>@<episode>`, or `monitor:<project>/<id>.unknown@<episode>`
for an unknown one ([§FS-021-monitors.11.3](functional-spec/FS-021-monitors.md#113-the-keys)). In Waiting it
is New, with a proposal: the monitor's own `workflow` or `action` heads its
menu for a drop, and otherwise it is proposed what any matter is, ending in
the runtime's `triage` workflow
([§FS-021-monitors.16](functional-spec/FS-021-monitors.md#16-the-proposal)). Process it as any other
matter (§6). The matter moves on the monitor's health, not its number: a
coverage that slips from 79% to 78% while down does not resurface it.

Recovery resolves it. A drop ends after `recover_after` passing readings and
its matter says `recovered at <time> (<value>)`; an unknown episode ends on
the next reading and says `read again at <time> (<value>)`
([§FS-021-monitors.14.1](functional-spec/FS-021-monitors.md#141-a-drop-ends-after-recover_after)). Work still running on a
recovered monitor is the runtime's to finish or cancel. When work laid on a
matter ends, the next plain refresh reads that monitor at once, so a fix is
confirmed when it lands; if the monitor is still down, the matter resurfaces
as `still down after its work ended` and is offered work again
([§FS-021-monitors.15](functional-spec/FS-021-monitors.md#15-work-ended-still-down)).

### 14.6 The commands

`M` opens the Monitors page from any screen, and `ephor monitors` prints the
same page ([§FS-021-monitors.21.1](functional-spec/FS-021-monitors.md#211-ephor-monitors-is-the-page-as-a-table)):

```
ephor — monitors   1 down · 0 unknown · 0 failing · 0 warn · 1 ok · 1 KPIs   window 7d · refreshed 4m ago

  widget                    value  every  health  since  change    condition
✖ Line coverage             79.2%  daily  down    2d 4h  ▾ 1.3 pt  healthy ≥ 80% · src/ is 71%
● Releasable                yes    10m    ok      12d    no drops  healthy when yes
◆ Lines of code             1200   1h     KPI     —      ▴ 40      KPI

  change: over the window, or over the last 24 readings when those reach further back
```

The header counts each monitor once, by what its row shows, and adds
`overdue` when the watch itself fell behind. Each project's rows go worst
first, and the projects by their worst row. `health` is the health in one
word, with the page's health column beside it where that says more,
`unknown (overdue 4h)` or `ok (parked 30m)`, and `since` is how long that
health has held. A value that no longer holds, or that ephor no longer reads, shows as `—`. On a terminal the
glyph and the health take their rank's colour and the change its `better`'s;
the glyph and the strip say the same in shape. A title past 25 characters is
clipped with `…`. With no monitors at all the page
says `no monitors — ephor guide monitors says how to declare one`, and a
project named with `--project` that has none says so.

```bash
ephor monitors                              # every watched project, the last week
ephor monitors --project widget --window 30d
ephor monitors --check                      # exit 4 while a status is down or unknown
ephor monitors show widget/coverage         # one monitor in detail
ephor monitors show widget/coverage --json  # the published `monitor` view
```

- `--window` is `6h`, `1d`, `7d`, `30d`, `90d` or `1y`, and defaults to `7d`;
  it is the page's `w` key spelled as an argument. The strip and the change
  cover the window, or the last 24 readings when those reach further back,
  and the history is drawn under today's condition, so a bound you moved
  redraws the past rather than leaving it judged by the old one
  ([§FS-021-monitors.18.9](functional-spec/FS-021-monitors.md#189-history-is-drawn-under-todays-condition)).
- `--project` narrows the page, and the scope selectors (`--org`, `--tag`,
  `--workspace`) narrow it as they narrow every reading of a set of projects.
- `--check` exits `4` when any status on the page is down or unknown,
  overdue included, so a build step can fail on a dropped monitor. A KPI never
  counts, and neither does a monitor not yet read whose first grace has not
  ended ([§FS-021-monitors.21.2](functional-spec/FS-021-monitors.md#212---check-turns-down-and-unknown-into-an-exit-code)).
- `ephor monitors show <project>/<id>` is the detail view: the health and
  since when, the value, the condition and the home each part came from, the
  cadence and freshness, the hold, the points a repository hands over, every
  reading in the window, the episodes and the matter, or why there is none.
  It is about one monitor, so it refuses the scope selectors, and the page's
  own flags written before `show` rather than after it, and an id the
  project does not have is refused with the ids it has
  ([§FS-021-monitors.21.3](functional-spec/FS-021-monitors.md#213-ephor-monitors-show-is-the-detail-view)).

Neither command fetches, runs a monitor or writes anything: they read the
store and the cache, and reading is refresh (§4.1). `--json` prints the
published `monitors` and `monitor` views (`ephor schema views`), which carry
each monitor's value, health, cadence, freshness, condition with its homes
and the site's overrides, and matter
([§FS-021-monitors.21.5](functional-spec/FS-021-monitors.md#215-the-machine-forms)).

The store lives under `~/.local/state/ephor/monitors/<project>/`, and
`ephor doctor` reports its size and each monitor that was overdue before its
own refresh read it. Deleting it is allowed and costs the history, as §1.3
says.

### 14.7 The page and its keys

`M` opens the Monitors page over whatever screen you are on, and `M` or `Esc`
closes it back to that screen
([§FS-021-monitors.18.1](functional-spec/FS-021-monitors.md#181-m-opens-it-from-any-screen)),
the operations board and the burn page included, which then close back to
where they opened. `;` or `$` from the page replaces it instead, and closing
that comes back to where the page opened.

The header is the one `ephor monitors` prints. While the page is open it
takes its reading again from the store and the cache once a minute, so the
feed's age and each health's duration move as Waiting's do; it reads no
monitor, a file monitor included, which only a refresh reads
([§FS-021-monitors.22](functional-spec/FS-021-monitors.md#22-what-this-version-leaves-out)).
On a screen too narrow for it,
the title bar keeps the title and a refresh in flight, and the counts, the
window and the feed's age are said above the first project. A footer too long
for the screen goes on to the next line rather than off the edge.

Each row is the glyph, the title, the value, the cadence, the condition with
the sample's `detail`, the strip of the last 24 cells, the change, the health
and the matter
([§FS-021-monitors.18.4](functional-spec/FS-021-monitors.md#184-the-columns)).
The glyph and the health take their rank's colour, each cell of the strip its
own health's, and the change its `better`'s; a boolean's strip is its health,
tall while ok and low while down, so the page reads without colour. A row too
wide for the screen goes on to a second line rather than leaving a column out:
the condition first, and on a narrower screen the strip and the change with
it, a long condition wrapped. Titles are clipped past 25 characters, as
`ephor monitors` clips them, and the strip's heading says `last 7d or 24
readings` where a monitor's last 24 readings reach further back than the
window.

| Key | Does |
|---|---|
| `M` | open the page from any screen; again to close |
| `j` `k`, arrows | move |
| `g` `G` | first / last |
| `f` `b`, PageDown/PageUp | page |
| `Enter` | the row's detail view |
| `w` | cycle the window — `6h` → `1d` → `7d` → `30d` → `90d` → `1y` |
| `r` | refresh the row's project and read every monitor of it now, beneath the screen |
| `o` | open the row's `url` in the browser |
| `p` | process the row's open matter, as `Enter` does on Waiting |
| `Esc` `h` `q` | back to where you were |

`r` is `ephor refresh PROJECT --monitors-now`, run the way the inbox's `r`
runs a refresh: the header says `Refreshing widget --monitors-now (1/1)…`,
every key still answers, and the page is read again when the run lands. `p`
processes in place
([§FS-021-monitors.18.10](functional-spec/FS-021-monitors.md#1810-keys)): it
opens the processing screen Waiting's `Enter` opens, over the matter the
matter column names, and `Esc` there, or a move confirmed, comes back to the
Monitors page rather than to Waiting. The screen is about that one matter: its
title counts none of Waiting's new rows, it has no `n`, and its footer says
`esc monitors`. On a row with nothing to process it says
why, in the words of the detail view's matter line: a KPI is never a matter, a
failing monitor drops only after its hold, and overdue is the watch's own
failure. A running matter is shown on Waiting, a dismissed one comes back if
its monitor moves, a finished one waits for the next drop, and a matter not
yet in the feed arrives with the next refresh.

**The detail view** (`Enter`) is the one `ephor monitors show` prints, titled
`ephor — monitors › widget › Line coverage` with its window and the feed's
age
([§FS-021-monitors.19](functional-spec/FS-021-monitors.md#19-the-detail-view)).
Its health, facts and matter line come first, then the chart: the span with
labelled axes, a number's y axis in round numbers of its unit, today's
`healthy` bound drawn across it in red and `warn` in amber, each stretch of
line in the worse health of the two readings it joins, and a gap where a
read failed. A boolean and a level are drawn as steps, holding each reading
until the next, because a line drawn straight from `no` to `yes` would show
values nobody read; the hold keeps the health of the reading it holds and
only the step takes the worse of the two, and the y axis names their states,
the healthy one or a level's best on top, as the strip draws it tallest. A
series drawn by `x` labels names its first and last points under the axis,
and the middle one only where a point stands there. Under the chart is the
strip of health, one cell for each column of the chart over the same span,
so a flip on the chart sits over the cell that turns; then the change, the
reading the cursor is on, the bounds the threshold lines stand for, and the
episodes, the readings and the points the repository supplied, each said in
full and wrapped on a narrow screen.

| Key | Does |
|---|---|
| `←` `→` | move the chart's cursor to the previous / next reading |
| `[` `]` | the previous / next monitor in the page's order |
| `w` `r` `o` | as on the page; a series drawn by `x` labels has no window to cycle |
| `p` | process the matter in place, as on the page |
| `j` `k`, `↑` `↓`, `f` `b`, `g` | scroll |
| `Esc` `h` `q` | back to the page |
| `M` | close the page |

---

## 15. Time — what is due, and by when

The feed is built to say what moved, and a deadline is the one thing that
comes due without anything moving: the issue that must ship on Thursday looks
on Thursday exactly as it did on Monday. So a matter may carry a **soft
deadline**, the time by which it should be done, and a **hard deadline**, the
time by which it must be. ephor says for itself when one passes or comes near,
and lists what is due in time order, in `ephor timing` and on the Timing page
([§FS-022-deadlines](functional-spec/FS-022-deadlines.md#fs-022-deadlines-a-matter-may-carry-a-soft-and-a-hard-deadline-and-what-is-due-is-a-reading-of-its-own)).

Every example in this chapter is read at 10:00 on 4 December 2026, on a clock
an hour ahead of UTC, so that moment is `2026-12-04T09:00:00Z`.

### 15.1 Two deadlines

A matter carries at most one soft and one hard deadline, each a moment in
time to the second, and either may be absent: a matter may have only a hard deadline, only a
soft one, or both. Neither implies the other, and the two are not checked
against each other, so a soft deadline that falls after the hard one is read as
stated; where you set such a pair, the answer says so (§15.5).

**A finished matter has no deadline** ([§FS-022-deadlines.1](functional-spec/FS-022-deadlines.md#1-two-deadlines)). Once the work is
closed, merged or done, its deadlines mark nothing, bring nothing back and
count for nothing. What you set for it is kept all the same, and
`ephor timing --all` lists it as ended.

### 15.2 Who states one

Two voices may speak about a matter's deadline: the source that reported the
matter, and you. They are kept apart, so every surface can say whose word a
deadline is, and they meet only where a deadline is read
([§FS-022-deadlines.2](functional-spec/FS-022-deadlines.md#2-who-states-one)).

**A source states it under two keys**, `soft_deadline` and `hard_deadline`.
Each is a string: an RFC 3339 instant with its offset,
`2026-12-05T23:59:59+01:00`, or a bare date, `2026-12-16`, which means
23:59:59 UTC that day — a source has no clock of yours to mean, so its bare
date is read in UTC ([§FS-022-deadlines.2.1](functional-spec/FS-022-deadlines.md#21-a-source-states-it-under-two-keys)). Either is written in full, as yours is
(§15.5), and a time without an offset does not read. A key the source did not
report is silence, not a statement that the matter has none. The sources that
say them:

- **A forge reached out of process** (§11.1), as two optional fields of an
  issue or a pull request in its answer; `ephor schema forge` prints the shape
  ([§FS-001-forge-interface.1](functional-spec/FS-001-forge-interface.md#1-capabilities)).
- **`github-issues`, `github-prs` and `github-threads`**, from the due date
  of the milestone the issue or pull request sits in, read as its hard
  deadline unless the block says `"milestone_due": "soft"`, or `"off"` to read
  none (§5.1). `milestone <title>` goes with it as the reason, and
  `ephor timing` names it on the row (§15.5).
- **A task store**, in the block its plan's frontmatter keeps about a task
  (§4.2.5). The values stay in `meta` too, so a selector already keying off
  them keeps matching ([§FS-006-project-interface.7](functional-spec/FS-006-project-interface.md#7-the-projects-own-tasks-are-read-where-they-live)):

  ```markdown
  ---
  metadata:
    tasks:
      3:
        soft_deadline: "2026-12-04T07:00:00+01:00"
        hard_deadline: "2026-12-16"
  ---
  ```

- **A `custom-status` command**, in a matter's `data` in the answer it writes
  to `$EPHOR_ANSWER` (§4.2.6), whose keys are carried on the matter as the
  command wrote them ([§FS-006-project-interface.4](functional-spec/FS-006-project-interface.md#4-the-answer-envelope)):

  ```json
  { "v": 1,
    "matters": [ { "key": "release:1.4.0", "title": "Cut 1.4.0", "state": "open",
                   "data": { "hard_deadline": "2026-12-18T12:00:00Z" } } ] }
  ```

**A source may say why**, beside either deadline, under `soft_deadline_reason`
or `hard_deadline_reason`, in its own few words; a forge out of process gives
`deadline_reason` on the issue or pull request, for every deadline it states
there. `ephor timing` repeats a reason after the row while its deadline, the
source's, is in force, and not once your word replaces that deadline
([§FS-022-deadlines.2.1](functional-spec/FS-022-deadlines.md#21-a-source-states-it-under-two-keys)).

**A value that does not read is dropped; the matter is not.** `ephor timing`
says it after its table (§15.5), and a task store's refresh notes it as it
notes a dropped key, naming the task, the key and the text, and saying what
would read: `write an instant with its offset (2026-12-10T17:00:00Z) or a date (2026-12-10)`.
The name `deadline` is ephor's own, where it says what is in force (§15.8): a
report's own key of that name is not read, not carried, and never shown as
though ephor had said it, and the answer's schema says so of `data`.

**You set one** with `ephor deadline` (§15.5) or `D` on a row (§15.6). What
you set is kept on this machine (§15.7), and never written to the source or
into the project: it is your word about your own work, and a forge field it
would overwrite may be somebody else's ([§FS-022-deadlines.2.2](functional-spec/FS-022-deadlines.md#22-the-reader-sets-it)).

**Your word stands, deadline by deadline** ([§FS-022-deadlines.2.3](functional-spec/FS-022-deadlines.md#23-the-readers-word-stands-deadline-by-deadline)). Where you
have set a deadline it stands over anything the source says about that
deadline, and the source's word is still shown beside it. The two are judged
apart: setting the hard deadline leaves the source's soft one standing. Two
words take a deadline back rather than set one:

- **`none`** sets aside what the source states. It is kept with the time the
  source stated, and holds only while the source keeps stating exactly that
  time: a source that moves its date has said something new, and is heard
  again, because staying deaf to a source that moved its date is how a
  deadline gets lost ([§FS-022-deadlines.2.4](functional-spec/FS-022-deadlines.md#24-none-sets-aside-what-the-source-said-until-it-says-another-time)). Where the source states no such
  deadline there is nothing to set aside, and `none` clears yours instead.
- **`clear`** takes your word back, and the source's stands again.

**Where several reports are one matter, the earlier time stands**, deadline by
deadline, whichever report gives the row its key: the earlier time is the one
that can be missed. A value that does not read loses to one that does, and a
reason goes with its own deadline, so a row never names a milestone whose date
is not the one in force
([§FS-022-deadlines.2.5](functional-spec/FS-022-deadlines.md#25-where-several-reports-are-one-matter-the-earlier-time-stands)).

### 15.3 Where a deadline stands

What is in force for an unfinished matter stands, at any moment, in exactly one
of four places, judged in this order ([§FS-022-deadlines.3](functional-spec/FS-022-deadlines.md#3-where-a-deadline-stands)):

| Standing | Holds when | Its deciding time |
|---|---|---|
| hard deadline passed | the hard deadline is now or earlier | the hard deadline |
| hard deadline near | the hard deadline is ahead, and at most `deadline_near` away | the hard deadline |
| soft deadline passed | neither of the above, and the soft deadline is now or earlier | the soft deadline |
| ahead | otherwise | the earliest deadline still ahead |

A matter whose hard deadline is near or has passed is **pressing**; one in any
standing but ahead is **due**. A matter with no deadline in force, and a
finished one, has no standing. A soft deadline that is near does nothing: it is
a reminder to yourself, and its passing is the reminder.

**Near is one length for the site**: `defaults.deadline_near` in `status.json`
(§4), a whole number and `h`, `d` or `w`, `3d` where you say nothing
([§FS-022-deadlines.3.1](functional-spec/FS-022-deadlines.md#31-near-is-the-sites-length)). `"0h"` means a hard deadline is never near, only
passed. Anything else is refused when the configuration loads:
`defaults.deadline_near '3 days' is not a length ephor reads: write a whole number and h, d or w, such as 3d`.

### 15.4 What a crossing does, and what it never does

Three moments in a deadline's life are **crossings**: the soft deadline
passing, the hard deadline coming near, `deadline_near` before it and never
where that is `0h`, and the hard deadline passing ([§FS-022-deadlines.4](functional-spec/FS-022-deadlines.md#4-what-a-crossing-does)). A
crossing belongs to the deadline it is about and is told apart by that
deadline's time, so a deadline moved to a new time crosses again. Once the
hard deadline has passed it is no longer coming near, so lengthening
`deadline_near` does not bring back a passing you put away.

**It brings the matter back, and says why.** A matter you have read is unread
again when a crossing fires that you have not put away, and its row names the
most severe one: `⟳ the hard deadline passed`, `⟳ the hard deadline is near`
or `⟳ the soft deadline passed`. Where the matter also moved, what moved is
the reason the row gives. A matter you never read is unread already, and needs
no reason ([§FS-022-deadlines.4.1](functional-spec/FS-022-deadlines.md#41-it-brings-the-matter-back-and-says-why)).

**A pressing matter reads as waiting.** Its row carries the `!` a matter
awaiting your answer carries on the overview, and `← needs response` after its
title in `ephor feed` and `ephor status <project>`, for as long as it presses,
put away or not. An unread one is counted with what needs a response in
`ephor status`, and `ephor status --check` exits `4` for it as it does for an
unread matter that needs a response ([§FS-022-deadlines.4.2](functional-spec/FS-022-deadlines.md#42-a-pressing-matter-reads-as-waiting)). It does
not become a matter that needs a response: that is the source's fact about the
conversation, and a selector's `awaits` and the answer offered on a
conversation keep reading the source's fact and nothing else.

**Marking it read puts it away until the next crossing.** `m`, or
`ephor mark-read`, puts away every crossing that has fired, on any row that is
a matter, one no project claims included, and the next one brings the matter
back. It stays where time is the subject: on the Timing
page, in `ephor timing` and its `--check`, and in Waiting's count. Putting a
reminder away is not doing the work ([§FS-022-deadlines.4.3](functional-spec/FS-022-deadlines.md#43-putting-it-away-lasts-until-the-next-crossing)).

What you have read is kept by the matter's id alone, across every project. So
where two projects report a matter under one id, marking it read in either
marks it read in both, and puts away the crossings of the project marked last.
Once the two carry different deadlines, as they may after you set one for one
project's matter (§15.5), putting a crossing away in one brings the other
project's back. That is a known limit, not a feature.

What a crossing never does:

- **It is not movement.** It changes nothing a source said: the matter's
  activity time is not touched, no work about it goes stale or reopens, a
  decision that it needs no work is not lifted, and the order of `ephor feed`
  is the same ([§FS-022-deadlines.4.4](functional-spec/FS-022-deadlines.md#44-a-crossing-is-not-movement)).
- **It starts no work, unless a recipe asks.** Nothing is laid or run because
  a deadline came ([§FS-022-deadlines.4.5](functional-spec/FS-022-deadlines.md#45-nothing-runs-because-a-deadline-came)). A recipe whose selector names
  `deadline` (§8.3) is how you ask, and where it runs unattended, it is the
  recipe that asked:

  ```json
  { "id": "implement",
    "when": { "kinds": ["issue"], "roles": ["author"], "deadline": { "hard": "3d" } },
    "branch": "fix/issue-{number}",
    "autorun": true,
    "dispatch": "1h",
    "brief": "Do {title} on {branch}, in {workspace}. It must be done by {hard_deadline}." }
  ```

  *an issue of yours whose hard deadline is three days away or less, or has
  passed.* A sweep takes the first recipe that applies (§8.3), so ask in the
  `when` of the recipe that would take the matter anyway — here a configured
  `implement`, which replaces the shipped one by reusing its id — rather than
  in a new recipe further down the list, which a sweep never hands a matter a
  recipe above it takes. `ephor work offers --item <id>` says why a matter was
  passed over.

### 15.5 The commands — `ephor timing` and `ephor deadline`

```bash
ephor timing [PROJECT] [--org ORG] [--all] [--check] [--json]
ephor deadline <ID> [--project <PROJECT>] [--soft <WHEN>] [--hard <WHEN>] [--json]
```

**`ephor timing`** lists every matter with a deadline in force, grouped by
where it stands and in time order ([§FS-022-deadlines.6](functional-spec/FS-022-deadlines.md#6-the-timing-reading)). It reads the cached
feeds and your deadlines, fetches nothing and writes nothing, and a project
named and the scope selectors narrow it as they narrow `ephor monitors`
([§FS-011-command-line.14](functional-spec/FS-011-command-line.md#14-what-is-due-as-a-table-and-a-deadline-set-by-name)):

```
ephor — timing   3 due · 5 with a deadline · near is 3d

hard deadline passed
  2d ago    hard  Dec 1 17:00   ephor         issue   agent-grounds/ephor#412 Ship the release notes  · soft passed 9d ago  (yours)
            github-issues:agent-grounds/ephor#412
hard deadline near
  in 38h    hard  Dec 5 23:59   grund         pr      Read front matter as a declaration
            github-prs:agent-grounds/grund#1046
soft deadline passed
  3h ago    soft  Dec 4 07:00   rhei          task    Move the pin  · hard in 13d
            rhei:pins.3
ahead
  in 6d     soft  Dec 9 23:59   fissile       issue   agent-grounds/fissile#88 Count generated files apart  (yours)
            github-issues:agent-grounds/fissile#88
not in the feed
  in 10d    hard  Dec 13 23:59  ephor         issue   agent-grounds/ephor#377 Retire the old reader  (yours)
            github-issues:agent-grounds/ephor#377
set aside
  in 11d    hard  Dec 14 15:19  grund         issue   agent-grounds/grund#990 Retire the compat path
            github-issues:agent-grounds/grund#990

note: rhei:pins.7 states a hard deadline ephor cannot read: 'next tuesday'
```

The header counts what is due and what has a deadline, and says the site's
near. With nothing to list it says `ephor — timing   no matter has a deadline`.
The groups come in the order of the standings, then `not in the feed`, each
under its heading, and inside a group the earliest deciding time comes first,
the id breaking a tie ([§FS-022-deadlines.6.1](functional-spec/FS-022-deadlines.md#61-rows-and-their-order)). A row says how long is left or
how long ago it was — in minutes under an hour, in hours under two days, then
in days — which deadline decides, its time on this machine's clock, the
project, the kind and the title; an issue's title begins with its key, as on
every row of the feed. What is left is rounded up, so the deadline falls within
the time the row names: two days and 23 hours away is `in 3d`, 35 hours and 20
minutes away `in 36h`. How long ago is rounded down, `2d ago` until three days
have passed, and under a minute after it is `now`. After the title come the other deadline,
where both stand, `(yours)` where the deciding deadline is your word, and why
the source states a deadline of its in force, where it says: a deadline from a
GitHub milestone ends its row with `· milestone v0.9`, and `--json` carries it
as `reason` (§15.2). The matter's id is on the line below, dim on a terminal.

`not in the feed` is a deadline you set on a matter no watched feed reports any
more (§15.7). It is judged from your word alone, and listed until
`recent_days` after the latest of its times passed. A deadline you keep for a
project the site no longer watches is listed there too, its project named on
the row, by the reading over every watched project; a reading narrowed to
projects, by naming one or by `--org`, `--workspace` or `--tag`, lists the
deadlines of those projects and of no other
([§FS-022-deadlines.5.3](functional-spec/FS-022-deadlines.md#53-a-matter-that-leaves-the-feed-keeps-its-entry)).

`set aside` is a deadline you set aside with `none` (§15.2): in force nowhere,
so no row is about it, and listed after the rows so you can find it and take
it back with `clear`. Each line is laid out as a row is, with the time the
source states and how long until or since it. A matter in the feed is listed
while its source still states the time you set aside, a finished one only with
`--all`; one that left the feed is listed by the time you set aside, for as
long as its row would be. It is neither counted nor due
([§FS-022-deadlines.6.5](functional-spec/FS-022-deadlines.md#65-what-the-reader-set-aside)).

- **`--all`** adds the `ended` group: finished matters that carry a deadline,
  and your entries past that window. Nothing else changes
  ([§FS-022-deadlines.6.2](functional-spec/FS-022-deadlines.md#62---all)).
- **`--check`** prints the same table and exits `4` where a row is hard
  deadline passed or hard deadline near, whether or not you have put the
  crossing away, and `0` otherwise: the code `ephor monitors --check` gives a
  status that is down ([§FS-022-deadlines.6.3](functional-spec/FS-022-deadlines.md#63---check)).
- **A value a source stated that does not read** is said after the table, on
  standard output, one `note:` line each ([§FS-022-deadlines.6.4](functional-spec/FS-022-deadlines.md#64-what-a-source-said-that-does-not-read)).
- **What you set aside** comes after the rows, under `set aside`, and under
  `set_aside` in `--json`, absent where nothing is.
- **`--json`** is the same reading, in the published `timing` view
  (`ephor schema views`). `source` is there only where your word stands over a
  time the source states, or sets it aside, and carries what the source says:

  ```jsonc
  { "now": "2026-12-04T09:00:00Z", "near": "3d",
    "counts": { "hard_passed": 1, "hard_near": 1, "soft_passed": 1, "ahead": 1 },
    "rows": [ { "id": "github-issues:agent-grounds/ephor#412", "project": "ephor", "kind": "issue",
                "title": "agent-grounds/ephor#412 Ship the release notes", "url": "https://github.com/agent-grounds/ephor/issues/412",
                "group": "hard-passed", "deciding": "hard", "at": "2026-12-01T16:00:00Z",
                "left_seconds": -234000, "left": "2d ago",
                "soft": { "at": "2026-11-24T22:59:59Z", "by": "source" },
                "hard": { "at": "2026-12-01T16:00:00Z", "by": "reader" },
                "source": { "hard": "2026-12-20T22:59:59Z" }, "in_feed": true }
              /* and one object for each of the other four rows */ ],
    "unreadable": [ { "id": "rhei:pins.7", "project": "rhei", "which": "hard", "said": "next tuesday" } ],
    "set_aside": [ { "id": "github-issues:agent-grounds/grund#990", "project": "grund", "kind": "issue",
                     "title": "agent-grounds/grund#990 Retire the compat path", "url": "https://github.com/agent-grounds/grund/issues/990",
                     "which": "hard", "at": "2026-12-14T14:19:00Z", "left_seconds": 883140, "left": "in 11d", "in_feed": true } ] }
  ```

  A row's `group` is `hard-passed`, `hard-near`, `soft-passed`, `ahead`,
  `not-in-feed` or `ended`.

**`ephor deadline`** sets, sets aside or clears one or both deadlines of the
matter whose feed id is `<ID>`, and at least one of `--soft` and `--hard` is
given ([§FS-022-deadlines.7](functional-spec/FS-022-deadlines.md#7-setting-one)). It writes your deadlines and nothing else.
`<WHEN>` is one token, and `ephor deadline --help` lists its forms
([§FS-022-deadlines.7.1](functional-spec/FS-022-deadlines.md#71-how-a-time-is-written)):

| Written | Means |
|---|---|
| `2026-12-10` | 23:59:59 that day, on this machine's clock |
| `2026-12-10T17:00` (or `T17:00:00`) | that time, on this machine's clock |
| `2026-12-10T17:00:00Z`, `2026-12-10T17:00:00+01:00` | that instant |
| `3d`, `+3d`, `12h`, `2w`, `90m` | that long from now |
| `none` | set aside what the source states (§15.2) |
| `clear` | take your word back |

Your bare date is the end of that day where you are, where a source's is the
end of that day in UTC. Every form is written in full: a four-digit year, and
the month, the day, the hour, the minute and the second in two digits each,
with no 60th second, in the years 0001 to 9999. A length takes one `+` at most
and lands on a whole second; `-3d` is read as the value it is, not as an
option, and refused. Anything else is refused, naming every form that reads:
`'tomorrow' is not a time ephor reads: write a date (2026-12-10), a date and time (2026-12-10T17:00), an instant with its offset, a length from now (3d, 12h, 2w), none or clear`.
A time the clock skips, in the hour a change to summer time leaves out, is
refused the same way, naming the gap, and one it passes twice takes the
earlier. Even at the very edge of a change a time is read as the clock shows
it: in Berlin, `2027-03-28T02:00`, the first minute the clock skips, is
refused, and `2027-10-31T03:00`, the first after the hour it repeats, is
`02:00:00Z` and not an hour earlier. A time already past
is accepted, and the answer says how long ago it was.

It answers with one sentence, the one `D` puts on the status line, with times
on this machine's clock; where both flags are given, both are said, soft
first. `--json` prints it as an `outcome`:

```console
$ ephor deadline github-issues:agent-grounds/ephor#412 --hard 2026-12-10
hard deadline of 'agent-grounds/ephor#412 Ship the release notes' set to Dec 10 23:59 (in 7d); the source says Dec 20 23:59
$ ephor deadline github-issues:agent-grounds/ephor#412 --soft none --json
{
  "ok": true,
  "says": "soft deadline of 'agent-grounds/ephor#412 Ship the release notes' set aside; the source says Nov 24 23:59, and will be heard again if it says another time"
}
$ ephor deadline rhei:pins.3 --soft 2d --hard 2026-12-12T17:00
soft deadline of 'Move the pin' set to Dec 6 10:00 (in 2d); the source says Dec 4 07:00; hard deadline of 'Move the pin' set to Dec 12 17:00 (in 9d); the source says Dec 17 00:59
$ ephor deadline github-issues:agent-grounds/fissile#88 --soft clear
your soft deadline of 'agent-grounds/fissile#88 Count generated files apart' cleared; it has none now
```

The task's `hard_deadline: "2026-12-16"` is a source's bare date, so it is the
end of that day in UTC, which this clock reads as `Dec 17 00:59`. Every answer
([§FS-022-deadlines.7.2](functional-spec/FS-022-deadlines.md#72-what-is-refused-and-what-is-said)):

| Case | Answer |
|---|---|
| the id names no matter in the feed and no deadline kept | refused: `no matter '<id>' in the feed, and no deadline kept for it`; with `--project`, `no matter '<id>' in the feed of <project>, and no deadline kept for it` |
| the id names a matter in more than one project, or more than one project keeps a deadline under it, and no `--project` says which | refused: `'<id>' names a matter in alpha and in beta; say which with --project alpha or --project beta` |
| the matter is not in the feed, and a deadline is kept for it | only `clear` is taken; anything else: `'<title>' is not in the feed; its deadline can only be cleared` |
| the matter is finished | only `clear` is taken; anything else: `'<title>' is finished, and a finished matter has no deadline` |
| a time | `soft deadline of '<title>' set to Dec 8 23:59 (in 5d)`, then `; the source says Dec 20 23:59` where the source states another time, then `; the soft deadline is after the hard one` where it is |
| `none`, and the source states one | `hard deadline of '<title>' set aside; the source says Dec 20 23:59, and will be heard again if it says another time` |
| `none`, and the source states none | `the source states no hard deadline for '<title>'; yours was cleared`, or `; there was nothing to clear` |
| `none`, and what the source states does not read | `the source states a hard deadline ephor cannot read ('next tuesday') for '<title>'; there is nothing to set aside`, then `, and yours was cleared` where you had set one |
| `clear` | `your hard deadline of '<title>' cleared; the source's stands: Dec 20 23:59`, or `; it has none now`; on a finished matter `; '<title>' is finished, and a finished matter has no deadline` |

A refusal about a matter that exists is an answer that did not happen: the
sentence goes to standard error and the exit code is `1`, and under `--json`
it is `{"ok": false, "says": "…"}` on standard output, as for every refused move
(§12.4). An id that names nothing, or a matter in more than one project, is an
error, with the same exit code and the same `--json` shape. `ephor deadline` is
about the one matter it names, so it refuses the scope selectors.

**An id two projects report is refused, not guessed.** Two projects may each
report a matter under one id, as two status scripts that both say
`release:notes` do, and each project keeps its own deadline for it (§15.7).
`ephor deadline` then sets neither, names the projects, and `--project` says
which ([§FS-022-deadlines.7](functional-spec/FS-022-deadlines.md#7-setting-one)):

```console
$ ephor deadline release:notes --hard 5d
ERROR: 'release:notes' names a matter in alpha and in beta; say which with --project alpha or --project beta
$ ephor deadline release:notes --project beta --hard 5d
hard deadline of 'Beta release notes' set to Dec 9 15:20 (in 5d)
```

`D` never needs the word: the row it is asked on is one project's matter, and
the move is made on that one.

### 15.6 The Timing page, and `D`

`T` opens the Timing page from every screen, and `T` or `Esc` closes it, back
to the screen it was opened over ([§FS-022-deadlines.8](functional-spec/FS-022-deadlines.md#8-the-timing-page)). Opened over the board,
the burn page or the Monitors page it takes that page's place, so closing it
comes back to the screen that page was opened over. It shows the timing
reading as `ephor timing` prints it, under the same header, with the id lines
left out. It reads again when it is opened, your deadlines included, so one
set with `ephor deadline` in another terminal is there; after a `D`; after a
refresh lands; when the next crossing comes, even under the Monitors page; and
once a minute, so how long is left ages while you look, and a deadline that
passes while it is open is seen to pass. The cursor moves over the rows and
the lines of what you set aside. Moving it scrolls the page so the heading of
its group is in view on a group's first row, and the notes after the table on
the last row; on a terminal too short for that, the cursor's row stays in view
where it is.

| Key | Does |
|---|---|
| `T` | open the page from any screen; again to close |
| `j` `k`, arrows | move |
| `Enter` | open the matter, as the overview does, and `Esc` from it comes back to the page with the cursor on the same row; a row not in the feed says `not in the feed; D, then hard clear or soft clear, takes its deadline away` |
| `D` | set, set aside or clear the row's deadline |
| `r` | fetch what the sources have now, as on the overview; the page reads again when it lands |
| `Esc` | back to where you were |

**`D`** asks for the deadline of the matter on the row under the cursor: on
the overview, on Waiting's rows that are a matter, and on the Timing page
([§FS-022-deadlines.8.2](functional-spec/FS-022-deadlines.md#82-d-on-any-row-that-is-a-matter)). The prompt is titled `deadline of <title>`, opens
holding what is in force, each time written on your clock so that it reads
back as the same instant — `hard 2026-12-10` for the end of a day,
`soft 2026-12-08T17:00`, both pairs where both stand — and `none` for a
deadline you set aside, `hard none`, so that `hard clear` written over it
takes the setting-aside back. A time your clock passes
twice is written with its offset where its second pass is meant,
`soft 2027-10-31T02:30:00+01:00`. On a row not in the feed it opens holding
`hard clear`, `soft clear` or both, for what is kept, since clearing is the one
change such a row takes. It reads one line of one or two pairs, `soft <when>`
and `hard <when>`, in either order, each `<when>` written as for
`ephor deadline`. Its hint says so, and fits an 80-column terminal:

```
soft|hard <when>   2026-12-10 · 2026-12-10T17:00 · 3d · none · clear
```

**A pair sent as it opened is not your word.** It is left out of what is set,
so `Enter` on the line unchanged says `nothing changed` and writes nothing: a
deadline the source states stays the source's, to be heard again when the
source moves it, and a crossing you put away stays put away. Add a pair to
the line, and only that pair is set. `hard clear soft 2026-12-08` takes back
your hard deadline and sets the soft one. A line that does not read opens the
prompt again with the line kept, and says why on the status line:
`'friday' is not a deadline ephor reads: write soft <when>, hard <when> or both`
for a line that is not pairs, and the `<WHEN>` refusal above for a time that
does not read, `hard friday` among them. The answer is the sentence
`ephor deadline` prints, on the status line.

### 15.7 Where your deadlines are kept

What you set is kept in one file, `deadlines.json`, in ephor's data directory:
`$XDG_DATA_HOME/ephor/deadlines.json`, else
`~/.local/share/ephor/deadlines.json` ([§FS-022-deadlines.5](functional-spec/FS-022-deadlines.md#5-the-readers-deadlines-are-kept-on-this-machine)). It is the site's,
like the rest of your configuration, and never in a project. Each entry is
kept under its project and the matter's key, so two projects that report one
id keep a deadline each, with what the matter was called when the entry was
last written, so it can be listed after the matter's row is gone. After
the first two answers of §15.5 the entry they wrote reads as below; the
entries behind the table's other `(yours)` rows are kept beside it, and left
out here:

```json
{
  "version": 1,
  "matters": {
    "ephor": {
      "github-issues:agent-grounds/ephor#412": {
        "subject": "Issue\u0000agent-grounds/ephor#412",
        "kind": "issue",
        "title": "agent-grounds/ephor#412 Ship the release notes",
        "url": "https://github.com/agent-grounds/ephor/issues/412",
        "soft": {
          "none": "2026-11-24T22:59:59Z"
        },
        "hard": {
          "at": "2026-12-10T22:59:59Z"
        },
        "set_at": "2026-12-04T09:00:00Z"
      }
    }
  }
}
```

`none` is kept with the time it set aside. A reading never writes the file,
and neither does a refresh. A write takes the file's lock, reads it again and
replaces it whole, the new file on the disk before it takes the old one's
place, so two writers at once do not erase each other's entries and a crash
leaves one file or the other. An entry a write leaves with neither deadline is
dropped. Nothing else prunes the file:

- **An entry follows its matter when the row's key changes.** Where several
  reports are one matter, the row carries the key of the fuller report, which
  can change between refreshes; an entry is found among its project's entries
  by the matter's key, else by the subject the reports share, and the next
  write files it under the row's
  current key ([§FS-022-deadlines.5.2](functional-spec/FS-022-deadlines.md#52-an-entry-follows-its-matter-when-the-rows-key-changes)).
- **A matter that leaves the feed keeps its entry**, because absent is not
  gone. It is listed `not in the feed` until `recent_days` after the latest of
  its times passed, and by `--all` after that, and the one change it takes is
  `clear` ([§FS-022-deadlines.5.3](functional-spec/FS-022-deadlines.md#53-a-matter-that-leaves-the-feed-keeps-its-entry)). So does an entry for a project the site no longer
  watches: the reading over every watched project lists it the same way, its
  project named.

**It is in the data directory because it is the only copy**
([§FS-022-deadlines.5.1](functional-spec/FS-022-deadlines.md#51-in-the-data-directory-because-they-are-the-only-copy)). A deadline you typed is in no source and cannot be
fetched again, so it is not kept in the state directory, which is safe to
delete (§1.3). Which crossings you put away is your read state, and stays in
`seen.json` with the rest of it, so deleting the state directory brings back
crossings already seen and never loses a deadline. Deleting `deadlines.json`
loses every deadline you set.

**A file that does not read stops every reading, and names itself**
([§FS-022-deadlines.5.4](functional-spec/FS-022-deadlines.md#54-a-store-that-does-not-read-stops-the-reading-and-names-the-file)). A file that does not parse, or that says it was
written by a newer ephor, is refused with one sentence:

```text
Cannot read the deadlines kept at /home/you/.local/share/ephor/deadlines.json: it says version 2, and this ephor reads version 1. Nothing was changed; repair or move the file.
```

So is a file that cannot be reached: a link to a file that is not there, as on
a disk that is not mounted (`it links to <target>, which is not there`), a
data directory, or a directory above it, that is a link to nothing
(`<directory> links to <target>, which is not there`), a file where a
directory should be, or a data directory ephor may not search. Only a file
that is not there at all, in a directory that is there or that is not there
yet either, is a store with nothing in it, and a write to a store that cannot
be reached is refused with the same sentence and makes nothing. A refused file is never rewritten, truncated or
read past: a feed read without your deadlines would look quiet with them
silently gone, which is the failure the deadlines exist to prevent. A refresh
does not read the file, so it goes on, and so do `ephor failures --item` and
`ephor restart --item`, which find a matter's gate without its deadlines.
`ephor doctor` says the same sentence, and where the file reads, how many
deadlines it keeps and where, by the file's whole path: `deadlines   3 kept · /home/you/.local/share/ephor/deadlines.json`
(§4.3.1).

### 15.8 Where else a deadline shows

- **The row.** On the overview, in `ephor feed` and in `ephor status <project>`,
  a matter with a standing carries one phrase after its title —
  `hard deadline passed 2d ago`, `hard deadline in 2d`,
  `soft deadline passed 3h ago`, `soft deadline in 5d`, rounded as a row of
  `ephor timing` is (§15.5) — red where the matter is pressing, yellow where
  its soft deadline passed, and dim where it is ahead (§6.2). The colour ends
  without ending the bold of a row that waits.
- **The order.** On the overview, a category puts what waits first — a matter
  that needs a response, and a pressing one — and then what is due: hard
  deadline passed, hard deadline near, soft deadline passed, the earliest
  deciding time first. Everything else follows newest first, and a deadline
  ahead orders like none, because a date next month is no reason to read a
  matter before today's news ([§FS-003-feed-categories.6](functional-spec/FS-003-feed-categories.md#6-inside-a-category-what-waits-comes-first-then-what-is-due)). `ephor feed` keeps
  its order, newest first.
- **Waiting.** The overview line says `deadlines: 2 due` before it names the
  monitors, wherever something is due, and the footer offers `T timing`
  ([§FS-019-waiting.3](functional-spec/FS-019-waiting.md#3-the-header-and-the-overview-line), §6). `ephor waiting --json` carries the count by
  standing: `"deadlines": { "hard_passed": 1, "hard_near": 0, "soft_passed": 1 }`
  under `overview`.
- **The machine forms.** `ephor feed --json`, under each row's `raw.deadline`,
  and the `EPHOR_RAW` a summoned command is handed, under `deadline` at its
  top, carry what is in force and whose word it is, either deadline absent
  where none is in force, and the whole key absent where neither is
  ([§FS-022-deadlines.9](functional-spec/FS-022-deadlines.md#9-where-else-a-deadline-shows)):

  ```json
  "deadline": { "soft": { "at": "2026-12-08T23:59:59Z", "by": "source" },
                "hard": { "at": "2026-12-10T22:59:59Z", "by": "reader" } }
  ```

  It is written at every reading and never cached.
- **The work.** A brief may name `{soft_deadline}` and `{hard_deadline}`
  (§8.3), and a summoned command reads `EPHOR_SOFT_DEADLINE` and
  `EPHOR_HARD_DEADLINE` (§7.3): each the instant in force in RFC 3339, in UTC,
  and empty where there is none ([§FS-005-dispatch.8.2](functional-spec/FS-005-dispatch.md#82-the-deadline-in-force-is-carried-too)).
- **The doctor.** `ephor doctor` says how many deadlines are kept and where
  (§4.3.1).
