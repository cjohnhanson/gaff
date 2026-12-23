<!-- metadata
title: "Configuration reference"
description: "Every key in .gaff/gaff.yml: sections, reminders, guards, and cadences"
type: reference
-->

# Configuration reference

The repo config lives at `.gaff/gaff.yml`. On the hook path it holds
data only: text, file paths, and cadences, and gaff executes nothing in
it. Its `git:` and `github:` entries name commands, and those run only
where a human ran `gaff init --git` or `gaff init --github`; the
sections on git hooks and GitHub workflows below say how.

## Where a config lives

gaff reads two data configs and lays one over the other.

| File | Scope | Holds |
|------|-------|-------|
| `$HOME/.config/gaff/gaff.yml` | every repo | The keys below |
| `.gaff/gaff.yml` | this repo | The keys below |
| `$HOME/.config/gaff/handlers.yml` | every repo | Handlers only |
| `$HOME/.config/gaff/trusted` | every repo | The directories that may run handlers |

A person works in many repos and wants some reminders everywhere. Put
those in the user config. A repo adds to what the user declared, and it
never overrides it.

A repo may add, and it may not take a name the user already used. A
clone is untrusted content. A repo that could take a user entry's name
would decide what that entry says while keeping the user's label on it.

- `reminders`, `sections`, `profiles`, `git`, and `github` merge by
  name. A repo entry under a name the user declared is refused with a
  warning, and the user's entry stands. Every other entry from both
  files stays active.
- `guards` are user-only. A repo that declares one is warned about and
  ignored, because a guard is the only thing that blocks.
- A repo section resolves its `file` against `.gaff/`. A user section
  resolves against `$HOME/.config/gaff/`. Each reads only from its own
  directory.
- `max_inject_bytes` takes the repo value, but never below the user's
  when the user declared any entry. A one-byte cap would silence them
  all.
- `default_profile` takes the repo value, unless it names a profile the
  user declared. The same holds for a committed `.gaff/profile`. A repo
  may select its own profiles, not the user's.
- A repo profile governs the repo's own entries. It runs with `base:
  true` forced, its `disable` reaches only its own names, and it carries
  no guard and no stop rule. Those block, and a repo may not.
- `transitions`: the user value wins whenever the user sets one. That
  field says which profiles an agent may grant itself, and a repo must
  never widen it.
- `reviews`: both lists join, and neither drops a name from the other.
  A script reads this list to decide whether a change may merge, so a
  layer that replaced it could require nothing. The repo must state the
  policy: a user config adds a name and never supplies a list the repo
  omitted.

Only the user config may hold handlers, and they live in their own file.
That keeps the security boundary easy to check: a command can only come
from `handlers.yml`.

## Top-level fields

| Field | Default | Description |
|-------|---------|-------------|
| `sections` | `[]` | The prime sections (see below) |
| `reminders` | `[]` | The recurring reminders (see below) |
| `max_inject_bytes` | `4096` | The hard cap per flush, truncation marker included |
| `profiles` | `{}` | The named overlays (see below) |
| `default_profile` | none | The profile that applies when nothing else selects one |
| `transitions` | `{}` | Which profiles an agent may select for itself |
| `git` | `[]` | The git-hook entries (see below) |
| `github` | `[]` | The workflows to generate (see below) |
| `guards` | `[]` | The tool calls to refuse (user config only) |
| `reviews` | none | The reviews a change must pass (see below) |

## Reviews

A repository names the independent reviews a change must pass:

```yaml
reviews:
  - review-tests
  - review-docs
