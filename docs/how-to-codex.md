<!-- metadata
title: "How to use gaff with Codex"
description: "Register Codex hooks and check context delivery"
type: guide
-->

# How to use gaff with Codex

Connect gaff to Codex as the host, the program running the agent.
You need Codex and a version of gaff later than 0.1.4.

## Register and trust the hooks

Run this in the project directory:

```console
$ gaff init --host codex
gaff hooks registered in .codex/hooks.json
Codex runs a project hook only after you trust it. Open codex in this repo and approve the gaff hooks in /hooks.

```

Open Codex here and approve the gaff hooks through `/hooks`.
This follows [Codex's hook documentation](https://developers.openai.com/codex/hooks).
A [handler](how-to-handlers.md), a command that supplies context or refuses a stop, also needs gaff's directory trust.

## Add and check context

A section is a file of project instructions.
Create `.gaff/gaff.yml`, or add this section to its existing list:

```yaml
sections:
  - name: codex-context
    file: sections/codex-context.md
```

Create `.gaff/sections/codex-context.md`:

```markdown
Stage files by name.
```

```console
$ gaff check
config ok: 0 reminder(s), 1 section(s), 0 guard(s), cap 4096 bytes

$ gaff doctor
...

```

Confirm that doctor reports registered Codex hooks.
Start a fresh Codex session here.
Ask the agent to quote `gaff:codex-context`, then run `gaff log` and show its output.
Its shell has the session id:

```console
$ gaff log
...

```

Look for `codex-context` in a `session_start` row.

## Account for delivery timing

Codex receives context at session start and user prompts.
Text that becomes due during a turn waits until the next prompt.
In a single-turn `codex exec` run, it does not arrive: there is no later prompt or stop-context delivery.
Use the [cadence guide](how-to-refresh-context.md) to repeat text after an interval of tool calls or prompts.

[Guards](how-to-guard-tools.md) refuse matching tool calls.
Codex file edits reach guards as `Edit`, with each patch path in `file_path`.
[Holds and blocking handlers](how-to-hold-stop.md) both refuse stops.

## Remove the registration

When you no longer want these hooks, remove them:

```console
$ gaff init --host codex --uninstall
gaff hooks removed from .codex/hooks.json

```
