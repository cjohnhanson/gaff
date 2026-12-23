<!-- metadata
title: "Configuration reference"
description: "Fields, defaults, host events, and limits for gaff configuration"
type: reference
-->

# Configuration reference

## Where a config lives

| File | Scope | Contents |
| --- | --- | --- |
| `~/.config/gaff/gaff.yml` | Projects with registered hooks | Fields below, including guards and hook agents |
| `.gaff/gaff.yml` | Working directory | Fields below except guards and hook agents |
| `.gaff/profile` | Working directory | One repository [profile](#profiles) name as plain text |
| `~/.config/gaff/handlers.yml` | User | Commands that supply session context or refuse stops |
| `~/.config/gaff/trusted` | User | Trusted working-directory paths, one per line |

User paths use `HOME`, not `XDG_CONFIG_HOME` or `GAFF_CONFIG_DIR`.
Section paths are relative to `~/.config/gaff/` for user declarations and `.gaff/` for repository declarations.
Absolute paths and `..` escapes fail validation.
Repository sections must resolve to regular files within a real `.gaff` directory.
User sections can use symlinks to files outside `~/.config/gaff/`.

User and repository sections, reminders, profiles, and workflows combine by name.
At the top level, a repository name collision keeps the user's entry and prints a warning.
Git entries concatenate instead: duplicate names both run, and validation fails.
Repository guards and hook agents are ignored with warnings.

A repository [byte cap](#injection-points-and-the-byte-cap) of 4096 leaves the user's cap unchanged.
For other repository values, the larger cap applies when the user declares sections or reminders; otherwise, the repository cap wins.
A user [`transitions`](#profiles) declaration takes precedence, including an empty `agent_may_set` list.
The repository's `default_profile` wins over the user's; a value naming a user profile is ignored with a warning.

## Top-level fields

| Field | Default | Value |
| --- | --- | --- |
| `sections` | `[]` | [Files of session text](#sections) |
| `reminders` | `[]` | [Recurring text](#reminders) |
| `max_inject_bytes` | `4096` | Positive byte budget per [flush](#injection-points-and-the-byte-cap), when gaff adds context |
| `profiles` | `{}` | [Named configurations](#profiles) |
| `default_profile` | None | Profile name |
| `transitions` | Absent | Map with `agent_may_set`, a list of profile names |
| `guards` | `[]` | [Tool-call refusal rules](#guards); user file |
| `agents` | `[]` | [Named runners](#hook-agents); user file |
| `git` | `[]` | Git-hook commands |
| `github` | `[]` | Workflow declarations |
| `reviews` | Absent | Required review names |

Unknown fields fail parsing, apart from the [removed profile keys](#profiles).
`handlers` in repository `gaff.yml` fails validation with a message naming `handlers.yml`; in user `gaff.yml`, it is unknown.

## Reviews

A sign-off is a review verdict in a Git note on a pushed commit.
[Require review sign-offs](how-to-reviews.md) supplies installation and notes transport.

```yaml
reviews:
  - review-code
```

| Repository declaration | Result |
| --- | --- |
| No `reviews` key, missing file, empty file, or malformed file | Review-policy commands exit 1 |
| `reviews: []` | No repository requirements; user requirements still apply |
| Nonempty list | User names first, then repository names not already present |

Review names contain no whitespace; gaff has no built-in reviews.
Validation rejects empty or duplicate names within one file.
`gaff reviews` prints names without checking them; `gaff check` validates them.
The user file cannot replace an absent repository policy.

The declaration alone installs no check.
A pre-push entry uses `[sh, -c, gaff reviews check]` to preserve stdin without passing remote arguments.

The note ref is `refs/notes/reviews`.
Each required review needs one line: `signoff[<review>] PASS <sha> <evidence>`.
The SHA is a matching hexadecimal prefix of 7 to 64 characters; evidence contains at least three words.
Missing, duplicate, failed, or wrong-commit sign-offs refuse the tip.
Checking skips ancestors, deletions, and `refs/notes/` pushes.
With neither user nor repository reviews, no note is needed. The check cannot verify reviewer identity.

## Sections

A section supplies a file's text as `[gaff:<name>]`, followed by a newline and the text.
See [the tutorial](getting-started.md) and [recurring context](how-to-refresh-context.md).

For `.gaff/gaff.yml`:

```yaml
sections:
  - name: conventions
    file: sections/conventions.md
```

`.gaff/sections/conventions.md` contains:

```markdown
Stage files by name.
```

| Field | Default | Value |
| --- | --- | --- |
| `name` | Required | Nonempty name without path separators, unique across sections and reminders |
| `file` | Required | Path relative to `.gaff/` or `~/.config/gaff/`; see [path restrictions](#where-a-config-lives) |
| `refresh` | Absent | Optional [cadence map](#cadence-units), an interval of counted activity |

Sections become pending at session start, profile switches, refresh intervals, and compaction, which shortens the conversation.
Delivery waits for a [flush](#injection-points-and-the-byte-cap), a readable file, available space, and context support from the [host](#host-adapters-and-the-event-vocabulary).
Section reads reject files larger than 1 MiB.

## Reminders

A reminder supplies configured text as `[gaff:<name>] <text>` when its [cadence interval](#cadence-units) passes.
See [recurring context](how-to-refresh-context.md).

| Field | Default | Value |
| --- | --- | --- |
| `name` | Required | Same namespace and name rules as sections |
| `every` | Required | Cadence map |
| `text` | Required | Reminder text |

## Profiles

A profile selects named sections, reminders, guards, and an optional [stop rule](#refusing-a-stop).
Base declarations sit outside `profiles`.

```yaml
profiles:
  reviewer:
    base: true
    reminders:
      - name: cite
        every: {tool_calls: 10}
        text: Cite file and line.
transitions:
  agent_may_set: [reviewer]
```

| Field | Default | Value |
| --- | --- | --- |
| `base` | `true` | Include base sections and reminders |
| `sections` | `[]` | Profile sections |
| `reminders` | `[]` | Profile reminders |
| `guards` | `[]` | Additional user guards; [`allow`](#guards) does not recognize guards declared only here |
| `stop` | None | Map with `hold` text that refuses stopping, and optional positive `times` refusal count |
| `disable` | `[]` | Base section and reminder names to omit when `base` is true; guards remain |
| `max_inject_bytes` | Base cap | Profile byte budget |

Profile sections and reminders precede surviving base entries of the same kind.
A profile section or reminder replaces a same-kind base entry by name alone, using the new entry's cadence.
Base guards stay active with profile guards.

Repository profiles force `base: true` and cannot disable user sections or reminders.
A same-kind entry replaces the user's text and cadence by name without warning.
Their guards and stop rules are removed.
Their caps cannot reduce the user's budget when user sections or reminders exist.

Selection uses `GAFF_PROFILE`, then session state, `.gaff/profile`, and `default_profile`.
`GAFF_PROFILE` cannot select a user profile containing guards or a stop rule unless `transitions.agent_may_set` lists it.
With `transitions`, this list restricts all environment selections, including a person's exports.
A deleted session-state profile warns and uses base configuration without trying later sources.
An unknown name from another source remains selected, warns, and uses base configuration without falling through.
gaff warns and skips a known but unauthorized environment selection or a user profile in `.gaff/profile`, trying the next source.
Otherwise, base configuration applies.

For `profile set`, terminal stdin means human; other stdin means agent.
An agent can select names in `transitions.agent_may_set`; without `transitions`, it can select none.
Terminal stdin permits other profiles.
An agent can edit writable configuration files.

A profile stop rule creates hold `profile-<name>` at the first stop under that profile.
Clearing it records its release; compaction does not rearm it.

The removed `only` key and nonempty `cadence` map drop the profile, report migration instructions, and fail validation.

## Cadence units

A cadence map accepts `tool_calls` and `prompts`, with positive integer intervals.
With both units, either interval makes text pending for the next flush.
Several crossings before a flush produce one delivery.

`tool_calls` counts completion events with a normalized `tool_use_id`; repeated ids count once.
`prompts` counts prompt events. Text due then can arrive during that event.

## Injection points and the byte cap

A flush point is an event where gaff can add session context.
[Host adapters](#host-adapters-and-the-event-vocabulary) define available flush points.
Tool-call completion counts activity without adding context.

A one-shot reminder is session text scheduled for a future tool-call count.
User entries precede repository entries.
Each group orders sections, reminders, one-shot reminders by id, then handlers.
One-shot reminders and handlers count as user entries.
Blank lines separate entries.

`max_inject_bytes` budgets text, prefixes, and separators, excluding the host's JSON envelope.
Sections, reminders, and one-shot reminders that do not fit stay whole and pending.
A section, reminder, or one-shot reminder larger than the cap alone never arrives.
An oversized section does not become pending at session start; validation reports its size.

Handler output can be clipped or omitted; the handler then waits for its next cadence interval without keeping output pending.
A held user entry prevents repository entries from using the remaining budget.
One aggregate standard-error warning reports a flush that holds text back.
`[gaff:truncated]` ends a flush when text was held back or cut and space remains for the marker.
If a cap below 16 bytes holds back all text, gaff can still emit the 16-byte marker, exceeding that cap.

## Refusing a stop

A hold refuses a stop with text until cleared or until its `times` count expires.
Among holds, the first id in alphabetical order applies.
Blocking handlers run before holds.
[Configure stop refusal](how-to-hold-stop.md) for either method.

A blocking handler refuses on a nonzero command exit and uses sanitized standard output as its message.
Standard error supplies diagnostics. Without standard output, the refusal uses a generic message.
An unavailable command or output-collection timeout allows the stop.
Stop handlers share 500 ms; the default per-handler collection deadline is 300 ms.
Raising `timeout_ms` above 500 does not extend the shared stop deadline.
A command still running at the shared deadline allows the stop, even if its output already closed.

Holds and blocking handlers share a consecutive-refusal counter.
After twelve refusals, gaff allows a stop; the hold escape clears the session's holds.
Status does not list holds. Text due at a refused stop waits for the next flush.

## State

The default state root is `$XDG_STATE_HOME/gaff/<directory-key>` or `~/.local/state/gaff/<directory-key>`.
The key belongs to the exact working directory; a subdirectory has its own state.
Session subdirectories contain counters, pending entries, one-shot reminders, profiles, holds, allowances, and injection logs.
Session start with the same id continues its counters; a new id starts at zero.

`GAFF_STATE_DIR` sets the state directory itself; the same absolute path shares state across working directories.
Relative paths resolve against each working directory.
Missing state reads as empty counters and entries.

## The injection audit trail

The log records nonempty prepared context before gaff prints it.
Its columns are `EVENT`, `BYTES`, and `ENTRIES`; handler names have the `handler:` prefix.
Empty flushes produce no row. Log-write failures do not block output.
A row does not establish host receipt or agent compliance.

## Handlers

A handler runs an external command. Ordinary handlers add standard output as `[gaff:handler:<name>]` context.
Blocking handlers use output in a stop refusal.
See [command-output setup](how-to-handlers.md).

Handlers live in `~/.config/gaff/handlers.yml`.
Only `gaff check --handlers` validates this file; plain `gaff check` does not read it.
Its `handlers` list supplies base handlers; `profiles` maps profile names directly to handler lists.
Active-profile handlers run before base handlers.
Profiles in `gaff.yml` do not change handlers; `base: false` and `disable` have no effect on them.
The file and trust record must not be writable by other users.

| Field | Default | Value |
| --- | --- | --- |
| `name` | Required | Nonempty name without path separators |
| `events` | Required | List of `session_start`, `prompt`, `tool_batch`, or `stop` |
| `command` | Required | Argument array with an absolute executable path first |
| `every` | Required for ordinary handlers | Cadence map; forbidden for blocking handlers |
| `blocks` | `false` | Refuse a stop when the command fails; requires `stop`. Runs only at `stop`, even with other events listed. |
| `timeout_ms` | `300` | Output deadline in milliseconds; capped at 2000 at session start, 500 at other events |
| `max_bytes` | `1024` | Output budget for one handler |
| `when` | None | Predicate map |
| `env_passthrough` | `[]` | Additional inherited environment-variable names |

```yaml
handlers:
  - name: branch
    events: [session_start, prompt]
    every: {prompts: 2}
    command: [/usr/bin/git, status, --short, --branch]
```

Session start ignores a context handler's cadence; other subscriptions wait for a crossing.

| `when` field | Value and match |
| --- | --- |
| `file_exists` | One path string, absolute or relative to the working directory; the path exists |
| `cwd_prefix` | Resolved absolute directory, without symbolic links; the working directory is that directory or lies below it |
| `branch_prefix` | One string; the branch name starts with it |
| `env` | Map of variable names to exact string values |

All declared predicates must pass.
A `cwd_prefix` through a symbolic link gives no match and no warning.
Branch matching reads Git metadata without starting Git.

Trust applies to the current directory's recorded path, not its descendants.
Without trust, due handlers print a warning and add no handler output.
An agent can grant trust or edit a writable trust record.

Children inherit `HOME`, `LANG`, `LC_ALL`, `LC_CTYPE`, `TERM`, `TZ`, and `USER` when set.
The filtered `PATH` keeps absolute entries outside the repository.
gaff adds `GAFF_EVENT`, `GAFF_SESSION_ID`, `GAFF_HANDLER_NAME`, and `GAFF_TIMEOUT_MS`.
The hook payload is not passed to handlers.

Output processing removes control and invisible formatting characters, then defuses `[gaff:` tokens in command output.
Collection cuts output at 64 KiB; the entry and flush budgets can reduce it further.
Handlers run sequentially within 2000 ms at session start or 500 ms at other flushes.
If output remains open past `timeout_ms`, gaff kills the handler's process group and drops its output.
If output closes in time but the command keeps running, gaff waits until the shared deadline, then kills its process group.
Ordinary handlers can still supply that output; a killed blocking handler allows the stop.
`GAFF_HANDLERS=off` disables handlers.

## Guards

A guard matches proposed tool-call text and returns a refusal.
Guards belong in `~/.config/gaff/gaff.yml`; declarations in `.gaff/gaff.yml` are ignored with a warning.
See [guard setup and one-call allowances](how-to-guard-tools.md).

| Field | Default | Value |
| --- | --- | --- |
| `name` | Required | Guard name |
| `tool` | Required | Regular expression matching the whole normalized tool name |
| `matches` | All calls of the tool | Regular expression searched anywhere in the selected field |
| `field` | `command` | Tool-input field. For `command`, gaff adds a newline after each line; end-anchored `matches` and `unless` patterns need `\s*$`, not `$`. Other fields remain unchanged. |
| `unless` | None | Regular expression searched anywhere in the same field; a match exempts the call |
| `message` | Required | Refusal text |

Known tools supply these fields:

| Tools | Fields |
| --- | --- |
| `Bash`, `Monitor` | `command` |
| `Read`, `Edit`, `Write`, `MultiEdit`, `NotebookEdit` | `file_path` |
| `Glob`, `Grep` | `pattern`, `path` |
| `WebFetch` | `url`, `prompt` |
| `WebSearch` | `query` |
| `Task`, `Agent` | `prompt` |
| `BashOutput`, `TodoWrite`, `TaskStop`, `KillShell`, `KillBash` | None |

A wrong field for a known tool makes `gaff check` exit 1; non-shell tools need an explicit `field`.
`Read|Write` does not select `MultiRead`.
Unknown tools work; `gaff check` warns and succeeds.

On Claude Code, guards treat `Task` and `Agent` alike, and `TaskStop`, `KillShell`, and `KillBash` alike.
A `Bash` guard also checks `Monitor` commands; a `Monitor` guard checks only `Monitor`.
Other hosts have none of these tool-name pairs.

This user-file example matches common mass-staging forms:

```yaml
guards:
  - name: no-mass-stage
    tool: Bash
    matches: 'git((?:[ \t]|\\\r?\n)+-[^\s"'';&|()<>]+((?:[ \t]|\\\r?\n)+[^\s"'';&|()<>]+)?)*(?:[ \t]|\\\r?\n)+(add|stage)((?:[ \t]|\\\r?\n)+(?:"[^"]*"|''[^'']*''|[^\s"'';&|()<>]+))*?(?:[ \t]|\\\r?\n)+["'']?(-[A-Za-z]*A[A-Za-z]*|--all|\.\.?/*\*?|:/\.?|:\(top\)|\*)["'']?($|[^A-Za-z0-9_/.-])'
    unless: '--dry-run'
    message: >-
      Stage files by name. Run `git status` first, then name each path.
```

Patterns inspect text, not shell semantics. Equivalent quoted command forms can pass.
A broken `matches`, `unless`, or `tool` pattern disables that guard; other guards still run.
On calls to a matching tool, gaff reports the guard's name and pattern error on standard error.
A broken `tool` pattern produces that message on each tool call.
`gaff check` reports the error and exits 1; `gaff doctor` counts the guard as `NOT active`.
A malformed user file disables its guards. A malformed repository file leaves the user layer active.

An allowance applies once to one base guard in one session.
The CLI does not recognize guards declared only inside profiles.
An agent can grant an allowance.

## Hook agents

A hook agent is a named runner that returns a verdict.
The `agents` list in `~/.config/gaff/gaff.yml` declares it.
The [`run <name>` command](cli-reference.md#command-options) starts it; host events do not.

```yaml
agents:
  - name: review-code
    context: [git, diff, --cached]
```

| Field | Default | Value |
| --- | --- | --- |
| `name` | Required | Dispatch name |
| `context` | `[]` | Command argument array; stdout becomes runner stdin |
| `runner` | `[]` | Command array; empty selects `[kersh, run, <name>, --context-file, -]` |
| `profile` | None | Profile for the child session |
| `timeout_ms` | `600000` | Deadline applied to context collection and runner execution |
| `env_passthrough` | `[]` | Additional variables inherited by the runner |

`kersh` is a separate program.
Executable names in `context` and `runner` resolve through the [filtered child `PATH`](#handlers); absolute paths also work.
Dispatch requires directory [`trust`](cli-reference.md#command-options) and uses the handler child environment.
The runner receives a fresh `GAFF_SESSION_ID`.
Its `GAFF_PROFILE` comes only from the agent entry's `profile`; the parent's value is not inherited.
The [environment selection rules](#profiles) apply in the child.

The last recognized stdout line beginning `gaff-verdict:` supplies `pass` or `fail`, with an optional failure reason after a colon.
Context is untrusted; a repeated marker can supply a verdict.
The runner must print its own verdict last and must not repeat input at the start of a line.
Standard error goes to the terminal; a verdict there does not count.
Indented or quoted markers do not count. Markers and verdict words are case-insensitive.

Passing requires a pass verdict and runner exit 0.
Failed context, missing verdicts, nonzero runner exits, timeouts, and untrusted directories refuse dispatch.
Context over 200 KiB and runner stdout hitting the 1 MiB read cap also refuse.

## Git hooks

Git entries run commands on Git events. See [installation and verification](how-to-git-hooks.md).

| Field | Default | Value |
| --- | --- | --- |
| `name` | Required | Entry name |
| `on` | Required | Hook list; optional `git:` prefix |
| `command` | Required | Argument array; executable names can use `PATH` |
| `required` | `true` | Stop running later entries after this entry fails |

Supported hooks are `pre-commit`, `prepare-commit-msg`, `commit-msg`, `post-commit`, `pre-push`, `post-checkout`, `post-merge`, and `pre-rebase`.
A failure returns failure even with `required: false`.
Git determines whether that hook's failure blocks its operation.
gaff appends Git's hook arguments to each command array: `pre-push` adds the remote name and address.
`gaff ci` supplies the same pre-push arguments and ref lines; pre-commit checks receive neither.
A `[sh, -c, <command>]` wrapper keeps those arguments out of the command.
Pre-push ref lines pass through stdin.

Installation writes the repository's hooks directory, shared by linked worktrees.
It does not change `core.hooksPath`.
A setting that selects another directory bypasses the installed scripts.
An existing hook becomes `<hook>.local` and runs first when executable; failure prevents gaff's entries from running.
An existing hook beside an occupied `<hook>.local` path prevents installation.
With only `<hook>.local` present, installation succeeds and calls it when executable.
Uninstall restores preserved hooks.
`gaff check` requires declared hooks in the repository's hooks directory, even with another `core.hooksPath`.
Delegation from the selected directory makes Git run gaff.

## GitHub workflows

Workflows generate at `.github/workflows/<name>.yml`.
If a declared path holds a file gaff did not generate, generation changes no workflow files and exits 1.
The error names the path.
gaff identifies its generated files by their exact first line and replaces them, discarding manual edits.
See [CI setup](how-to-ci.md).

| Field | Default | Value |
| --- | --- | --- |
| `name` | Required | Filename and job id; starts with a letter or underscore, then letters, digits, hyphens, underscores |
| `on` | Required | Event list; optional `github:` prefix |
| `branches` | `[]` | Branch filters for push and pull requests |
| `runs_on` | `ubuntu-latest` | Runner name |
| `steps` | Required | List of step maps |

A step has optional `name` and one of `command`, `use_git`, or `uses`.
`command` is an argument array; `use_git` names a Git entry whose command is rendered into the workflow.
A `use_git` step receives no hook arguments or ref lines. It runs that entry alone.
`uses` names an action with an `@<ref>` suffix; the optional `with` map holds string-valued action inputs.

Supported events are `push`, `pull_request`, `merge_group`, `workflow_dispatch`, and `release`.
The parser also accepts `schedule`, but generates no cron time; that workflow cannot run on a schedule.
The generated workflow includes a checkout step.
Workflow checking reports `ok`, `MISSING`, `DRIFTED`, `BLOCKED`, or `ORPHAN`; all except `ok` fail.
`BLOCKED` means a declared path holds a file gaff did not generate.
An orphan is a generated workflow with no declaration.
Missing, drifted, blocked, and orphaned workflows also make `gaff check` and `gaff ci` fail.
Generation creates missing files and replaces drifted files; it leaves orphans for removal.

The `cjohnhanson/gaff` action defaults to installing gaff from `main` and running CI, which requires both `pre-commit` and `pre-push` entries.
Its `with.ref` input selects the gaff branch, tag, or SHA to install, independently of the action's `@<ref>`.
Under `with`, `run: 'false'` suppresses the CI invocation.
An uncached build needs Cargo on the runner.
The action does not install dependencies of project checks.

## Host adapters and the event vocabulary

A host runs the agent. An adapter translates its events and formats gaff's response.
Codex, Antigravity, and the hook flags `--host` and `--event` require a version later than 0.1.4.

| Host | Context events | Tool refusal | Stop refusal | Setup |
| --- | --- | --- | --- | --- |
| `claude-code` | Start, prompt, tool batch, stop | Exit 2 | Exit 2 | [Tutorial](getting-started.md) |
| `codex` | Start, prompt | Exit 2 | Exit 2 | [Codex guide](how-to-codex.md) |
| `agy` | Start, prompt, tool batch | Exit 0 with JSON `decision: deny` and refusal text in `reason` | No registered stop hook | [Antigravity guide](how-to-antigravity.md) |
| `generic` | Caller-supplied start, prompt, tool batch, stop | Caller must honor exit 2 | Caller must honor exit 2 | [Runner guide](how-to-generic-host.md) |

| Normalized event | Meaning |
| --- | --- |
| `session_start` | Session begins or resumes; `source: compact` or `startup_mode: compact` rearms consumed one-shot reminders |
| `prompt` | User prompt; increments its counter |
| `pre_tool_call` | Proposed tool call; guards inspect it |
| `tool_call` | Completed tool call; counts when its id is present |
| `tool_batch` | Completed batch; permits context delivery |
| `stop` | Proposed end of turn |

Generic payloads are JSON objects with a `session_id` string.
The runner passes `--host generic` on each invocation; gaff leaves `tool_name` unchanged.
`gaff_event` supplies the event name and takes precedence over `--event`; with neither, gaff does nothing and exits 0.
Optional `cwd` is parsed but does not change the hook process's working directory.
For `pre_tool_call`, `tool_name` identifies the tool; `tool_input` maps guarded arguments to the [seven supported field names](#guards).
For `tool_call`, `tool_use_id` supplies the unique call id needed for counting.
Session ids contain 1 to 128 ASCII letters, digits, dots, underscores, or hyphens, excluding `.` and `..`.
At a context event, generic stdout contains one JSON object with `event` and `context` strings.
When no text is due, stdout is empty.
Generic refusals exit 2 with the reason on standard error and no JSON stdout.
Unknown events add no counts, context, or refusals.

Registration applies to one project, at `.claude/settings.local.json`, `.codex/hooks.json`, or `.agents/hooks.json` respectively.
Git does not ignore Claude Code's file automatically. Codex requires approval in `/hooks`.
The generic adapter has no registration file.
Hook selection uses `--host`, then `GAFF_HOST`, then payload detection; accepted names are `claude-code`, `codex`, `agy`, and `generic`.
Without either selector, `gaff_event` selects `generic`; other payloads use their detected host, or Claude Code when none matches.
`--event` alone does not select `generic`; use `--host generic` or `GAFF_HOST=generic`.
`--event` supplies a missing event name in the host's vocabulary: for example, `SessionStart` for Claude Code or `session_start` for generic.
Generic accepts the normalized names in the event table.
Claude Code and Codex accept `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `PostToolBatch`, and `Stop`.
Antigravity accepts `SessionStart`, `PreToolUse`, `PostToolUse`, and `PreInvocation`.

Codex patches normalize to `Edit`, with one `file_path` value per patch path for guard matching.
Antigravity normalizes `run_command`, `read_file`, `write_file`, and `edit_file` to `Bash`, `Read`, `Write`, and `Edit`.
The first `PreInvocation` of each turn becomes `prompt`; later invocations become `tool_batch`.
It can derive a tool-call id from `stepIdx`.

## Exit codes

The [CLI exit-status table](cli-reference.md#exit-status) defines hook faults, refusals, Git-hook failures, and dispatch results.