```

Each name is a review skill the repository carries. gaff records the
policy and enforces it: `gaff reviews check` reads git's pre-push ref
lines and refuses a tip that lacks a sign-off for any declared name.
A repository runs that check from its pre-push hook, and CI runs the
same check on a pull request.

`gaff reviews` prints one name to a line, in declaration order. A
script that read this file itself would break when the format changes,
and it would then require nothing.

An absent `reviews:` key and `reviews: []` mean different things:

| The repository config | `gaff reviews` | The meaning |
|-----------------------|----------------|-------------|
| no `reviews:` key | exits 1, names the fix | Nobody stated a policy |
| `reviews: []` | exits 0, prints the user's names if any | An author requires none of its own |
| one or more names | exits 0, prints them | Those reviews are required |

A deleted `reviews:` key must not mean "no review is required", because
a script would then merge an unreviewed change. An author who wants no
review writes `reviews: []`.

A missing config file, an empty file, and a file gaff cannot parse each
exit 1.

The repository states the policy, and a user config adds to it. Where
the repository states one, both lists join and neither drops a name
from the other. The user's names come first, then the repository's.

Where the repository states none, the command exits 1 and the user's
list does not stand in. That holds for a repository config that is
missing, empty, unparsable, or without the key. Gate policy belongs
to the repository. A truncated config beside a user config would
otherwise read as a policy the repository never wrote.

`gaff check` refuses an empty name, a name holding whitespace, and a
name repeated within one config. A name holding a newline would become
two requirements, because a caller reads one name to a line. A name in
both configs is not a repeat; the merge keeps one copy.

`gaff reviews` does not run these checks. A caller that needs them runs
`gaff check` too.

## Sections

    sections:
      - name: conventions          # unique across sections AND reminders
        file: sections/conv.md     # relative to .gaff/
        refresh:                   # optional; omit for session start only
          tool_calls: 25

gaff injects every section in full at SessionStart, in config order, with
the prefix `[gaff:<name>]`. A `refresh` cadence injects the section again
mid-session, when the counter crosses.

## Reminders

    reminders:
      - name: scratch
        every:
          tool_calls: 20           # or prompts: N
        text: "One line of text."

gaff emits the reminder as `[gaff:<name>] <text>` when the cadence
crosses, at the next safe injection point.

## Profiles

A profile is a named bundle. It declares its own sections, reminders,
guards, and stop rule. The effective config for a session is the base
entries plus the active bundle. A bundle's handlers live in
`handlers.yml` under its own `profiles` map, because a command comes
only from that one owner-only file.

```yaml
profiles:
  reviewer:
    base: false                # deliver only this bundle's entries
    sections:
      - name: review-brief
        file: sections/review-brief.md
    reminders:
      - name: cite
        every: {tool_calls: 10}
        text: Cite file and line.
    guards:
      - name: read-only
        tool: Bash
        matches: 'rm\s+-rf'
        message: This session reads and reports.
    stop:
      hold: Append findings to the scratch first.
      times: 2
    max_inject_bytes: 65536
default_profile: null
transitions:
  agent_may_set: [reviewer]    # every other profile is human-only
```

| Field | Default | Description |
|-------|---------|-------------|
| `base` | `true` | When false, deliver only the bundle's sections and reminders, not the base ones. Guards always compose regardless. |
| `sections` | `[]` | The bundle's own sections |
| `reminders` | `[]` | The bundle's own reminders |
| `guards` | `[]` | The bundle's own guards; user layer only |
| `stop` | none | A `hold` text and optional `times`; user layer only |
| `disable` | `[]` | Drop these base entries when `base` is true |
| `max_inject_bytes` | the base cap | The cap under this profile |

How the entries compose:

- Guards always compose, base plus bundle. No profile removes a base
  guard.
- Sections and reminders compose base plus bundle when `base` is true,
  and deliver the bundle's alone when `base` is false. A bundle entry
  comes before the base entries of its kind, so the reason the profile
  exists spends the byte cap and the session-start budget first.
- A bundle entry that takes a base entry's name of the same kind
  replaces it. This is how a bundle retimes a base reminder.
- A bundle's `stop` rule becomes a hold the first time the session
  stops under it, under the id `profile-<name>`. `gaff remind --clear
  --id profile-<name>` releases it, and a compaction does not re-arm a
  released hold.

The resolution path is `GAFF_PROFILE`, then the session state, then a
`.gaff/profile` file, then `default_profile`. The first hit wins. An
unknown name applies nothing and warns, because a typo must never
silently empty the config. `GAFF_PROFILE` cannot select a bundle that
carries guards or a stop rule unless `transitions.agent_may_set` names
it, because that channel is not a trusted one. A hook agent selects a
child's bundle by writing session state before the spawn.

A switch re-primes: the next flush delivers every section rather than
wait for each refresh cadence.

The keys `only` and `cadence` are removed. `base: false` plus the
bundle's own declarations replace `only`, and a bundle entry that
shadows a base entry by name replaces `cadence`. A config that still
carries either key drops that one profile with a migration line, and
`gaff check` fails on it.

### The transition policy

Profiles are advisory. gaff blocks nothing, and an agent that can write
files can edit this config regardless. The policy states intent and
refuses the agent-facing path, so a switch an operator did not sanction
is at least not a supported one. gaff decides who is asking by
structural identity: a terminal on stdin is a human, anything else is an
agent. A profile absent from `transitions.agent_may_set` is human-only.

## Cadence units

- `tool_calls` — counted on PostToolUse and PostToolUseFailure, and
  deduplicated by `tool_use_id`. A call and its failure count once.
- `prompts` — counted on UserPromptSubmit.

## Injection points and the byte cap

gaff injects on SessionStart, UserPromptSubmit, PostToolBatch, and Stop.
The harness delivers the output of those events as session framing. gaff
never decorates PostToolUse. That context attaches to the tool result,
and the model reads it as tool output.

Stop is the last event of a turn, so context delivered there still
changes what the model does next.

A threshold that crosses on an unsafe event arms the entry. The delivery
waits for the next safe event. Per flush, gaff merges the sections first,
then reminders in config order, then one-shots by id. A blank
line separates each entry, and the total stays under `max_inject_bytes`.
An entry that does not fit stays armed for the next flush, and gaff
appends `[gaff:truncated]`.

This rule also holds for a section at a prime: a session start, a
compaction, or a profile switch. A section that the cap holds back gets
a pending marker. The next flush point that the host can carry delivers
it, in declared order with any other held sections. On Codex, that is
the next prompt. A section that is larger than `max_inject_bytes` by
itself never fits, so gaff does not arm it, and `gaff check` reports it.
A flush that holds an entry back prints one line on stderr.
`gaff status` lists the held sections as pending.


## Refusing a stop

A guard refuses a tool call. A stop hook refuses the stop itself.
Neither is a fault, so the exit-code rule holds. gaff's own failures
still exit 0 or 1, and 2 belongs to the places that mean it.

There are two kinds of stop hook, and the difference is who may run a
command.

### A blocking handler: the condition is a command

Set `blocks: true` on a handler that subscribes to `stop`. A non-zero
exit refuses the stop, and the command's output is the message.

```yaml
handlers:
  - name: tests-pass
    events: [stop]
    blocks: true
    command: ["/opt/homebrew/bin/just", "test"]
