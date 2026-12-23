<!-- metadata
title: "CLI reference"
description: "Command options, session selection, output, and exit status"
type: reference
-->

# CLI reference

The command help appears below. The [configuration reference](configuration.md) describes fields and runtime limits.
Start with the [tutorial](getting-started.md) for installation and a first session.

The manual is available through `man gaff` with Homebrew and Nix packages.
Release archives carry `man/gaff.1`; the repository keeps it at `docs/man/gaff.1`.

<!-- Begin generated CLI help: cargo test --test docs -->

## gaff

```console
$ gaff --help
gaff — a context-lifecycle handler for coding agents

Usage: gaff <command> [options]

Commands:
  hook             Handle one hook event from stdin (the harness calls this)
  remind <text> --after N [--id ID]
                   Schedule a one-shot reminder N tool calls ahead
  remind <text> --at stop [--times N] [--id ID]
                   Hold the stop until cleared, or for N refusals
  remind --clear [--id ID]
                   Release one hold, or every hold when no id is given
  status           Print the counters, pending entries, and one-shots as JSON
  init [--host H]  Register the agent hooks in the host's settings file
                   (--uninstall removes them)
  init --git       Write the git hook scripts declared in the config
                   (--uninstall removes them)
  init --github    Generate the workflows declared in the config
  githook <name>   Run one git hook (the installed scripts call this)
  check            Validate the user config and .gaff/gaff.yml together
                   (--handlers checks the user guards and handlers.yml;
                    --github reports a workflow that drifted)
  trust            Allow handlers in this directory (--help says more)
  allow <guard>    Let the next call that guard would refuse through,
                   once
  doctor           Show what is live in this clone
  profile [show]   Show the active profile
  profile list     List the declared profiles and who may set each
  profile set <name>
                   Switch this session to a profile
  run <agent>      Dispatch a hook agent through its runner and map its
                   verdict to an exit code (0 admits, 2 refuses)
  log              Show the injection audit trail for a session
  docs [topic]     Print the bundled documentation
                   (search <word>: the topics that hold the word)
  ci [--hook H]    Run the declared git gates against HEAD, as CI does
  reviews          Print the reviews a change must pass, one to a line
  reviews check    Refuse a push whose tips name no review (reads stdin)
  prime            Print what gaff is and how to use it, for an agent's context

Options:
  --session ID     The session for remind, status, allow, profile, and log,
                   after the command and any subcommand
                   (gaff profile show --session ID). Without it,
                   GAFF_SESSION_ID or the host's variable
                   (CLAUDE_CODE_SESSION_ID for Claude Code) names it.
  -h, --help       Print this help
  -V, --version    Print the version

A hook exits 0 or 1, so a gaff fault never blocks a session. On agy, a
fault exits 0. A guard refuses a tool call with 2, and on agy with a
deny decision on stdout and exit 0. A hold refuses a stop with 2, run
refuses with 2, and githook returns the failing command's own code.

```

## gaff trust

```console
$ gaff trust --help
gaff trust

Allow handlers in this directory. Consent is per directory:
the record holds one path, and another directory needs its own
grant. It is recorded in ~/.config/gaff/trusted.

To revoke, remove that directory's line from that file.

gaff does not refuse this from an agent. The grant is visible,
but it is not a sandbox: an agent that can write your home
directory can edit the record.

```

<!-- End generated CLI help -->

## Command options

The command names below follow the executable name.
Options belong after the command and any subcommand.
Codex, Antigravity, hook `--host` and `--event`, and the bundled `cli-reference` page require a version later than 0.1.4.

