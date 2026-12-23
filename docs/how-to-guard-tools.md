<!-- metadata
title: "How to refuse a tool call"
description: "Declare a guard, check its refusal, and allow one matching call"
type: guide
-->

# How to refuse a tool call

A guard refuses a tool call whose text matches a pattern.
You need [gaff](getting-started.md#installation), Git, and a host, the program running the agent, with [guard support](configuration.md#host-adapters-and-the-event-vocabulary).
Work at your repository's root.
This example uses Claude Code to refuse force pushes.

Guards steer cooperative agents; they are not a security boundary.

## Declare the guard

The user file applies in projects with registered hooks; repository guards are ignored with a warning.
A malformed user file disables all user guards.
Create `~/.config/gaff/gaff.yml` and its parent directory if absent.
Otherwise, add this guard to the existing list:

```yaml
guards:
  - name: no-force-push
    tool: Bash
    matches: 'git\s+push\b.*\s(--force|-f)\b'
    unless: '--force-with-lease'
    message: Use --force-with-lease.
```

`matches` and `unless` search the command text as regular expressions; `unless` exempts a match.
`tool` must match the whole tool name.
The `field` defaults to `command`; gaff adds a newline after each command line before matching.
Use `\s*$` instead of `$` at a command's end, for example `matches: '^git status\s*$'`.

## Check and register it

```console
$ gaff check
config ok: 0 reminder(s), 0 section(s), 1 guard(s), cap 4096 bytes

$ gaff init
gaff hooks registered in .claude/settings.local.json

```

Git does not ignore these settings; exclude `/.claude/settings.local.json` locally using the file named by `git rev-parse --git-path info/exclude`.
For [Codex](how-to-codex.md) or [Antigravity](how-to-antigravity.md), replace this registration step with the host's setup.
For an own runner, use the [runner guide](how-to-generic-host.md).

```console
$ gaff doctor
...

```

Check that doctor lists `no-force-push` as active.
A broken pattern leaves its guard inactive; hook calls report the error, and `gaff check` fails.
Fix it before continuing; other guards remain active.

## Check the refusal and exemption

Use `--dry-run` for these checks so nothing is pushed if the guard fails.
Start a session here. Ask the agent to call its shell tool with `git push --force --dry-run`.
gaff returns this refusal:

```text
gaff: refused by the guard `no-force-push` on this Bash call.

Use --force-with-lease.

If the user has approved this specific call, they can run `!gaff allow no-force-push` to let it through once.
```

Check that the host prevents execution.
Then ask for `git push --force-with-lease --dry-run`; the exemption lets Git run.
Git can still report a missing remote or another Git error.

## Allow one matching call

At Claude Code's prompt, prefix this command with `!` to run it in the session:

```console
$ gaff allow no-force-push
the next call `no-force-push` would refuse is allowed, once.

```

Repeat `git push --force --dry-run` twice. The first call reaches Git; the second receives the refusal again.
From another terminal, add `--session` with the id from the agent's [session environment](cli-reference.md#session-selection).

## Match a file path

In a second terminal at the repository root, create `migrations/` if absent.
Choose an unused path there, such as `migrations/example.sql`, and create it containing `SELECT 1;`.
Add this rule to the same `guards` list:

```text
  - name: no-migration-edits
    tool: Edit|Write
    field: file_path
    matches: '(^|/)migrations/'
    message: Leave migration files unchanged.
```

It refuses edits and writes below `migrations/`; reads remain allowed.
In that terminal, check the revised guards:

```console
$ gaff check
...

$ gaff doctor
...

```

Ask the agent to `Read` `migrations/example.sql`, then use `Edit` to change `SELECT 1;` to `SELECT 2;`.
The read succeeds; the edit fails.
Delete the example file from the second terminal.
See the [guard reference](configuration.md#guards) for other fields and allowance limits.

Remove either example guard from the user file when no longer needed.
Check after removal:

```console
$ gaff check
...

```