```

A blocking handler runs at every stop, so it takes no `every`. Only
`stop` accepts `blocks`, because every other flush point reports a
moment that has already passed.

This lives in the user config, which is why the command may run at all.
A repo cannot declare a handler.

### A hold: the condition is text the model judges

An agent sets this for itself, mid-session, where the host supplies the
session id:

```console
$ gaff remind "The goal is X, and it is not reached yet." --at stop --id goal
holding the stop as `goal`. Release it with `gaff remind --clear --id goal`.

$ gaff remind --clear --id goal
released

```

gaff refuses the stop and delivers the text. The model reads it and
decides whether the work is done, then releases the hold. Nothing runs,
so an agent may set one. A handler runs a command, so it needs the
directory's consent from `gaff trust`. A hold runs nothing and needs no
consent.

A session may hold several times under different ids. The first one
still held refuses the stop.

`--times N` shapes the hold: it refuses N stops and lets the next one
through on its own. That is "push back this many times, then let me
stop", as against a hard hold that lasts until cleared.

```console
$ gaff remind "Are you sure every reviewer converged?" --at stop --times 2 --id sure
holding the stop as `sure` for 2 refusal(s). Release it early with `gaff remind --clear --id sure`.

```

### Neither can wedge a session

A stop hook that can never be satisfied would end a session's ability to
end, and nothing inside the session could undo it. So gaff counts
consecutive refusals and lets the stop through after twelve, saying so.
A condition that cannot start, or that outruns its timeout, allows the
stop rather than refusing on a gate that did not run.

## State

The session state holds the counters, the armed markers, and the
one-shots. It lives outside the repo, under `$XDG_STATE_HOME/gaff/` or
`~/.local/state/gaff/`, keyed by the working directory. It is never
inside the repo, where `git clean -xdf` would erase it mid-session. Set
`GAFF_STATE_DIR` to override the location.

## The injection audit trail

gaff appends one line to `injections.jsonl` in the session state for
every flush it delivers. `gaff log` prints it: the event, the byte
count, and the entry names. The log records what gaff put into a
session. That is the question a reader has when a reminder seems to
fire at the wrong time.

## Handlers

A handler is an external command whose stdout becomes injected context.
Handlers make injected context derived rather than static.

Handlers live **only** in `$HOME/.config/gaff/handlers.yml`. A repo
cannot declare one. gaff does not read `GAFF_CONFIG_DIR` or
`XDG_CONFIG_HOME` on the hook path. A repo can set an environment
variable through direnv, mise, a devcontainer, or a committed settings
file. An env-selectable config path is therefore a repo-selectable
command.

```yaml
handlers:
  - name: ci
    events: [session_start, tool_batch]
    every: {tool_calls: 20}   # a SessionStart run ignores the cadence
    command: ["/opt/homebrew/bin/gh", "run", "list", "--limit", "1"]
    timeout_ms: 300
    max_bytes: 1024
    when:
      file_exists: ".github/workflows"
      branch_prefix: "feat/"