| Command | Options and behavior |
| --- | --- |
| `hook` | Reads one JSON event from stdin. `--host` selects a [host adapter](configuration.md#host-adapters-and-the-event-vocabulary); `--event` supplies a missing host-native event name. |
| `init` | Registers Claude Code by default. `--host` accepts `claude-code`, `codex`, or `agy`. `--uninstall` removes gaff entries. See [project setup and host requirements](configuration.md#host-adapters-and-the-event-vocabulary). |
| `init --command <command>` | Registers host events using the supplied string, such as `"/opt/gaff/gaff hook"`. Needs no existing registration. Codex appends ` --host codex`; Antigravity appends ` --host agy --event <event>`. Excludes Git hooks and workflows. |
| `init --git` | Installs scripts for declared Git hooks. `--uninstall` restores preserved hooks. See [hook directories and delegation](configuration.md#git-hooks). |
| `init --github` | Generates `.github/workflows/<name>.yml`. Files gaff did not generate block all writes; regeneration discards edits to gaff-generated files. See [workflow file rules](configuration.md#github-workflows). |
| `remind <text> --after N` | Schedules a one-shot reminder N counted tool calls ahead. `--id` names it; reusing an id reschedules it. |
| `remind <text> --at stop` | Creates a hold, a text refusal of the stop. `--times N` bounds its refusals; `--id` names it. See [stop limits](configuration.md#refusing-a-stop) and [host support](configuration.md#host-adapters-and-the-event-vocabulary). |
| `remind --clear` | Clears holds. `--id` selects one; without it, all session holds clear. Scheduled one-shot reminders remain. |
| `status` | Prints session counters, pending entries, and one-shot reminders as JSON. |
| `log` | Prints the session's injection log. |
| `allow <guard>` | Allows one matching call in the selected session. The [guard](configuration.md#guards) must exist outside profiles in the user file. |
| `profile show` | Prints the selected [profile](configuration.md#profiles), a named configuration. Omitting `show` has the same effect. |
| `profile list` | Prints declared profiles and who may select them. |
| `profile set <name>` | Changes the session's profile, subject to the transition policy. |
| `trust` | Records the current directory as trusted for handlers and hook-agent dispatch. |
| `check` | Validates both `gaff.yml` files and user guards; does not read `handlers.yml`. Exits 1 for declared Git hooks not installed, or missing, drifted, blocked, or orphaned workflows. See [workflow file rules](configuration.md#github-workflows). |
| `check --handlers` | Checks user guards and `handlers.yml`, excluding repository configuration. |
| `check --github` | Checks Git and workflow declarations and workflow files, excluding guards, sections, and installed hooks. Missing, drifted, blocked, or orphaned workflows fail. |
| `doctor` | Reports configuration, state location, registered hooks, active guards, and handlers. |
| `githook <name>` | Runs that hook's entries, forwarding following arguments and pre-push stdin. See [hook setup](how-to-git-hooks.md). |
| `ci` | Requires entries for both `pre-commit` and `pre-push`, then runs them in that order. On GitHub pull requests, pre-push checks receive the branch head, not the checked-out merge commit. Missing, drifted, blocked, or orphaned workflows fail. |
| `ci --hook <name>` | Selects a hook; the flag can repeat. A requested hook without entries fails. Workflow files are checked too. |
| `reviews` | Prints user review names first, then repository names not already present. Requires an explicit repository policy. |
| `reviews check` | Checks required sign-offs on pushed tips from stdin. Exits 1 without a repository `reviews:` key. An empty repository list still requires the user's reviews. Takes no arguments. See [review requirements](configuration.md#reviews) and [setup](how-to-reviews.md). |
| `run <name>` | Dispatches a declared [hook agent](configuration.md#hook-agents) and maps its verdict to an exit status. Requires directory trust. Clears the child environment, then supplies the [allowed variables](configuration.md#handlers); the entry's `profile` supplies `GAFF_PROFILE`, not the parent's value. |
| `docs` | Lists bundled topics. A topic argument prints its Markdown; `search <word>` lists matching topics. |
| `prime` | Prints a fixed introduction for agent context. |

The `generic` adapter has no initializer. Its caller supplies events directly.
See [host setup](configuration.md#host-adapters-and-the-event-vocabulary).
Hook `--host` and `GAFF_HOST` accept `claude-code`, `codex`, `agy`, and `generic`.
Without either, a payload with `gaff_event` selects `generic`; otherwise gaff detects the host, falling back to Claude Code.
`--event` alone does not select `generic`; use `--host generic` or `GAFF_HOST=generic`.
Hook `--event` uses the host's vocabulary: `SessionStart` for Claude Code, for example, and `session_start` for generic.
Unknown event names do nothing and exit 0.
Review checking requires one valid PASS line per required review, with a matching SHA and at least three words of evidence.
Missing, duplicate, FAIL, or wrong-commit lines fail the check.
A pre-push entry runs `[sh, -c, gaff reviews check]` so Git's remote arguments do not reach the check.

## Session selection

The session-aware commands are `remind`, `status`, `allow`, `profile`, and `log`.
Selection uses `--session`, then `GAFF_SESSION_ID`, then a host variable:

| Host | Variable |
| --- | --- |
| Claude Code | `CLAUDE_CODE_SESSION_ID` |
| Codex | `CODEX_THREAD_ID` |
| Antigravity CLI | `ANTIGRAVITY_CONVERSATION_ID` |

Conflicting host-variable values require an explicit selection.
A terminal outside the host can lack these variables.
The agent can run the command in its own terminal or report its session id for use with `--session`.
Commands must use the session's working directory unless the session and commands set `GAFF_STATE_DIR` to the same absolute path.
A subdirectory has separate state; clearing a hold there prints `released` but leaves the original directory's hold active.
Without a session id, `status`, `remind`, `allow`, and `profile set` exit 1; `log` lists known sessions.
`profile show` and `profile list` work without one.

## Output

Status contains `tool_calls`, `prompts`, `pending`, and `oneshots`.
Each one-shot reminder has `id`, its target count `at`, and `fired`.
Status does not list holds.
Clearing holds prints `released` even when no hold matched.

The log prints `EVENT`, `BYTES`, and `ENTRIES` for nonempty prepared context.
It records output before printing, not confirmation from the host.
See [the audit trail](configuration.md#the-injection-audit-trail).

Workflow checking prints `ok`, `MISSING`, `DRIFTED`, `BLOCKED`, or `ORPHAN` per workflow.
`BLOCKED` means a file gaff did not generate occupies a declared path.
`ORPHAN` means a generated workflow has no declaration; generation does not delete it.
Review listing prints one required name per line.
An absent repository review policy fails; an empty repository policy prints nothing when the user declares no reviews.

## Exit status

Hook faults must not stop the agent; declared refusals use the host's refusal protocol.

| Command or result | Status |
| --- | --- |
| Successful command | 0 |
| Hook passthrough, including an invalid guard pattern or malformed user configuration | 0 |
| Hook input or internal fault | 0 or 1; Antigravity uses 0 without output |
| Guard refusal on Antigravity | 0 with a JSON deny decision and reason on stdout; reason also on stderr |
| Guard, hold, or blocking-handler refusal on other hosts | 2 with the reason on stderr |
| Named hook-agent dispatch without a successful pass verdict | 2 |
| `run` in an untrusted directory | 2 |
| `run` without an agent name | 1 |
| Failing Git-hook entry | The command's failure code |
| Git hook with invalid configuration | 1 |
| Validation failure, workflow drift, or failed review check | 1 |
| Missing required CI hook | 1 |
| Bad arguments or failed CLI operation | 1 |

Adapters determine whether a host honors a refusal; see the [capability table](configuration.md#host-adapters-and-the-event-vocabulary).
A handler timeout does not refuse a stop.
A broken guard pattern allows the call unless another guard refuses it.
The hook reports the [pattern error](configuration.md#guards) on standard error.

## Environment

| Variable | Meaning |
| --- | --- |
| `GAFF_STATE_DIR` | Sets the state directory itself; an absolute path shares state across working directories. Relative paths use each working directory. |
| `XDG_STATE_HOME` | Parent of the default state directory; otherwise `~/.local/state` |
| `GAFF_PROFILE` | [Profile selection](configuration.md#profiles), subject to transition rules |
| `GAFF_HANDLERS=off` | Disables handlers |
| `GAFF_HOST` | Hook adapter when `--host` is absent; see [host names](#command-options) |
| `GAFF_SESSION_ID` | Session id before host variables; see [selection order](#session-selection) |
| `CLAUDE_CODE_SESSION_ID` | Claude Code session id |
| `CODEX_THREAD_ID` | Codex session id |
| `ANTIGRAVITY_CONVERSATION_ID` | Antigravity session id |
| `HOME` | User configuration and default state paths |

The [handler reference](configuration.md#handlers) lists the separate child-process environment.
