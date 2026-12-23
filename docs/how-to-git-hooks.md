<!-- metadata
title: "How to run checks on commits and pushes"
description: "Install Git hooks, preserve an existing hook, and verify a blocked commit"
type: guide
-->

# How to run checks on commits and pushes

Refuse commits and pushes when a check fails.
You need [gaff](getting-started.md#installation), Git, and a repository with a commit and an `origin` remote.
Work at the repository root on a branch with no staged changes.

Inspect `git config --get core.hooksPath` before installing.
No output with exit 1 selects Git's default hooks directory.
For another directory, complete the delegation below.
Otherwise, continue to [existing hooks](#install-beside-an-existing-hook).

## Delegate from another hook tool

With `core.hooksPath` set, Git ignores gaff's installed scripts even when installation reports `installed`.
A shared hooks directory serves every repository that selects it.
Delegation there makes commits fail in those repositories on a machine without gaff on `PATH`.
Its files outside this repository cannot be staged here.
Add these lines through the other tool's configuration, then run its installation procedure:

| Script | Line |
| --- | --- |
| `pre-commit` | `gaff githook pre-commit "$@" \|\| exit $?` |
| `pre-push` | `gaff githook pre-push "$@" \|\| exit $?` |

For plain scripts, start with `#!/bin/sh` and make each executable.
Pre-push input can be read once; save it for both commands if another command also reads it.
The exit clause preserves failure when another command follows.
Stage each changed repository configuration or script by name.

## Install beside an existing hook

In the repository's own hooks directory (`.git/hooks` in a plain clone), gaff preserves an existing hook as `<hook>.local`.
It runs that hook first when executable.
Remove any call from that hook to `<hook>.local` before installation to prevent recursion.
If another tool's hook and `<hook>.local` both exist, installation stops.
Inspect both and their callers; preserve needed checks through that tool's configuration before freeing the `.local` path.
If a preserved hook fails, gaff's checks do not run.

## Declare and install the check

Create `.gaff/gaff.yml` if absent; otherwise add this entry to its `git` list:

```yaml
git:
  - name: conflict-markers
    on: [pre-commit, pre-push]
    command: [sh, -c, 'git grep --cached -nE "^(<<<<<<<|>>>>>>>) "; test $? -eq 1']
```

The command searches all tracked files in the index, including unchanged files.
At pre-push it checks that same index, not the pushed commits.
Keep custom patterns from matching their own declarations.
Test custom patterns for refusal and success as below.
Install even with delegation: `gaff check` requires scripts in the repository's own hooks directory.

```console
$ gaff init --git
installed: pre-commit, pre-push

$ gaff check
config ok: 0 reminder(s), 0 section(s), 0 guard(s), cap 4096 bytes

```

Installation names preserved hooks, which can run without output.

## Check refusal and success

Create a new `gaff-check.md`:

```markdown
<<<<<<< HEAD
```

Stage it:

```console
$ git add gaff-check.md
```

Attempt `git commit -m "Check hooks"`, then `git push --dry-run origin HEAD`.
Both fail. The check names `gaff-check.md:1` and its conflict marker.
The dry run leaves the remote unchanged.

Remove the example file and commit the configuration, including any staged delegation changes:

```console
$ git rm -q -f gaff-check.md
$ git add .gaff/gaff.yml
$ git commit -q -m "Configure Git checks"
...
gaff: pre-commit: conflict-markers
...

$ git push --dry-run origin HEAD
...
gaff: pre-push: conflict-markers
...

```

Keep the hooks installed; [configure CI](how-to-ci.md) to repeat the checks on GitHub.

## Remove one check

Delete its `git:` entry; keep the hooks for the remaining checks.
Update affected `github:` entries in `.gaff/gaff.yml`, then run `gaff init --github`.
If only one hook has checks left, [select it with `--hook`](how-to-ci.md#choose-the-declaration).
Stage each changed file by name and commit.

## Remove all local checks

Remove delegated lines through the other tool's configuration and rerun its installation.
Uninstall gaff's hooks to restore any preserved hooks:

```console
$ gaff init --git --uninstall
removed: pre-commit, pre-push

```

If CI keeps the checks, retain their declarations and generated workflows.
Plain `gaff check` now exits 1 because the declared hooks are absent.
Use `gaff check --github` to check declarations and workflow files without installed hooks.

Otherwise, remove unused `git:` and `github:` entries and their generated workflows.
Keep unrelated entries; delete an empty `.gaff/gaff.yml`.
In either case, stage each changed or deleted tracked file by name and commit.
Default hook scripts are untracked; repository-tracked delegation scripts need staging too.