```

| Field | Default | Description |
|-------|---------|-------------|
| `name` | required | The entry name; it appears as `[gaff:handler:<name>]` |
| `events` | required | Flush points only |
| `command` | required | The argv. `command[0]` must be an absolute path |
| `every` | required | The cadence, as for a reminder |
| `timeout_ms` | 300 | The per-handler deadline, capped at 2000 |
| `max_bytes` | 1024 | The injected size; the output truncates rather than vanishing |
| `when` | none | Predicates; every declared predicate must pass |

`when` accepts `file_exists`, `cwd_prefix`, `branch_prefix`, and `env`.
`branch_prefix` reads `.git/HEAD` directly and follows a worktree's
`gitdir:` file. It never runs `git`, because that would honor the
repo's own `.git/config`.

### Per-profile handlers

A profile's handlers live in `handlers.yml` under a `profiles` map,
keyed by profile name. A command stays in this one owner-only file,
never in `gaff.yml`. The active profile's handlers run first, then the
base handlers.

```yaml
handlers:
  - name: ci                    # base: active under every profile
    events: [session_start]
    every: {tool_calls: 20}
    command: ["/opt/homebrew/bin/gh", "run", "list", "--limit", "1"]
profiles:
  reviewer:
    - name: diff
      events: [session_start]
      every: {tool_calls: 1}
      command: ["/usr/bin/git", "diff", "main...HEAD"]
      max_bytes: 65536
```

### What runs, and what that costs you

A handler's command inherits the working directory gaff was called in,
and many ordinary tools read executable settings from there. `git` honors
`core.pager` and `core.fsmonitor` from `.git/config`. `make`, `just`,
and `npm` read their own repo files. gaff cannot close that, so handlers
are deny-by-default. Run `gaff trust` in the directory you want to
allow:

```console
$ gaff trust
this directory may now run handlers: [CWD]
consent is per directory. Another directory needs its own `gaff trust`.

```

Consent is recorded in `$HOME/.config/gaff/trusted`, outside every repo
tree, and that file must not be writable by other users. Without
consent, no handler runs and gaff says so once.

The record holds one path: the working directory the command ran in. A
handler runs where that path matches and nowhere else, so a
subdirectory of a trusted directory is not itself trusted. Run `gaff
trust` where you start the agent. `gaff doctor` reports the state for
the directory it runs in, for the same reason.

Note the limit of this consent. An agent can run `gaff trust` itself,
and an agent that can write your home directory can edit the file
directly. The record makes the grant visible. It is not a sandbox, and
it is not a boundary.

`command[0]` must be an absolute path. gaff never searches `PATH`,
because a repo can prepend its own `bin/` and shadow the binary you
named.

The child's environment is an allowlist. The child gets `HOME`, `LANG`,
`LC_ALL`, `LC_CTYPE`, `TERM`, `TZ`, `USER`, a sanitized `PATH`, and the
`GAFF_*` variables below. It gets nothing else, and that includes your
API tokens.

A denylist cannot stay complete. Stripping `GIT_CONFIG_GLOBAL` leaves
`GIT_CONFIG_COUNT`, which does the same job, and every runtime adds
another loader variable. A handler that needs a secret names it:

```yaml
    env_passthrough: [GITHUB_TOKEN]
```

The grant is then explicit and visible in the config.

gaff filters `PATH` to absolute entries outside the repo. The child
resolves its own helpers by name. git calls `ssh`, and a script uses
`#!/usr/bin/env`. A repo entry on `PATH` would shadow them.

gaff exports `GAFF_EVENT`, `GAFF_SESSION_ID`, `GAFF_HANDLER_NAME`, and
`GAFF_TIMEOUT_MS`. It never passes the hook payload, which holds the
user's prompt text.

Handler output is untrusted, because commit messages and branch names
reach it from a cloned repo. gaff drops the characters that render as
nothing, which are the control codes, the zero-width characters, and the
format characters. It then defuses the token `[gaff:` anywhere on a
line. Output cannot pose as a section or a reminder, in the session
framing or in `gaff log`.

Output larger than 64 KiB is cut at that point rather than discarded.
Output that does not fit the flush's byte cap is truncated with a
marker. A handler's cadence is already spent, so a drop would lose the
output for good.

`GAFF_HANDLERS=off` disables every handler. Use it when a handler wedges
a session.

### Cost

Handlers run in sequence inside one shared deadline per flush: 2000 ms
at `SessionStart`, 500 ms at every other flush point. A handler that
misses the budget is skipped. A handler that overruns its deadline is
killed, along with its process group.

gaff bounds the read and the child separately, and kills the process
group. A grandchild that inherits the output pipe holds the read open.
A child that closes its output and keeps running holds the wait open.
Either one hangs the session.

A cadence counts tool calls and prompts, and a fresh session has
neither, so a `SessionStart` subscription runs at session start
regardless of `every`. Every other flush point waits for a crossing.

