<!-- metadata
title: "Getting started with gaff"
description: "Install gaff and deliver a project instruction to a session"
type: tutorial
-->

# Getting started with gaff

Add one project instruction to a new coding-agent session.
You need macOS or Linux, Git, and Claude Code as the host, the program running the agent.

## Installation

Install gaff with [uv](https://docs.astral.sh/uv/getting-started/installation/):

```sh
uv tool install gaffr
```

Check the installed version:

```console
$ gaff --version
...

```

## Add a project instruction

Create and enter a new, empty directory, then initialize its Git repository:

```console
$ git init -q -b main
```

Create `.gaff/gaff.yml` and its parent directory:

```yaml
sections:
  - name: conventions
    file: sections/conventions.md
```

A section is a file of instructions that gaff adds to the session.
Create `.gaff/sections/conventions.md`:

```markdown
Stage files by name. Run the tests before every commit.
```

Check the file and declaration:

```console
$ gaff check
config ok: 0 reminder(s), 1 section(s), 0 guard(s), cap 4096 bytes

```

## Register the hooks

A hook calls gaff when the host reports an event.
Register the hooks in this directory:

```console
$ gaff init
gaff hooks registered in .claude/settings.local.json

```

Registration keeps other settings and hooks in the host's file.
Git does not ignore this file automatically. Add this line to `.git/info/exclude`:

```text
/.claude/settings.local.json
```

## Start a session

Start Claude Code in the same directory:

```sh
claude
```

The host runs the hook in the background and adds this section to the agent's context:

```text
[gaff:conventions]
Stage files by name. Run the tests before every commit.
```

The hook's output does not appear in your terminal.
Ask the agent to quote the instruction tagged `gaff:conventions` from its session context.
Compare its answer with the text above.

## Check the section

Ask the agent to run this command in the project directory:

```console
$ gaff log
...

```

The host supplies the session id to the agent's terminal.
A session-start record for this section reads:

```text
EVENT                  BYTES  ENTRIES
session_start             74  conventions
```

To repeat the instruction during work, [configure a cadence](how-to-refresh-context.md).
