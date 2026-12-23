---
name: release
description: Cut a greenlight release end to end — version bump, local build/tarball check, wait for the Release workflow's build legs on main, tag, approve the draft, publish, then verify the Homebrew tap cask, the v0 action tag, the installers and the assets. Use when asked to release, ship, tag, publish or cut a version (e.g. "release 0.3.0", "ship a patch"), to finish or check on a release in progress, or to fix a release whose tap/action-tag/verify step failed.
argument-hint: "[VERSION | patch | minor | major] [draft | approve | publish]"
---

# Releasing greenlight

`tools/release/release.sh` (call it `R` below) does each step with short, fixed output.
`.github/workflows/release.yml` does the builds, checks, draft, tap push and install checks. Drive
the release through `R`. Don't read release.yml, docs/RELEASING.md or the other tools/release
scripts unless a step fails and its output doesn't explain why.

## Keep it cheap

- One `R` call per step. Its output is the state, so don't double-check it with `gh run view`,
  `gh release view` or `git log`. Ignore its `next:` hints when they go past the stop point the
  user chose.
- Never `gh run watch`, and never print a whole log. When a run fails, `R wait` (the tag's run) and
  `R tag --wait` (main's) print each failed job's last 25 lines and the path of the full log. To dig further, `grep -nE 'FAILED|panicked|error'`
  that file.
- `R tag --wait`, `R wait`, `R verify` and `R local` take minutes. Run them with `run_in_background: true` and
  `timeout: 7200000`, then call `t3_background_wait` on the task ID, or end the turn and resume on
  the notification. Don't poll.
- Exit codes: 0 done, 1 failed (output says what), 2 usage, 3 the draft awaits approval, 4 a
  GitHub/network call failed, or `R wait` ran out of time with the run still going. A 4 says nothing
  about the release: rerun the same command once.

## 0. Where things stand

Always start with `R status [VERSION]`. It prints:
- the local branch, whether it's dirty, and how far behind origin/main it is
- origin/main's Cargo.toml version and its check counts
- the newest tag, and from it the next patch, minor and major
- GitHub's Latest release
- for the version: tag, release state, build run (AWAITING APPROVAL, FAILED=…), publish run, and
  IN FLIGHT if it's tagged but unpublished
- the tap cask's version, and where `v0` points

**If the user only asked where a release stands**, report that output (see Report) and stop.

**If a release is IN FLIGHT** (or a build run failed), "release"/"ship a patch" means finish that
one. Resume at its step. Don't start the next version unless the user says so.

**Otherwise, decide in one AskUserQuestion** (skip anything `$ARGUMENTS` or the request already answers):
1. **Version.** `$ARGUMENTS` may give a version, or patch/minor/major: take that from `status`'s
   `tags:` line. After a prerelease, every kind gives its final version.
2. **Stop point.** The second word of `$ARGUMENTS` maps as `draft` → Draft only,
   `approve` → Approve, `publish` → Publish via API:
   - **Draft only**: stop when the run awaits approval; the user approves on GitHub.
   - **Approve**: approve, wait for the draft, show the notes. The user publishes on the Releases
     page, the only way to tick *Publish this Action to the GitHub Marketplace*.
   - **Publish via API**: approve, `R publish`, `R verify`. That version is not listed on Marketplace.
3. **Merge the bump PR when green?** Ask only when origin/main's Cargo.toml isn't the version yet.

Asking for a release implies approval to push the tag. Approving the `release` environment is a
gate the user set up on purpose, as are publishing and merging. Do those only when step 0 chose them.

## 1. The version on main

`R tag` tags origin/main, and refuses unless Cargo.toml there already has the version.

- `status` shows `main: … Cargo.toml X.Y.Z`: go to step 2.
- Otherwise, bump on a clean branch at origin/main, never in the user's dirty or unrelated tree:
  ```bash
  git worktree add -b release/vX.Y.Z ../greenlight-release-X.Y.Z origin/main
  cd ../greenlight-release-X.Y.Z && tools/release/release.sh bump X.Y.Z
  git commit -am "Release X.Y.Z" && git push -u origin release/vX.Y.Z
  ```
  The exception: the release's own feature branch, clean, with an open PR. Then bump and commit
  there. Open the PR with pull_request_create and link it. Wait for checks with watch_pull_request, or
  without that tool `gh pr checks N --watch --fail-fast` in the background. Merge with pull_request_merge only if
  step 0 said to; otherwise hand back. Main requires `test`, `linux-arm64`,
  `msrv` and `release-checks` to pass, admins included. On a pull request `linux-arm64` is skipped,
  which counts as passed: it runs on main, after the merge.
  Remove the worktree after the merge.

## 2. Local check (optional, ~5 min)

`R local` builds **the current checkout**, so run it in the worktree at the commit to be tagged.
It builds the host target as a release leg does (`build.sh`, `-D warnings`), writes
`dist/greenlight-<host>.tar.gz`, runs the installed-copy check (read-only folder, `--version`, a
real `check` of a fixture), confirms the binary reports Cargo.toml's version, and renders the
Homebrew cask through `ruby -c`. `--pgo` builds with PGO. `--full` runs all of `tools/ci/test.sh`
first, which is long.

Run it when the release changes tools/release/, packaging/, build.rs, Cargo.toml or
scripts/install.sh, or when asked. Otherwise skip it: main builds and checks all 6 targets before the tag anyway.

## 3. Tag and wait

```bash
tools/release/release.sh tag X.Y.Z --wait   # background: waits for main's checks, then tags origin/main
tools/release/release.sh wait X.Y.Z         # background; ~2 min
```

The bump PR's `Release` run makes the archives, and the tag's run drafts from them. That holds if the
PR had all of main when it was merged, with a merge commit: update its branch first if it is behind,
and wait for its checks again. Otherwise main's `Release` run builds them after the merge. Start
`tag --wait` right after the merge either way. If neither has archives of the commit, the tag's run
builds them, and `wait` takes as long as that.

`tag` refuses when:
- the tag or release already exists
- Cargo.toml at the ref isn't X.Y.Z
- the commit's checks failed or, without `--wait` (110 min, or `--wait MIN`), are still running or don't exist
- a run of an earlier push of the tag is still going

`--force` overrides the checks (so not together with `--wait`), and only on the user's say-so. `--ref REF` tags something other
than origin/main.

`wait` exits 3 when the archives are ready and `draft` is waiting for approval.
Then, as step 0 chose: stop and tell the user, or `R approve X.Y.Z` and `R wait X.Y.Z` again (the
draft takes about a minute).

## 4. Notes and publish

`R notes X.Y.Z` prints the first 40 lines of the generated notes, gives the full file path, and
checks that all eight assets are on the draft. To change the notes, write a file and run
`R notes X.Y.Z --edit FILE`.

Publish via the API only if step 0 chose it: `R publish X.Y.Z`. A `-pre` version or
`--prerelease` publishes a prerelease. A prerelease doesn't move `v0`, the tap or Latest, and it is
never promoted later: release the final X.Y.Z as its own tag. `publish` takes Latest only when no
newer release has it.

## 5. Verify

`R verify X.Y.Z` (background) first waits for the publish run: `tap`, `verify-install` (ubuntu,
debian, alpine, macOS) and `action-tag`. If a job fails it prints that
job's log tail, keeps going, and then checks:
- every asset is on the release
- the release is GitHub's Latest
- `v0` points at the tag's commit
- the tap's `Casks/greenlight.rb` is at X.Y.Z with checksums.txt's macOS checksums

For a prerelease, or a release older than Latest, it skips the checks that don't apply. Options:
`--attest` also verifies the build provenance. `--brew` installs or upgrades the cask on this Mac
and checks `greenlight --version`. That changes the user's machine, so use it only when asked.

## When something fails

| Symptom | Do |
|---|---|
| `tag --wait`: a check failed on main | Nothing is tagged. Read the tails it printed. If it was the runner, run the `gh run rerun …` line it printed, then `R tag X.Y.Z --wait`. Else fix it on a branch, land it on main, and `R tag X.Y.Z --wait`. |
| a build leg failed on the tag (`wait` exit 1) | Read the tails. No draft exists yet. If it was the runner (a leg `cancelled` before it started, a network error), keep the tag: run the `gh run rerun …` line it printed, then `R wait X.Y.Z`. Else either release the next patch, or, if the user agrees, move the tag, in this order: `git push origin :refs/tags/vX.Y.Z` (main builds only a version that has no tag), land the fix on main, `R tag X.Y.Z --wait` (it drops the leftover local tag). |
| `draft`: no archives (`download-artifact` or `test -s` failed) | They expired before the approval. `gh run rerun ID -R aglose/greenlight`, without `--failed`: the run looks for them again, and builds. |
| `tag`: run of an earlier push still going | That run would draft the old commit's binaries. `gh run cancel ID -R aglose/greenlight`, then tag again. |
| `draft`: "release exists" | Only with the user's OK: `gh release delete vX.Y.Z -R aglose/greenlight`, then `gh run rerun ID --failed -R aglose/greenlight`. |
| the draft is wrong | With the user's OK: `gh release delete vX.Y.Z --cleanup-tag -R aglose/greenlight`, fix it, tag again. |
| verify: publish run failed `tap`, or the tap isn't at X.Y.Z | `gh run rerun <publish run id> --failed -R aglose/greenlight` (the id is in `status`). If the deploy key is the problem, run `R tap X.Y.Z --dry-run`. Then, after asking, `R tap X.Y.Z` pushes the cask with the user's gh login. |
| verify: `action-tag` failed, or `v0` hasn't moved | Rerun the failed jobs. If that fails, after asking: `git push -f origin <tag sha from status>:refs/tags/v0`. |
| verify: `verify-install*` failed | Rerun the failed jobs once (CDN delay) before you dig. Then read the tail: it's usually scripts/install.sh. |

Never delete a published release, or move a published tag, unless the user says so.

## Report

Finish with a short block:
- the version
- `https://github.com/aglose/greenlight/releases/tag/vX.Y.Z` and its state (awaiting approval,
  draft, published)
- what's left for the user: approve on GitHub, publish with the Marketplace box ticked, or
  anything verify flagged