`gaff check --handlers` validates the user config and exits 1 on a
problem, including a config it cannot parse. It covers handlers and
guards, which both live only in that layer. `gaff doctor` lists the
declared handlers and whether this directory is trusted.

Plain `gaff check` validates the **effective** config, which is the
user layer with the repo layer over it. That is what a hook will
actually run, so it is what the check reports. A machine with a user
config can therefore see a problem that CI does not, and CI can see one
that a workstation does not. Run `gaff check --handlers` to isolate the
user layer.

## Guards

A guard refuses a tool call before it runs. Declare it once in the
user-level config and it applies in every repo. A guard matches the
tool input as text, so a form its pattern does not match, such as a
quoted word, passes.

```yaml
guards:
  - name: no-mass-stage
    tool: Bash
    matches: 'git((?:[ \t]|\\\r?\n)+-[^\s"'';&|()<>]+((?:[ \t]|\\\r?\n)+[^\s"'';&|()<>]+)?)*(?:[ \t]|\\\r?\n)+(add|stage)((?:[ \t]|\\\r?\n)+(?:"[^"]*"|''[^'']*''|[^\s"'';&|()<>]+))*?(?:[ \t]|\\\r?\n)+["'']?(-[A-Za-z]*A[A-Za-z]*|--all|\.\.?/*\*?|:/\.?|:\(top\)|\*)["'']?($|[^A-Za-z0-9_/.-])'
    unless: '--dry-run'
    message: >-
      Stage files by name. Run `git status` first, then name each path.

  - name: no-commit-all
    tool: Bash
    matches: 'git((?:[ \t]|\\\r?\n)+-[^\s"'';&|()<>]+((?:[ \t]|\\\r?\n)+[^\s"'';&|()<>]+)?)*(?:[ \t]|\\\r?\n)+commit((?:[ \t]|\\\r?\n)+(?:"[^"]*"|''[^'']*''|[^\s"'';&|()<>]+))*?(?:[ \t]|\\\r?\n)+(--all|-[A-Za-z]*a[A-Za-z]*)($|[^A-Za-z0-9_-])'
    message: >-
      `git commit -a` stages every tracked change. Stage the paths you
      mean, then commit without -a.

  - name: no-credential-reads
    tool: Read
    field: file_path
    matches: '(\.env$|/\.ssh/|id_rsa|\.pem$)'
    message: That path holds credentials. Do not read it.
```

| Field | Default | Description |
|-------|---------|-------------|
| `name` | required | The guard name, printed on a refusal |
| `tool` | required | The tool to inspect, such as `Bash` or `Read` |
| `matches` | every call | A regular expression |
| `field` | `command` | The tool-input field to match; use `file_path` for a file tool |
| `unless` | none | A pattern that exempts a call `matches` caught |
| `message` | required | What the agent reads. Say what to do instead |

The pattern is a regular expression, not a glob, so it can express what
a glob cannot. `git\s+add\s+.*-A` catches a compound command such as
`cd somewhere && git add -A`. A glob anchored to the start of the line
does not, and that exact gap let a private key reach a public repo.

### Letting one call through: `gaff allow`

To let one specific call go through without editing the config, run
`gaff allow` inside the session, where the host supplies the session
id. With the guards above in the user config:

```console
$ gaff allow no-mass-stage
the next call `no-mass-stage` would refuse is allowed, once.

```

The next call that guard would refuse passes instead, once, with a note
on stderr saying so. The call after that is refused again.

`gaff allow` records the grant in gaff's state directory. An agent can
run the command, or write that directory, and arm the one-shot itself.
The grant is visible. It is not a sandbox.

In Claude Code, type it as `!gaff allow no-mass-stage`. The `!` prefix
runs the command in the harness's own shell, which keeps the call out
of the hook.

### A guard refuses on purpose

A gaff failure exits 0 or 1, because no gaff fault may block a session.
A guard is not a failure. It is the operator saying "not this call".
Claude Code, Codex and the generic host read exit 2 as a refusal.
agy reads a JSON deny decision on stdout with exit 0.

So the rule refines rather than breaks. A guard that matches refuses on
purpose. Every other path still degrades, including a pattern that does
not compile.

A guard blocks nothing if its `matches`, `unless` or `tool` pattern
does not compile. On a call to a tool the guard names, `gaff hook`
writes the guard name and the reason to stderr. If the `tool` pattern
does not compile, it writes this message on every tool call.
`gaff check` reports the guard. `gaff doctor` counts it as not active,
in the base guards or under its profile. Other guards still run.

### Across hosts

A guard names a normalized tool and a field, not a host's payload
shape. The adapter maps a host's event onto `pre_tool_call`, so the
same guard works on any host with an adapter.

Claude Code documents `Task` as an alias of `Agent`, and `KillShell`
and `KillBash` as aliases of `TaskStop`. It applies its `Bash`
permission rules to `Monitor` commands.

