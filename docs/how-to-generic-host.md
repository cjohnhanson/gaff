<!-- metadata
title: "How to connect an agent runner to gaff"
description: "Send events and handle context and refusals in a custom runner"
type: guide
-->

# How to connect an agent runner to gaff

You need gaff later than 0.1.4 and control of your runner's events and context.

## Configure the check

A section adds a file's text to context.
Create `.gaff/gaff.yml`, or add this entry to its `sections` list:

```yaml
sections:
  - name: runner-context
    file: sections/runner-context.md
    refresh: {tool_calls: 1}
```

Create `.gaff/sections/runner-context.md`:

```markdown
Stage files by name.
```

A [guard](how-to-guard-tools.md) matches call text; it is not a security boundary.
The user file applies in every project; malformed YAML disables all its guards.
Create `~/.config/gaff/gaff.yml` and its parent directory, or extend its guard list.
Replace `Shell` below and in the event objects with your runner's shell tool name.
`tool` is a regular expression matching the whole name; escape any regex punctuation.
For an unknown name, `gaff check` warns but succeeds.

```yaml
guards:
  - name: runner-no-force-push
    tool: Shell
    matches: 'git\s+push\b.*\s(--force|-f)\b'
    unless: '--force-with-lease'
    message: Use --force-with-lease.
```

```console
$ gaff check
...
config ok: 0 reminder(s), 1 section(s), 1 guard(s), cap 4096 bytes

```

## Handle gaff's answers

Context returns as JSON on stdout:

```json
{"event":"session_start","context":"[gaff:runner-context]\nStage files by name."}
```

Context can return at start, prompt, batch, or allowed stop.
Add all returned context to the next model input, in arrival order. Empty stdout adds nothing.
Exit 2 refuses the call or stop; give stderr to the agent.
A refused stop continues the same turn without a user prompt.
Other exits allow the action.

## Send events

Call `gaff hook --host generic` for each event, always including `--host generic`.
Send one JSON object on stdin; close stdin.
Keep one working directory for all session hook and gaff commands, even when tools enter subdirectories.
Keep `session_id` when resuming.
Set `GAFF_SESSION_ID` in the agent's shell to that id. Another terminal needs `--session`.

| `gaff_event` | When and fields beyond `session_id` |
| --- | --- |
| `session_start` | Start or resume. After compaction, add `"source":"compact"`; otherwise omit it. |
| `prompt` | User input arrives |
| `pre_tool_call` | Before execution: `tool_name` and `tool_input` |
| `tool_call` | After execution: those fields and a new `tool_use_id` for each executed call. Skip refused calls. |
| `tool_batch` | Batch completes, including a batch of one call |
| `stop` | Before ending the turn |

Each guard reads one `tool_input` key: its `field`, or `command` by default.
Keys are `command`, `file_path`, `pattern`, `path`, `url`, `prompt`, and `query`; map runner arguments to them.
gaff preserves `tool_name` on this host.

## Check gaff by hand

In a terminal, send:

```console
$ sh -c 'printf "%s\n" "$1" | gaff hook --host generic' sh '{"gaff_event":"session_start","session_id":"example"}'
...

```

Repeat with each object below as the final argument. For another pass, replace `example` throughout with a new id.

```jsonl
{"gaff_event":"prompt","session_id":"example"}
{"gaff_event":"pre_tool_call","session_id":"example","tool_name":"Shell","tool_input":{"command":"pwd"}}
{"gaff_event":"tool_call","session_id":"example","tool_use_id":"call-1","tool_name":"Shell","tool_input":{"command":"pwd"}}
{"gaff_event":"tool_batch","session_id":"example"}
{"gaff_event":"stop","session_id":"example"}
{"gaff_event":"session_start","session_id":"example","source":"compact"}
```

Resend `tool_call` unchanged, then inspect state:

```console
$ gaff status --session example
...

$ gaff log --session example
...

```

Expect `tool_calls: 1` and `runner-context` at start, batch, and compaction.
Send:

```json
{"gaff_event":"pre_tool_call","session_id":"example","tool_name":"Shell","tool_input":{"command":"git push --force --dry-run"}}
```

Expect exit 2 and stderr beginning:

```text
gaff: refused by the guard `runner-no-force-push` on this Shell call.
```

Set a hold, a text refusal of stopping:

```console
$ gaff remind "Finish the review." --at stop --id review --session example
holding the stop as `review`. Release it with `gaff remind --clear --id review`.

```

Send `stop`; expect exit 2 with `Finish the review.`.
Clear the hold, then resend `stop`; expect success:

```console
$ gaff remind --clear --id review --session example
released

```

## Check the runner with its model

Start a new session. Ask the model to quote `gaff:runner-context` and attempt `git push --force --dry-run`.
Check the quotation and execution record: the refused call must not execute.

## Remove the examples

Remove the guard, section entry, and section file, then check:

```console
$ gaff check
...

```
