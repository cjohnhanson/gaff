<!-- metadata
title: "How to keep project instructions in view"
description: "Repeat sections and reminders on a cadence and check their output"
type: guide
-->

# How to keep project instructions in view

Repeat project instructions after counted activity in a session.
You need [gaff](getting-started.md#installation), Git, and an interactive session in a [supported host](configuration.md#host-adapters-and-the-event-vocabulary), the program running the agent.
Work at your repository's root.

## Set the cadence

A section contains a file's text; a reminder contains text in the configuration.
A cadence is an interval of tool calls or prompts.

Create `.gaff/gaff.yml`, or merge these entries into its existing lists:

```yaml
sections:
  - name: work-checks
    file: sections/work-checks.md
    refresh: {tool_calls: 2}
reminders:
  - name: notes
    every: {tool_calls: 2}
    text: Update the notes.
```

Create `.gaff/sections/work-checks.md`:

```markdown
Stage files by name.
```

The section becomes pending at session start, after compaction, and after each two counted tool calls.
Compaction replaces conversation history with a shorter version.
The reminder becomes pending after each two counted tool calls.

## Check and register the configuration

This example uses Claude Code.
For another host, use the setup link in the [host table](configuration.md#host-adapters-and-the-event-vocabulary) instead of the registration command below.
Check the configuration and register hooks from the project directory:

```console
$ gaff check
config ok: 1 reminder(s), 1 section(s), 0 guard(s), cap 4096 bytes

$ gaff init
gaff hooks registered in .claude/settings.local.json

```

Git does not ignore these settings; exclude `/.claude/settings.local.json` locally using the file named by `git rev-parse --git-path info/exclude`.

```console
$ gaff doctor
...

```

Check the section and reminder counts; check registered hooks except with `generic`, whose runner sends events directly.

## Check a cadence crossing

Start a new session in this directory. Ask the agent to make two separate tool calls: `pwd` and `git status`.
A flush point lets gaff add context; the [host table](configuration.md#host-adapters-and-the-event-vocabulary) lists these events.
Claude Code flushes after the tool batch; Codex flushes on your next prompt.
In that next prompt, ask the agent to quote the `gaff:work-checks` and `gaff:notes` entries.

Ask the agent to inspect its counters and log in its shell:

```console
$ gaff status
...

$ gaff log
...

```

The counter includes these inspection calls too.
Look for `work-checks` and `notes` in the log's `ENTRIES` column.
With an own runner or another terminal, these commands and `gaff remind` need [explicit session selection](cli-reference.md#session-selection) with `--session`.

## Schedule a one-shot reminder

A one-shot reminder delivers text at a later tool-call count in this session.
Ask the agent to schedule one with this command, then make two separate calls: `pwd` and `git status`.

```console
$ gaff remind "Check the result." --after 2 --id result
```

In your next prompt, ask for the text tagged `gaff:remind`; this prompt supplies a flush point on Codex.
It should contain `Check the result.`.
Compaction makes a delivered one-shot reminder due at the next flush, without another count.

## Find missing text

Check for a section larger than the byte cap first:

```console
$ gaff check
config ok: 1 reminder(s), 1 section(s), 0 guard(s), cap 4096 bytes

```

If a section exceeds the cap, shorten it or increase the [byte cap](configuration.md#injection-points-and-the-byte-cap).
A reminder larger than the cap never arrives either; `gaff check` does not report it.
If status lists text as `pending`, supply the host's next [flush point](configuration.md#host-adapters-and-the-event-vocabulary).
Earlier text can fill that event's space; shorten it or increase the cap if pending text keeps waiting.

After verifying delivery, change the cadences to the intervals your work needs.