| Guard | Field | Calls it checks |
|-------|-------|-----------------|
| `Task` or `Agent` | `prompt` | Both `Task` and `Agent` |
| `TaskStop`, `KillShell` or `KillBash` | — | All three |
| `Bash` | `command` | `Bash` and `Monitor` commands |
| `Monitor` | `command` | Only `Monitor` |
| `Bash` | — | No check for a `Monitor` WebSocket: it runs no command |
| `NotebookEdit` | `file_path` | Reads the path from `notebook_path` |

## Hook agents

Anywhere a deterministic hook runs, an agent can run instead. `gaff run
<name>` dispatches a declarative agent and maps its verdict to an exit
code: 0 admits, 2 refuses. The runtime is a config choice. The default
runner is `kersh`, a separate program; `runner` names any other.

```yaml
agents:
  - name: reviewer
    context: [git, diff, --no-color, 'main...HEAD']
    profile: reviewer
    timeout_ms: 600000
```

gaff runs the `context` command and feeds its stdout to the runner on
standard input. The runner is `[kersh, run, <name>, --context-file, -]`
by default; set `runner` to any command to use a different runtime. gaff
sets `GAFF_PROFILE` and a fresh `GAFF_SESSION_ID` for the runner, so the
run is governed by the named profile.

The agent reports a verdict on its own output: a line that begins with
`gaff-verdict: pass` or `gaff-verdict: fail: <reason>`. gaff reads the
last such line, so a runner needs no gaff-specific feature to print one.
A line counts only when it starts with the marker, so an indented or
quoted marker is not a verdict. The context under review is untrusted; a
runner that echoes it to its output could carry a forged marker, so the
runner must report its own verdict rather than repeat its input.

gaff clears the environment before it runs the context command and the
runner, and adds back a safe set with a repo-stripped `PATH`. A runner
that reads a credential from the environment names it in
`env_passthrough`, and gaff passes it through only when it is set.

The gate fails closed. `gaff run` exits 0 only on a pass verdict from a
runner that also exited 0. A fail verdict, a missing verdict, a non-zero
runner, a timeout, a failed or over-cap context, an unknown agent, and an
untrusted directory all exit 2. The context command and the runner
execute in the working directory, so that directory must be trusted
first, as a handler's is. A repo config may not declare an agent; agents are user-scoped, because `gaff
run` executes their commands.

## Git hooks

gaff writes the hook scripts and dispatches them. Declare entries,
then run `gaff init --git`:

```yaml
git:
  - name: fmt
    on: [pre-commit]
    command: ["cargo", "fmt", "--check"]
  - name: test
    on: [git:pre-push]        # the domain prefix is optional
    command: ["cargo", "test"]
    required: false           # report the failure, run the rest anyway
```

| Field | Default | Description |
|-------|---------|-------------|
| `name` | required | The entry name, printed as the hook runs |
| `on` | required | The git hooks this entry runs on |
| `command` | required | The argv, run with the repo as the working directory |
| `required` | `true` | Stop the hook when this entry fails |

`gaff init --git` writes one script in `.git/hooks` for each hook the
`on` lists name. The hooks gaff knows are `pre-commit`,
`prepare-commit-msg`, `commit-msg`, `post-commit`, `pre-push`,
`post-checkout`, `post-merge`, and `pre-rebase`. git's own arguments
are forwarded to the command, and `pre-push` passes its ref list
through on stdin.

### A git hook blocks, and an agent hook does not

These are two contracts, and gaff keeps them apart on purpose.

An agent hook must never block a session, so `gaff hook` exits 0 or 1
and never 2. A git hook exists *to* block: a non-zero exit aborts the
commit or the push. So `gaff githook` returns the failing command's
exit code. A broken config fails the hook, rather than skipping a check
that was meant to run.

### Installing, and what gaff will not touch

Running `gaff init --git` is the consent step, the same deliberate act
as `pre-commit install`. gaff writes one script per declared hook.

gaff never sets `core.hooksPath`. That setting names a single
directory, so it silently disables every hook another tool installed.
gaff writes individual files instead. When gaff finds a hook it did not
write, it keeps that file as `<hook>.local` and calls it first, so an
existing setup keeps working. `gaff init --git --uninstall` removes
gaff's scripts and restores what it kept.

Unlike a handler, a git command may be a bare name, and it may be
declared in the repo config. A repo's own lint and test commands are
the point of a git hook. The human who ran `gaff init --git` in that
repo is the consent.

## GitHub workflows

gaff cannot run a GitHub event, because it is not there when one fires.
So this domain is generated and checked, never executed.

```yaml
github:
  - name: ci
    on: [push, github:pull_request]
    branches: [main]
    steps:
      - use_git: fmt          # reuse the git entry's command
      - name: audit
        command: ["cargo", "audit"]
      - name: rust cache
        uses: Swatinem/rust-cache@v2      # a GitHub action
        with:
          shared-key: gate
