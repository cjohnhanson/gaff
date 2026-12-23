<!-- metadata
title: "How to run the same checks in CI"
description: "Generate a GitHub workflow, run its checks locally, and detect drift"
type: guide
-->

# How to run the same checks in CI

Generate a GitHub workflow for the repository's Git checks.
You need [gaff](getting-started.md#installation), Git, a GitHub repository with a commit, and the programs those checks call.
Work at the repository root on a change branch with no staged changes.

CI needs no local Git hooks.
Without installed hooks, declared `git:` entries make plain `gaff check` exit 1.
Use `gaff check --github` to check Git and workflow declarations and workflow files without checking installed hooks.

## Choose the declaration

Check whether `.github/workflows/gate.yml` exists.
If it is your own workflow, choose an unused declaration name; keep the existing file.
Use that name instead of `gate` below, in filenames, output, and GitHub.
Generation replaces gaff-generated files, discarding manual edits; keep changes in `.gaff/gaff.yml`.

Existing checks are entries under `git:` in `.gaff/gaff.yml`; `gaff ci` does not run scripts from a hooks directory.
With those entries, add only `github:` below.
Otherwise, add both entries; create the file if absent:

```yaml
git:
  - name: conflict-markers
    on: [pre-commit, pre-push]
    command: [sh, -c, 'git grep --cached -nE "^(<<<<<<<|>>>>>>>) "; test $? -eq 1']
github:
  - name: gate
    on: [pull_request]
    steps:
      - name: gaff
        uses: cjohnhanson/gaff@main
```

The example searches all tracked files in the index, including unchanged files.
GitHub checks its checkout's index.
Keep custom patterns from matching their own declarations.

With checks on both hooks, keep this workflow and use `gaff ci` locally.
The action installs gaff from `main` and runs that command.

With checks on pre-push alone, use `gaff ci --hook pre-push` locally and replace `steps` with:

```text
    steps:
      - name: install gaff
        uses: cjohnhanson/gaff@main
        with:
          run: 'false'
      - name: run pre-push checks
        command: [gaff, ci, --hook, pre-push]
```

For pre-commit alone, replace `pre-push` with `pre-commit` in this choice.
`run: 'false'` skips the action's default checks.

For required reviews, [declare the pre-push review check](how-to-reviews.md#declare-the-review-and-workflow) and include pre-push checks in the workflow.
Insert this step before the checks, including an action that runs them:

```text
      - name: fetch review notes
        command: [git, fetch, origin, '+refs/notes/*:refs/notes/*']
```

This fetch overwrites local notes; use it only in workflows.
Before the local CI check and push, obtain [sign-offs](how-to-reviews.md#choose-where-to-review) on the committed change.

An uncached gaff build needs Cargo on the runner.
Add installation steps for other required programs before the checks.
Use `command` arrays, not GitHub's `run` field; see [workflow fields](configuration.md#github-workflows).

## Generate and inspect

```console
$ gaff init --github
generated: .github/workflows/gate.yml

$ gaff check --github
ok      gate

```

Open the generated file. Check its trigger, checkout, and step order.

Add a comment at its end. Run `gaff check --github`; it reports `DRIFTED`.
The CI command also fails.
Regenerate and check for `ok`.
For `MISSING`, generate the file; for `ORPHAN`, delete the obsolete generated file and check again.
`BLOCKED` means gaff treats the file as one it did not generate.
For your own workflow, choose another declaration name; do not delete it or add gaff's first line.
For a generated file with an altered first line, delete the file and generate again.

## Commit and run the checks

```console
$ git add .gaff/gaff.yml .github/workflows/gate.yml
$ git commit -q -m "Configure CI checks"
```

If reviews are required, obtain their sign-offs now.
Run the local command selected above. With the example checks:

```console
$ gaff ci
gaff: pre-commit: conflict-markers
gaff: pre-push: conflict-markers
gaff ci: ok

```

Expect your own check names for existing checks.
With required reviews, [push the review notes](how-to-reviews.md#push-the-commit-and-notes) first.
Push the branch and open a pull request.
Confirm the selected checks pass in its `gate` job.
For a missing program, add its installation step, regenerate, and commit.
Obtain any required sign-offs and push their notes before pushing the branch again.
