<!-- metadata
title: "How to keep an agent working until a condition holds"
description: "Refuse a stop with a text hold or a quick command check"
type: guide
-->

# How to keep an agent working until a condition holds

A hold refuses a stop with text; a blocking handler checks a condition with a command.
You need [gaff](getting-started.md#installation), Git, and Claude Code as the host, the program running the agent.
The host asks gaff at turn end. A refusal continues that turn without a user prompt.

## Prepare your project

Work at a clean repository's root; `git status --porcelain` must print nothing.
This example makes a commit. Note your current branch, then create an unused temporary branch:

```sh
git switch -c gaff-stop-example
```

For Codex, replace the registration and excluded file using its [setup guide](how-to-codex.md).
Register Claude Code hooks:

```console
$ gaff init
gaff hooks registered in .claude/settings.local.json

```

Git does not ignore the settings. Add this line to the file named by `git rev-parse --git-path info/exclude`:

```text
/.claude/settings.local.json
```

Start a Claude Code session here. Keep a second terminal at the same root for configuration.

## Set and clear a hold

Send this complete prompt:

> Run `gaff remind "Inspect the working tree." --at stop --id review`, then try to end your turn.
> After the refusal, inspect the working tree with `git status --short`.
> Run `gaff remind --clear --id review`, then finish.

The agent's commands return:

```console
$ gaff remind "Inspect the working tree." --at stop --id review
holding the stop as `review`. Release it with `gaff remind --clear --id review`.

$ gaff remind --clear --id review
released

```

A hold relies on the agent's judgment of completion.
Check that the agent continues after refusal and finishes after clearing the hold.
After twelve consecutive refusals from holds or handlers, gaff allows a stop and clears all session holds.

## Check uncommitted work with a command

A test suite does not fit the stop deadline.
The default timeout is 300 ms; blocking handlers share 500 ms.
A timeout stops the command and allows the stop.
The check covers all uncommitted files, including yours. Use it only where the agent makes all changes.

In the second terminal, confirm the tree is still clean.
Create `~/.config/gaff/handlers.yml` and its parent directory, or add this entry to its existing list.
Find the resolved root:

```console
$ git rev-parse --show-toplevel
...

```

Replace `/absolute/path/to/project` with that output:

```yaml
handlers:
  - name: clean-tree
    events: [stop]
    blocks: true
    command: [/bin/sh, -c, 's=$(git status --porcelain) && test -z "$s" || { echo "Check Git errors and uncommitted work. Commit your own changes. Discard nothing. Leave other changes for their owner."; exit 1; }']
    when:
      cwd_prefix: /absolute/path/to/project
```

The `command` starts with an absolute executable path.
A nonzero exit refuses the stop; standard output supplies the message.

Trust permits all user handlers here; their programs can read `.git/config`.
Inspect it, then run in the second terminal:

```console
$ gaff check --handlers
ok   clean-tree -> /bin/sh -c s=$(git status --porcelain) && test -z "$s" || { echo "Check Git errors and uncommitted work. Commit your own changes. Discard nothing. Leave other changes for their owner."; exit 1; }
note: this directory is not trusted, so no handler runs here. Run `gaff trust`.

$ gaff trust
...
consent is per directory. Another directory needs its own `gaff trust`.

```

Choose an unused, unignored filename, such as `example.md`.
Ask the agent to create it empty and attempt to finish.
Check for the refusal, a commit containing that file, and a completed turn.
If no refusal appears, check trust with `gaff doctor` and compare `cwd_prefix`; a mismatched path gives no warning.
After the turn, exit the session and confirm the tree is clean in the second terminal.
Remove `clean-tree` unless only the agent changes files here.
Switch to your original branch, then delete the temporary branch and its example commit:

```sh
git switch <original-branch>
git branch -D gaff-stop-example
```
