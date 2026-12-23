<!-- metadata
title: "How to require review sign-offs before a push"
description: "Require independent review records, verify a push, and share the notes with CI"
type: guide
-->

# How to require review sign-offs before a push

A sign-off records a review verdict in a Git note on a commit.
You need [gaff](getting-started.md#installation), Git, a GitHub `origin`, and a reviewer: another person or independent agent.
gaff checks the record; it cannot identify who wrote it.
Work at the repository root, with no staged changes, on a change branch ahead of `origin/main`.

Inspect `git config --get core.hooksPath`; no output with exit 1 selects Git's default hooks directory.
For another directory, [delegate its pre-push hook](how-to-git-hooks.md#delegate-from-another-hook-tool).
Resolve [hook-file collisions](how-to-git-hooks.md#install-beside-an-existing-hook) before installation.
If your own workflow occupies `reviews.yml`, choose an unused declaration name.
Change only the `github:` name, workflow filename, and GitHub check name below.

## Declare the review and workflow

Create `.gaff/gaff.yml`, or merge these entries; every listed review requires a sign-off:

```yaml
reviews:
  - review-code
git:
  - name: reviews
    on: [pre-push]
    command: [sh, -c, gaff reviews check]
github:
  - name: reviews
    on: [pull_request]
    steps:
      - name: fetch review notes
        command: [git, fetch, origin, '+refs/notes/*:refs/notes/*']
      - name: install gaff
        uses: cjohnhanson/gaff@main
        with:
          run: 'false'
      - name: run pre-push checks
        command: [gaff, ci, --hook, pre-push]
```

The review check runs in every workflow that runs pre-push checks.
For each existing gaff workflow running pre-push checks, choose by its triggers:

- Pull requests only: add the fetch step before its checks; omit the new `github:` entry.
  Use that workflow's name below.
- Pushes to main too: keep the new pull-request workflow; merge commits lack sign-offs.
  In the existing declaration, replace the checks step with one `use_git` step per `git:` entry except `reviews`.
  If an action runs the checks, set its `run` to `'false'` and add those steps after it.

For an entry named `lint`, the step is:

```text
      - use_git: lint
```

For a workflow gaff does not generate, add the steps after checkout in GitHub's form, on pull requests only.
Omit `github:` and generation; stage that file instead. Its job name identifies GitHub's check.
The fetch overwrites local notes; use it only in workflows.
An uncached gaff build needs Cargo on the runner.
Generation discards manual edits; keep changes in the declaration.

## Install, generate, and commit

```console
$ gaff init --git
installed: pre-push

$ gaff init --github
generated: .github/workflows/reviews.yml

$ gaff check
config ok: 0 reminder(s), 0 section(s), 0 guard(s), cap 4096 bytes

$ gaff reviews
review-code

```

Confirm the workflow's trigger and that fetching notes precedes checks.
Stage it and the configuration, including any delegation changes:

```console
$ git add .gaff/gaff.yml .github/workflows/reviews.yml
$ git commit -q -m "Require review sign-offs"
```

Attempt `git push origin HEAD`. The hook refuses the unsigned commit.

## Choose where to review

For the same clone, the reviewer continues there.
For another clone, the author transfers the unpushed commit with an unused bundle filename:

```sh
git fetch origin
git bundle create ../change.bundle origin/main..HEAD
```

In the reviewer's clone, use the received bundle's path:

```sh
git fetch origin
git fetch ../change.bundle HEAD
git switch --detach FETCH_HEAD
```

## Merge notes

Before each review, the reviewer merges notes in the review clone, including a shared clone.
With separate clones, the author repeats this before pushing the branch.
Check the remote:

```sh
git ls-remote origin refs/notes/reviews
```

If present, fetch and merge; otherwise skip both:

```sh
git fetch origin refs/notes/reviews:refs/notes/origin/reviews
git notes --ref=reviews merge -s cat_sort_uniq origin/reviews
```

Find the commit's SHA:

```console
$ git rev-parse HEAD
...

```

Use it for `<sha>` to inspect the note:

```sh
git notes --ref=reviews show <sha>
```

Before its first review, no note is expected.
[Correct duplicate lines or an old FAIL](#correct-a-note) before pushing.

## Record the review

The reviewer reads the change:

```sh
git fetch origin
git log origin/main..HEAD
git diff origin/main...HEAD
```

Each sign-off is one line, including a matching SHA prefix of 7–64 characters and at least three words of evidence:

```sh
git notes --ref=reviews append -m 'signoff[review-code] PASS <sha> <evidence>' <sha>
```

For a failed review, replace `PASS` with `FAIL`.
Repeat for each required review.
The author's correction is a new commit needing its own reviews and, with separate clones, a new bundle.

### Correct a note

When a verdict changes or a review has two lines, copy the note to an unused filename:

```sh
git notes --ref=reviews show <sha> > ../review-note.txt
```

Keep one verdict per review, preserving other reviews' lines, then replace the note:

```sh
git notes --ref=reviews add -f -F ../review-note.txt <sha>
```

## Push the commit and notes

After passing reviews, the reviewer pushes notes from the clone holding them:

```sh
git push origin refs/notes/reviews
```

If refused, [merge notes](#merge-notes), inspect and correct the note, then retry.
After correcting a note, the author pushes the notes again before the branch so CI receives the correction.
The author pushes the branch:

```sh
git push origin HEAD
```

The push reports `reviews: ok`. Each pushed tip needs its own sign-offs.
Open a pull request and confirm its `reviews` check passes.
Require that check in GitHub's branch rules; `--no-verify` skips local hooks.
