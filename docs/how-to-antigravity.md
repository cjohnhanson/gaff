<!-- metadata
title: "How to use gaff with the Antigravity CLI"
description: "Register Antigravity hooks and check context delivery"
type: guide
-->

# How to use gaff with the Antigravity CLI

Connect gaff to the Antigravity CLI for session context and tool-call refusals.
You need the Antigravity CLI as the host, the program running the agent, and a version of gaff later than 0.1.4.

## Register the hooks

Run this in the workspace root:

```console
$ gaff init --host agy
gaff hooks registered in .agents/hooks.json

```

## Add and check context

A section is a file of project instructions.
Create `.gaff/gaff.yml`, or add this section to its existing list:

```yaml
sections:
  - name: agy-context
    file: sections/agy-context.md
```

Create `.gaff/sections/agy-context.md`:

```markdown
Stage files by name.
```

```console
$ gaff check
config ok: 0 reminder(s), 1 section(s), 0 guard(s), cap 4096 bytes

```

Start a fresh Antigravity session here and ask the agent to quote the instruction tagged `gaff:agy-context`.
Then ask the agent to run this in its terminal:

```console
$ gaff log
...

```

Look for `agy-context` in a `session_start` row.

## Account for delivery and stop support

Use the [cadence guide](how-to-refresh-context.md) to repeat text after an interval of tool calls or prompts.
Text due during a turn can arrive before the next model call.

[Guards](how-to-guard-tools.md) refuse matching tool calls through the host's documented JSON decision.
This host has no registered stop hook.
[Holds and blocking handlers](how-to-hold-stop.md), which refuse stops using text or a command check, do not run here.

## Remove the registration

When you no longer want these hooks, remove them:

```console
$ gaff init --host agy --uninstall
gaff hooks removed from .agents/hooks.json

```
