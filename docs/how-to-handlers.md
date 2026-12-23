<!-- metadata
title: "How to add command output to a session"
description: "Run a branch-state handler in one trusted directory and check its context"
type: guide
-->

# How to add command output to a session

A handler runs a command and adds its standard output to the agent's context.
You need [gaff](getting-started.md#installation), Git, and a [supported host](configuration.md#host-adapters-and-the-event-vocabulary), the program running the agent.
This example uses Claude Code.
Work at your repository's root.

## Locate the command

Find Git's absolute executable path:

```sh
command -v git
```

Check the output the handler will collect:

```console
$ git status --short --branch
...

```

## Declare the handler

Create `~/.config/gaff/handlers.yml` and its parent directory if absent; otherwise add this entry to its existing `handlers` list.
Replace `/usr/bin/git` if your executable has another absolute path.
Find the resolved root path:

```console
$ git rev-parse --show-toplevel
...

```

Use that output for `/absolute/path/to/project`:

```yaml
handlers:
  - name: branch
    events: [session_start, prompt]
    every: {prompts: 2}
    command: [/usr/bin/git, status, --short, --branch]
    timeout_ms: 300
    max_bytes: 1024
    when:
      cwd_prefix: /absolute/path/to/project
```

Context handlers require `every`, a cadence counted in `prompts` or `tool_calls`; blocking handlers reject it.
This handler runs at session start, then every second prompt.

## Trust the directory

Trust permits all user handlers in this directory.
A command can read project configuration, such as `.git/config`. Inspect it before granting trust.
Run these commands in your terminal at the repository root:

```console
$ gaff check --handlers
ok   branch -> /usr/bin/git status --short --branch
note: this directory is not trusted, so no handler runs here. Run `gaff trust`.

$ gaff trust
...
consent is per directory. Another directory needs its own `gaff trust`.

```

## Register the hooks

For Claude Code, run:

```console
$ gaff init
gaff hooks registered in .claude/settings.local.json

```

Exclude `/.claude/settings.local.json` in the file named by `git rev-parse --git-path info/exclude`.
For another host, follow its [setup guide](configuration.md#host-adapters-and-the-event-vocabulary) instead of this registration step.

```console
$ gaff doctor
...

```

Confirm that doctor lists the handler and reports this directory as trusted; `generic` has no registered hooks.
Without a `gaff.yml`, doctor also reports `guards: NONE ACTIVE` and says the configuration did not load; handlers still work.

## Check the output

Start a new interactive session here; `codex exec` has no second prompt.
Keep a second terminal at the same repository root.
In your first prompt, ask the agent to quote the context tagged `gaff:handler:branch`.
Compare its answer with `git status --short --branch` in the second terminal.
There, create an empty, unignored file with an unused name, such as `example.md`, before your second prompt.
In that prompt, ask the agent to quote the new handler context; it must include `?? example.md`.
Then ask the agent to run this command in its session:

```console
$ gaff log
...

```

Look for `handler:branch` in a `session_start` row and a later `prompt` row.
On `generic`, add `--session` with the runner's session id.
Delete the example file in the second terminal.

## Find missing output

In the second terminal, repeat the handler check and directory diagnostics:

```console
$ gaff check --handlers
ok   branch -> /usr/bin/git status --short --branch

$ gaff doctor
...

```

Check that the executable exists and doctor reports this directory as trusted.
Check `cwd_prefix` against the resolved root printed above; a mismatched path gives no output or warning.
An untrusted directory produces a warning whenever this handler is due.
For timeouts or clipped output, check the [handler limits](configuration.md#handlers).

The [directory condition](configuration.md#handlers) includes subdirectories; each still needs its own trust grant.
Keep `branch` for this project, or remove its entry from `handlers.yml` when no longer needed.