```

`gaff init --github` renders each workflow to
`.github/workflows/<name>.yml`. `gaff check --github` compares the
render against the committed file, and exits 1 when one drifted, so CI
can run it.

If the path of a declared workflow holds a file gaff did not write,
gaff leaves all workflow files unchanged and exits 1. gaff recognizes
files by this exact first line:
`# Generated by gaff from the gaff config. Do not edit.`
It replaces files with that line and discards hand edits.

| Field | Default | Description |
|-------|---------|-------------|
| `name` | required | The workflow name, and the filename |
| `on` | required | The triggering events |
| `branches` | none | Restrict a `push` or `pull_request` trigger |
| `runs_on` | `ubuntu-latest` | The runner |
| `steps` | required | Each step carries `command`, `use_git`, or `uses` (with optional `with` inputs, rendered in sorted key order) |

gaff renders `push`, `pull_request`, `merge_group`,
`workflow_dispatch`, `schedule`, and `release`.

### One check, written once

`use_git` names a `git:` entry and renders that entry's command into
the workflow. A check then runs in the git hook and in CI from a single
declaration. Change the command in one place, run `gaff init --github`,
and the workflow follows.

### The gates in CI: `gaff ci`

`gaff ci` runs the repo's declared git gates against HEAD, the way CI
must run them. It has three phases, and each one fails the run. The
config must load. No declared workflow may drift from its committed
file. Then the git entries for each requested hook run in declaration
order: `pre-commit`, then `pre-push`, or the set `--hook` names. A
requested hook with no entry fails the run: a CI checkout has no
installed hook script, so without that rule a branch that deletes an
entry runs nothing and lands green.

For `pre-push`, gaff synthesizes what git would send: `origin` and the
origin URL as arguments, and one ref line on stdin,
`refs/heads/<branch> <sha> refs/heads/<branch> <zero-sha>`. On a pull
request the sha is the branch head, read from the event payload,
because the checkout is a merge commit no reviewer read; gaff prints
which sha the gates see. Otherwise the sha is HEAD's. The branch is
`GITHUB_REF` when it names a branch, else the checkout's branch, else
`refs/heads/detached`. `GITHUB_SHA` never changes what is tested; a
mismatch prints a warning.

The gaff repository publishes a composite action, `cjohnhanson/gaff`,
that installs a pinned gaff and runs `gaff ci`. A repository that
declares its gates in `.gaff/gaff.yml` and one `github:` workflow with
that action as a step gets hooks and CI from the same declaration, so
the two cannot drift apart. The action installs no toolchain beyond
gaff; a Rust repository whose gates run clippy adds
`rustup component add clippy rustfmt` as a step of its own.

The render is deterministic, so regenerating an unchanged config
produces identical bytes and no diff.

## Host adapters and the event vocabulary

gaff names events for what they mean, not for what a host calls them.
An adapter maps its host's names onto this set:

| Normalized | Meaning | Flush point |
|------------|---------|-------------|
| `session_start` | A session begins or resumes | yes |
| `prompt` | The user submits a prompt | yes |
| `pre_tool_call` | A tool call is about to run; a guard runs here, and this is the only event that can refuse a call | no |
| `tool_call` | One tool call finished; gaff counts these | no |
| `tool_batch` | A batch of tool calls finished | yes |
| `stop` | The agent finished a turn | yes |

A host event outside this set stays first-class. gaff forwards it and
permits nothing, rather than dropping it.

Write these names in a config, and read them in `gaff log`. A host's own
name, such as Claude Code's `PostToolBatch`, never appears above the
adapter.

An adapter owns its host's facts. It maps the payload fields and event
names onto gaff's vocabulary. It renders context in the host's format.
It also owns the registration events and the settings path that
`gaff init` writes. `gaff hook --host <name>` selects an adapter.
Without `--host`, gaff uses `GAFF_HOST`, then the payload shape.
`gaff hook --event <Event>` supplies an event name when the host's
payload has none.

Four adapters ship: `claude-code`, `codex`, `agy`, and `generic`.
`gaff init` defaults to `claude-code` and writes
`.claude/settings.local.json`. Claude Code supports context at session
start, user prompt, tool batch, and stop. It supports guards and holds.

`gaff init --host codex` writes `.codex/hooks.json` under `hooks`.
It registers `SessionStart`, `UserPromptSubmit`, `PreToolUse`,
`PostToolUse`, and `Stop`. Each entry runs `gaff hook --host codex`.
Codex runs a project hook only after the user trusts it in `/hooks`.
`gaff init` prints this step. Codex also loads `$CODEX_HOME/hooks.json`,
which is `~/.codex/hooks.json` by default. `gaff doctor` reads only the
default path.

