# Releasing

`.github/workflows/release.yml` does the work; its header comment explains each job.

`tools/release/release.sh` runs the steps below from a terminal, with short output: `status`,
`bump X.Y.Z`, `local` (host build, tarball, installed check, cask render), `tag X.Y.Z`, `wait X.Y.Z`,
`approve X.Y.Z`, `notes X.Y.Z`, `publish X.Y.Z`, `verify X.Y.Z` and `tap X.Y.Z` (the `tap` job's
push, with your gh login). Its header lists the options; `.claude/skills/release/SKILL.md` is the
agent's playbook built on it.

1. Set `version` in `Cargo.toml` to the new version in a pull request. Its `Release` run builds what
   will ship. macOS runners can be short, so this can take half an hour or more, but nothing waits
   for it after the merge.

   Merge it with a merge commit, and while it has all of `main` (*Update branch* first, if it is
   behind): then `main` has the files that were built, and builds nothing again. `greenlight --version`
   names the pull request's last commit. Any other way to land it is fine too, but then the `Release`
   run on `main` builds every target, because that version has no tag yet: so does each later push,
   until the tag. `tools/release/find-build.sh` has the exact conditions.

   Each target is built in its own leg and checked as an installed
   copy runs: unpacked into a read-only folder, `greenlight --version` (this version, of this commit),
   then a `check` of a fixture.
   The Linux gnu legs also fail if the binary needs a glibc newer than 2.28. The Linux legs then run
   their archive in clean containers (gnu: `ubuntu:22.04`, `debian:12`; musl: `alpine:latest`,
   `ubuntu:22.04`) with `tools/release/check-containers.sh`.

2. When that commit's checks have passed, tag it:

   ```bash
   tools/release/release.sh tag 1.2.3 --wait    # waits for the checks, then tags origin/main
   ```

   or `git fetch origin main && git tag v1.2.3 origin/main && git push origin v1.2.3`. The tag's
   `Release` run takes the archives that were built of that commit and `draft` makes a **draft** release
   of the seven of them, `install.sh` and `install.ps1` (with this version as their default),
   `checksums.txt` and a build provenance attestation. That takes a minute or two. A tag pushed
   before `main`'s
   `Release` run has finished waits for it, up to two hours. It does not wait for the tests, and those
   on arm64 (`linux-arm64`) first run on `main`, after the merge: `release.sh tag` checks that they
   passed. A tag on a commit that was not built, whose run failed, or whose
   archives have expired (after 35 days) builds and checks every target first.

   The draft is protected. `draft` runs in the `release` environment, so with required reviewers
   set on it (Settings → Environments → `release`) nothing is drafted until one approves the run.
   It fails, touching nothing, if the tag is not `v` + Cargo.toml's `version`, or if the tag already
   has a release, draft or published. No job ever publishes: only a person does, in step 3.

3. Open the draft on the Releases page and read the generated notes. Edit them if needed, tick
   **Publish this Action to the GitHub Marketplace** (with the primary category, e.g. *Code
   quality*, the first time), then **Publish release**. GitHub offers Marketplace publishing only
   on this page, once per release, which is why releases stay drafts until a person publishes
   them. Leave the box unticked for a prerelease.

4. Publishing (not a prerelease) runs the `tap` job. It fills in the macOS cask `packaging/homebrew/greenlight.rb` from the
   release's `checksums.txt` and pushes it to
   [aglose/homebrew-tap](https://github.com/aglose/homebrew-tap) as `Casks/greenlight.rb`. It
   pushes with the `TAP_DEPLOY_KEY` secret, which is already set on this repository: the private
   half of a deploy key with write access to the tap only. Without the secret the job skips,
   saying so. Alongside it, `verify-install` installs the release with `scripts/install.sh`, with
   no token, in fresh `ubuntu:22.04`, `debian:12` and `alpine:latest` containers and on macOS,
   and checks that `greenlight --version` prints the new version
   (`tools/release/verify-install.sh v1.2.3 [IMAGE...]` runs the same check locally), and
   `verify-install-windows` checks `scripts/install.ps1` on `windows-latest`. `action-tag` moves
   the major tag (`v0`, `v1`, ...) to the release, for `uses: aglose/greenlight@v0`; not for a
   prerelease.

## GitHub Marketplace

The action (`action.yml` at the root) is listed on Marketplace from the releases published with
the box ticked. What the listing needs, checked once:

- The repository is public, and `action.yml` is the only action metadata file at its root.
- `name` in `action.yml` (*Greenlight for Kotlin and Android*) is unique on Marketplace: not
  another action's, a user's or an organization's name. If GitHub refuses it at publish time,
  change it in `action.yml` and tag again.
- The owner accepted the Marketplace Developer Agreement and has two-factor authentication on
  (GitHub asks the first time the box is ticked).
- `branding` (icon `check-circle`, color `green`) and `description` are what the listing shows;
  the README is its page.

## Verifying a release

```bash
v=1.2.3
gh release download "v$v" --repo aglose/greenlight -p checksums.txt -p 'greenlight-aarch64-apple-darwin.tar.gz'
grep aarch64-apple-darwin checksums.txt | shasum -a 256 -c
gh attestation verify greenlight-aarch64-apple-darwin.tar.gz --repo aglose/greenlight

# The installer, the tap and binstall each get the new version:
curl -fsSL "https://github.com/aglose/greenlight/releases/download/v$v/install.sh" | sh
brew tap aglose/tap && brew trust aglose/tap   # once
brew update && brew install --cask greenlight && greenlight --version   # macOS; Linux: install.sh
cargo binstall --git https://github.com/aglose/greenlight greenlight
```

The attestation names the tag's run, which made the release. That run's summary links the run that
built the archives, the pull request's or `main`'s.

Archive names are a contract, used by `action.yml`, `scripts/install.sh`, `scripts/install.ps1`,
Cargo.toml's `[package.metadata.binstall]` and the cask: `greenlight-<target>.tar.gz` holds the bare
`greenlight` at its root, and `greenlight-x86_64-pc-windows-msvc.zip` holds `greenlight.exe` at its
root. `install.sh` and `install.ps1` are linked from the README as `releases/latest/download/...`.

## Something went wrong

- A leg failed on `main`: `release.sh tag --wait` prints the end of its log and the command to re-run
  it, for when it was the runner. Else fix it on `main`, and tag the commit that passed.
- A leg failed on the tag: there is no draft. If it was the runner (a leg cancelled before it started,
  a network error), keep the tag and re-run the leg: `gh run rerun ID --failed`. Else delete the tag
  (`git push origin :refs/tags/v1.2.3; git tag -d v1.2.3`) before the fix lands, because `main` builds
  only a version that has no tag. Then fix it on `main` and tag again as in step 2, or go to the next
  patch version. If the fix landed before the tag was deleted, re-run all of `main`'s `Release` run
  for that commit (`gh run rerun ID`, without `--failed`).
- `draft` found no archives (they expired while it waited for approval): re-run all of the tag's run,
  not only its failed jobs, so that it looks for them again and builds.
- `draft` failed with "release exists": the tag already has a release. If that release really
  is to go, delete it (`gh release delete v1.2.3`) and re-run the failed jobs of the tag's run.
- The draft is wrong: delete it with its tag (`gh release delete v1.2.3 --cleanup-tag`), then tag
  and push again.
- The tap was not updated (no secret, or the push failed): re-run the `tap` job of the publish
  run. It commits only when `Casks/greenlight.rb` changes.
- The major tag did not move: re-run the `action-tag` job of the publish run, or by hand:
  `git tag -f v1 v1.2.3 && git push -f origin refs/tags/v1`.