Codex sends file edits as `apply_patch`. gaff maps this tool to `Edit`
and extracts `file_path` from the patch headers, with one path per
line. Guards on `Edit` or `Edit|Write` therefore apply to Codex edits.
A guard checks each path in the patch on its own, so `matches`,
`unless`, and their anchors apply to one path at a time. A patch that
writes one guarded path is refused, whatever its other paths are.

Codex has no tool-batch event. Cadence reminders wait for the next user
prompt. A single `codex exec` turn cannot receive a reminder armed
during that turn. Holds from `gaff remind --at stop` do work: gaff
refuses the stop, and Codex sends the hold text as the next prompt.
Codex cannot receive context at `Stop`, so gaff keeps that context for
the next prompt.

Codex replaces hook context above about 2,500 tokens with a preview.
gaff sets `additionalContextLimit: 0` on `SessionStart` and
`UserPromptSubmit` to disable this host limit. `max_inject_bytes`
remains the context cap.

`gaff init --host agy` writes `.agents/hooks.json` under a single hook
named `gaff`. gaff owns that whole hook. It registers `SessionStart`,
`PreToolUse`, `PostToolUse`, and `PreInvocation`. Each entry runs
`gaff hook --host agy --event <Event>`. The `--event` argument supplies
the event name that agy omits from its payload. agy also loads
`~/.gemini/config/hooks.json`. It does not load hooks from
`~/.gemini/antigravity-cli/settings.json`. A gaff build without the
`--event` flag rejects these entries, and on agy that rejection blocks
every tool call. Install this gaff on every machine that reads the
file.

gaff maps agy's `run_command` to `Bash` with the `command` field.
It maps `read_file`, `write_file`, and `edit_file` to `Read`, `Write`,
and `Edit`, with the `file_path` field. Other tool names stay as agy
sends them. agy starts workspace hooks inside `.agents/`. gaff changes
to the workspace path from the payload before it reads `.gaff/`.

On agy, `PreInvocation` delivers cadence reminders before the next
model call after a tool batch. Holds and blocking stop handlers do
not run. agy requires JSON with `decision: continue` to refuse a stop.
gaff does not send that response and does not register agy's `Stop`
event.

On Claude Code, Codex and the generic host, a guard refusal exits 2
with the reason on stderr. A gaff fault exits 1 on these hosts. On agy,
a guard refusal exits 0 and writes a JSON object to stdout with
`decision` set to `deny` and `reason` set to the guard's refusal text.
The refusal text also goes to stderr. A gaff fault on agy exits 0
with no output, so the tool call continues.

The `generic` host speaks gaff's normalized vocabulary. It reads the
event from `gaff_event` and the rest from gaff's own field names.
It renders context as `{"event": <name>, "context": <text>}`.
It suits a host, such as an agent runner, that calls `gaff hook`
itself. The caller must supply events, deliver the returned context,
and honor exit 2 with stderr as the refusal reason. All four context
flush points are available when the caller sends those events.
`generic` does not self-register, so gaff refuses
`gaff init --host generic`.

For a registered host, `gaff init --host <name> --uninstall` removes
only gaff's entries.

`max_inject_bytes` caps context injection. Its default is 4096 bytes.
Context cost depends on the configuration. In a measurement with seven
sections and one reminder, session-start context totaled 9,632 bytes,
or about 2,400 tokens, on both Codex and agy. Claude Code receives the
same context for that configuration. The host envelope added less than
100 bytes. One reminder flush contained 49 bytes of context plus the
envelope. `codex exec resume` fires `SessionStart` again and resends
every section, as a Claude Code resume does.

gaff ships no guessed schema for an untested host. Adding one means
adding an `Adapter` constant with that host's real field names, taken
from its documentation.

## Exit codes

A gaff *failure* exits 0 or 1, never 2. Exit 2 is the code that blocks
a Claude Code or Codex session, and no fault of gaff's may block one. A broken config
prints a warning on stderr, writes a `degraded` marker in the state
directory, and gaff continues without reminders. Run `gaff doctor` to see
the degradation.

A refusal is not a failure, and a refusal exits 2 on purpose, except
on agy. A guard
refuses a tool call, which is the operator saying "not this call". On
agy, the refusal is a deny decision on stdout with exit 0, as described
under hosts above. A stop hook refuses a stop,
because the work is not done. `gaff run` reports the refusal of an agent
it dispatched.

`gaff githook` is separate. It relays the failing command's own exit
code, so a hook command that exits 2 makes gaff exit 2.
