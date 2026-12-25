#!/usr/bin/env bash
# Drives a release from this machine: the steps of docs/RELEASING.md as commands with short,
# fixed output (for a person or an agent; .claude/skills/release/SKILL.md uses it). The builds,
# checks, draft, tap and install checks themselves stay in .github/workflows/release.yml; this
# script prepares, tags, waits, approves, publishes and verifies.
#
#   release.sh status  [VERSION]          where everything stands (read-only)
#   release.sh next    patch|minor|major  the next version after the newest tag
#   release.sh bump    VERSION            set VERSION in Cargo.toml and Cargo.lock (no commit)
#   release.sh local   [--pgo] [--full]   build this checkout for the host: tarball, installed check, cask
#   release.sh tag     VERSION [--ref REF] [--wait [MIN] | --force]   tag REF (default origin/main), push the tag
#   release.sh wait    VERSION [draft|publish] [--timeout MIN]
#   release.sh approve VERSION            approve the `release` environment for the `draft` job
#   release.sh notes   VERSION [--edit FILE]
#   release.sh publish VERSION [--prerelease]
#   release.sh verify  VERSION [--no-wait] [--attest] [--brew]
#   release.sh tap     VERSION [--dry-run]  push the cask to the tap with your gh login
#
# VERSION is X.Y.Z[-pre], with or without the `v`. Long output (build logs, failed job logs) goes
# to files under $GREENLIGHT_RELEASE_LOGS (default $TMPDIR/greenlight-release); only a tail is
# printed. Exit codes: 0 done, 1 failed, 2 usage, 3 (`wait`) the draft awaits approval,
# 4 not known yet: a GitHub/network call failed, or `wait` ran out of time with the run still going
# (not the release: retry).
#
# GREENLIGHT_REPO (aglose/greenlight) and GREENLIGHT_TAP (aglose/homebrew-tap) override the
# repositories. Needs git and gh (logged in); `local` needs rustup/cargo.
set -euo pipefail
self=$(cd "$(dirname "$0")" && pwd)/$(basename "$0")
cd "$(dirname "$0")/../.."

REPO=${GREENLIGHT_REPO:-aglose/greenlight}
TAP=${GREENLIGHT_TAP:-aglose/homebrew-tap}
CASK_PATH=Casks/greenlight.rb
ENVIRONMENT=release
WORKFLOW=release.yml
tmp=${TMPDIR:-/tmp}
LOGS=${GREENLIGHT_RELEASE_LOGS:-${tmp%/}/greenlight-release}
mkdir -p "$LOGS"
# The asset contract of release.yml (its header comment): every one, or the release is incomplete.
TARGETS="x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu x86_64-unknown-linux-musl aarch64-unknown-linux-musl aarch64-apple-darwin x86_64-apple-darwin"
ASSETS="checksums.txt install.sh install.ps1 greenlight-x86_64-pc-windows-msvc.zip greenlight-aarch64-pc-windows-msvc.zip"
for t in $TARGETS; do ASSETS="$ASSETS greenlight-$t.tar.gz"; done

say() { printf '%s\n' "$*"; }
die() { printf 'release.sh: FAILED: %s\n' "$*" >&2; exit 1; }
# A GitHub or network call failed: not a fact about the release.
gh_die() { printf 'release.sh: GITHUB ERROR (retry): %s\n' "$*" >&2; exit 4; }
usage() { sed -n '7,17p' "$self" | sed 's/^# \{0,1\}//' >&2; exit 2; }
need() { [ $# -ge 2 ] && [ -n "$2" ] || usage; }

# --- versions -------------------------------------------------------------------------------

# Sets $ver (no v) and $tag (with v) from $1, or dies.
parse_version() {
  [ $# -ge 1 ] && [ -n "$1" ] || usage
  ver=${1#v}
  printf '%s\n' "$ver" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$' || die "not a version: $1 (X.Y.Z or X.Y.Z-pre)"
  tag=v$ver
}
is_prerelease() { case $1 in *-*) return 0 ;; *) return 1 ;; esac; }

cargo_version() { git show "${1:-HEAD}:Cargo.toml" 2>/dev/null | sed -n 's/^version = "\(.*\)"$/\1/p' | head -n 1; }
worktree_cargo_version() { sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1; }

# origin's vX.Y.Z[-pre] tags, oldest first; a final release after its own prereleases. Origin's,
# not local ones: a tag moved on origin is refused by a plain fetch, and local tags can be stale.
remote_tags() {
  git ls-remote --tags --refs origin 'v*' 2>/dev/null \
    | sed -n 's|.*refs/tags/v\([0-9]*\.[0-9]*\.[0-9]*\)\(-[0-9A-Za-z.-]*\)\{0,1\}$|\1 \2|p' \
    | awk '{ print $1, ($2 == "" ? 1 : 0), "v" $1 $2 }' \
    | sort -t' ' -k1,1V -k2,2n -k3,3V 2>/dev/null | awk '{ print $3 }'
}
latest_tag() { remote_tags | tail -n 1; }

# 0 if the X.Y.Z core of $1 < the core of $2 (prerelease suffixes ignored).
core_lt() {
  awk -v a="${1%%-*}" -v b="${2%%-*}" 'BEGIN {
    split(a, x, "."); split(b, y, ".");
    for (i = 1; i <= 3; i++) { if (x[i] + 0 < y[i] + 0) exit 0; if (x[i] + 0 > y[i] + 0) exit 1 }
    exit 1 }'
}

# The next version of a kind after $1. After a prerelease X.Y.Z-pre, any kind gives X.Y.Z (its final).
next_version() {
  local cur=${1#v}
  if is_prerelease "$cur"; then say "${cur%%-*}"; return; fi
  local major=${cur%%.*} rest=${cur#*.}; local minor=${rest%%.*} patch=${rest#*.}
  case $2 in
    patch) say "$major.$minor.$((patch + 1))" ;;
    minor) say "$major.$((minor + 1)).0" ;;
    major) say "$((major + 1)).0.0" ;;
    *) usage ;;
  esac
}

# origin/main only: tags are read from origin directly.
fetch() { git fetch -q origin main 2>/dev/null || say "warning: git fetch of origin main failed; origin/main may be stale"; }

# --- GitHub state ---------------------------------------------------------------------------

# none | draft | prerelease | published; a failed call (auth, network) is not "none".
release_state() {
  local out err=$LOGS/release-view.err
  if out=$(gh release view "$1" -R "$REPO" --json isDraft,isPrerelease \
      --jq 'if .isDraft then "draft" elif .isPrerelease then "prerelease" else "published" end' 2> "$err"); then
    say "$out"
  elif grep -qi 'not found' "$err"; then say none
  else gh_die "gh release view $1: $(head -n 1 "$err")"
  fi
}

# The commit a tag on origin points at (peeled), or nothing.
remote_tag_commit() {
  git ls-remote origin "refs/tags/$1" "refs/tags/$1^{}" 2>/dev/null | awk '{ c = $1 } /\^\{\}$/ { p = $1 } END { print (p != "" ? p : c) }'
}

# The newest Release run of the tag for an event (push: build+draft; release: tap+verify), or
# nothing. A push run must be of the tag's current commit: after a moved tag, not the old one.
run_id() {
  local sha=''
  [ "$2" != push ] || sha=$(remote_tag_commit "$1")
  gh run list -R "$REPO" -w "$WORKFLOW" --branch "$1" --event "$2" -L 10 --json databaseId,headSha \
    --jq "[.[] | select(\"$sha\" == \"\" or .headSha == \"$sha\")][0].databaseId // empty" 2>/dev/null || true
}

# One line: status, job counts, the names that matter.
run_line() {
  # shellcheck disable=SC2016 # jq's own \( ) interpolation
  gh run view "$1" -R "$REPO" --json status,conclusion,jobs --jq '
    def short: sub("^build \\((?<t>.*)\\)$"; "build:\(.t)");
    def names(f): [.jobs[] | select(f) | .name | short] | join(",");
    "\(.status)/\(if (.conclusion // "") == "" then "-" else .conclusion end)"
    + " ok=\([.jobs[] | select(.conclusion == "success")] | length)"
    + " skipped=\([.jobs[] | select(.conclusion == "skipped")] | length)"
    + (names(.status != "completed") as $r | if $r == "" then "" else " pending=\($r)" end)
    + (names(.conclusion == "failure" or .conclusion == "cancelled" or .conclusion == "timed_out" or .conclusion == "action_required") as $f | if $f == "" then "" else " FAILED=\($f)" end)'
}

pending_env_ids() {
  gh api "repos/$REPO/actions/runs/$1/pending_deployments" --jq '.[] | select(.environment.name == "'"$ENVIRONMENT"'") | .environment.id' 2>/dev/null || true
}

run_url() { say "https://github.com/$REPO/actions/runs/$1"; }

# The failed jobs' logs to a file; per failed job, the last lines of its failed step.
show_failed() {
  local id=$1 out=$LOGS/run-$1-failed.log job
  gh run view "$id" -R "$REPO" --log-failed > "$out" 2>&1 || true
  say "failed-job log: $out ($(wc -l < "$out" | tr -d ' ') lines)"
  # Lines are "JOB<TAB>STEP<TAB>TIMESTAMP MESSAGE".
  cut -f1 "$out" | awk 'NF && !seen[$0]++' | while IFS= read -r job; do
    say "--- $job: last 25 lines"
    awk -F'\t' -v j="$job" '$1 == j { sub(/^[0-9TZ:.-]+ /, "", $3); print $2 " | " $3 }' "$out" | tail -n 25 | cut -c1-220
  done
}

tap_cask() { gh api "repos/$TAP/contents/$CASK_PATH" --jq .content 2>/dev/null | base64 --decode 2>/dev/null || true; }
cask_version() { sed -n 's/^ *version "\(.*\)"$/\1/p'; }

# The newest published, non-prerelease release's tag (what Latest, v0 and the tap follow).
latest_release() { gh release view -R "$REPO" --json tagName --jq .tagName 2>/dev/null || true; }

# --- commands -------------------------------------------------------------------------------

cmd_status() {
  [ $# -le 1 ] || usage
  fetch
  local branch head dirty latest cv
  branch=$(git rev-parse --abbrev-ref HEAD)
  head=$(git rev-parse --short HEAD)
  dirty=clean; [ -z "$(git status --porcelain --untracked-files=no)" ] || dirty=DIRTY
  latest=$(latest_tag)
  [ -n "$latest" ] || gh_die "no tags read from origin (git ls-remote failed?)"
  cv=$(worktree_cargo_version)
  local main_sha; main_sha=$(git rev-parse origin/main)
  say "local:   $branch@$head ($dirty, $(git rev-list --count HEAD..origin/main) behind origin/main), Cargo.toml $cv"
  say "main:    ${main_sha:0:9} Cargo.toml $(cargo_version origin/main); checks $(commit_checks_line "$main_sha")"
  say "tags:    newest $latest; next patch $(next_version "$latest" patch), minor $(next_version "$latest" minor), major $(next_version "$latest" major)"
  say "latest:  $(latest_release) (GitHub's Latest release)"
  if [ $# -ge 1 ]; then parse_version "$1"; else parse_version "$latest"; fi
  local c id envs state
  c=$(remote_tag_commit "$tag")
  state=$(release_state "$tag")
  say "$tag:  tag $([ -n "$c" ] && echo "at ${c:0:9}" || echo "not pushed"); release $state"
  id=$(run_id "$tag" push)
  if [ -n "$id" ]; then
    envs=$(pending_env_ids "$id")
    say "  build run $id: $(run_line "$id")${envs:+ AWAITING APPROVAL (release.sh approve $ver)}"
  fi
  id=$(run_id "$tag" release)
  [ -z "$id" ] || say "  publish run $id: $(run_line "$id")"
  [ -z "$c" ] || [ "$state" = published ] || [ "$state" = prerelease ] || say "  IN FLIGHT: $tag is tagged but not published"
  say "tap:     $TAP $CASK_PATH at $(tap_cask | cask_version)"
  local major=${tag%%.*} mc; mc=$(remote_tag_commit "$major")
  say "action:  $major -> ${mc:0:9}$([ -n "$c" ] && [ "$mc" = "$c" ] && echo " (= $tag)")"
}

# "ok=N pending=N failed=a,b" for a commit's check runs; dies if they can't be read.
commit_checks_line() {
  gh api "repos/$REPO/commits/$1/check-runs?per_page=100" --jq '
    "ok=\([.check_runs[] | select(.status == "completed" and (.conclusion | IN("success", "skipped", "neutral")))] | length)"
    + " pending=\([.check_runs[] | select(.status != "completed")] | length)"
    + ([.check_runs[] | select(.status == "completed" and (.conclusion | IN("success", "skipped", "neutral") | not)) | .name] | if length > 0 then " failed=" + join(",") else "" end)' 2>/dev/null \
    || gh_die "cannot read the checks of $1"
}

# How many workflow runs of a commit have not finished: a run's later jobs have no check run until
# the jobs before them are done, so the check runs alone can all be complete in between.
runs_going() {
  gh api "repos/$REPO/actions/runs?head_sha=$1&per_page=100" --jq '[.workflow_runs[] | select(.status != "completed")] | length' 2>/dev/null \
    || gh_die "cannot read the workflow runs of $1"
}

# The ids of a commit's workflow runs that ended without passing.
failed_runs() {
  gh api "repos/$REPO/actions/runs?head_sha=$1&per_page=100" \
    --jq '.workflow_runs[] | select(.status == "completed" and (.conclusion | IN("success", "skipped", "neutral") | not)) | .id' 2>/dev/null || true
}

cmd_next() {
  [ $# -eq 1 ] || usage
  local latest; latest=$(latest_tag)
  [ -n "$latest" ] || gh_die "no tags read from origin"
  next_version "$latest" "$1"
}

cmd_bump() {
  [ $# -eq 1 ] || usage
  parse_version "$1"
  [ -z "$(git status --porcelain -- Cargo.toml Cargo.lock)" ] || die "Cargo.toml or Cargo.lock has uncommitted changes"
  local latest; latest=$(latest_tag)
  [ -n "$latest" ] || gh_die "no tags read from origin"
  [ -z "$(remote_tag_commit "$tag")" ] || die "$tag is already on origin"
  if core_lt "$ver" "${latest#v}"; then die "$ver is older than the newest tag $latest"; fi
  local cur; cur=$(worktree_cargo_version)
  [ "$cur" != "$ver" ] || { say "Cargo.toml is already $ver"; return 0; }
  # The first `version =` of Cargo.toml is [package]'s; in Cargo.lock, the one after greenlight's name.
  awk -v v="$ver" '!done && /^version = "/ { print "version = \"" v "\""; done = 1; next } { print }' Cargo.toml > Cargo.toml.tmp && mv Cargo.toml.tmp Cargo.toml
  awk -v v="$ver" 'prev == "name = \"greenlight\"" && /^version = "/ { $0 = "version = \"" v "\"" } { print; prev = $0 }' Cargo.lock > Cargo.lock.tmp && mv Cargo.lock.tmp Cargo.lock
  cargo metadata --locked --offline --format-version 1 > /dev/null 2> "$LOGS/metadata.log" || { cat "$LOGS/metadata.log" >&2; die "Cargo.lock does not match Cargo.toml after the bump"; }
  say "bumped $cur -> $ver: $(git diff --stat -- Cargo.toml Cargo.lock | tail -n 1)"
  say "next: commit just Cargo.toml and Cargo.lock (\"Release $ver\"), merge it as a PR that has all of main, then: release.sh tag $ver --wait"
}

cmd_local() {
  local pgo='' full=''
  while [ $# -gt 0 ]; do
    case $1 in --pgo) pgo=--pgo ;; --full) full=1 ;; *) usage ;; esac
    shift
  done
  local host start log
  host=$(rustc -vV | sed -n 's/^host: //p')
  say "local: $(git rev-parse --abbrev-ref HEAD)@$(git rev-parse --short HEAD)$([ -z "$(git status --porcelain --untracked-files=no)" ] || echo ' (with uncommitted changes)'), Cargo.toml $(worktree_cargo_version)"
  if [ -n "$full" ]; then
    log=$LOGS/ci-test.log
    say "  tools/ci/test.sh (log $log)"
    # shellcheck disable=SC1091
    ( if [ -f "$HOME/.local/share/dittomark-env.sh" ]; then . "$HOME/.local/share/dittomark-env.sh"; fi; tools/ci/test.sh ) > "$log" 2>&1 \
      || { grep -E '^(test .* FAILED|error(\[|:))' "$log" | head -n 30; tail -n 15 "$log"; die "tools/ci/test.sh failed (log $log)"; }
    say "  tests ok: $(grep -E '^test result:' "$log" | awk '{ p += $4; f += $6 } END { print p " passed, " f " failed" }')"
  fi
  log=$LOGS/build-$host.log
  start=$(date +%s)
  say "  build $host${pgo:+ $pgo} (log $log)"
  RUSTFLAGS="-D warnings" tools/release/build.sh "$host" ${pgo:+"$pgo"} > "$log" 2>&1 || { tail -n 30 "$log"; die "build of $host failed (log $log)"; }
  grep 'build.sh: warning' "$log" || true
  local archive=dist/greenlight-$host.tar.gz
  case $host in *windows*) archive=dist/greenlight-$host.zip ;; esac
  say "  built in $(($(date +%s) - start)) s: $archive ($(du -h "$archive" | cut -f1 | tr -d ' '))"
  log=$LOGS/installed-$host.log
  tools/release/check-installed.sh "$host" "$archive" > "$log" 2>&1 || { tail -n 30 "$log"; die "installed check failed (log $log)"; }
  say "  installed check: $(sed -n 's/^check-installed.sh: version: //p' "$log"); $(sed -n 's/^check-installed.sh: check: //p' "$log")"
  local v; v=$(sed -n 's/^check-installed.sh: version: greenlight \([^ ]*\).*/\1/p' "$log")
  [ "$v" = "$(worktree_cargo_version)" ] || die "the binary says $v, Cargo.toml $(worktree_cargo_version)"
  # The cask template renders with real-looking checksums (this archive's, for every target).
  local sum sums=$LOGS/checksums-local.txt
  sum=$(shasum -a 256 "$archive" | cut -d' ' -f1)
  : > "$sums"
  for t in $TARGETS; do printf '%s  greenlight-%s.tar.gz\n' "$sum" "$t" >> "$sums"; done
  tools/release/homebrew-cask.sh "$v" "$sums" > "$LOGS/greenlight.rb" || die "the cask template does not render"
  if command -v ruby > /dev/null 2>&1; then ruby -c "$LOGS/greenlight.rb" > /dev/null || die "the rendered cask is not valid Ruby"; fi
  say "  cask renders ($LOGS/greenlight.rb)"
  say "ok: local $host"
}

cmd_tag() {
  [ $# -ge 1 ] || usage
  parse_version "$1"; shift
  local ref=origin/main force='' wait=0
  while [ $# -gt 0 ]; do
    case $1 in
      --ref) need "$@"; ref=$2; shift ;;
      --force) force=1 ;;
      --wait) wait=110; case ${2:-} in ''|*[!0-9]*) ;; *) wait=$2; shift ;; esac ;;
      *) usage ;;
    esac
    shift
  done
  [ -z "$force" ] || [ "$wait" -eq 0 ] || die "--wait waits for the checks and --force ignores them: one or the other"
  fetch
  local sha cv
  sha=$(git rev-parse --verify -q "$ref^{commit}") || die "no commit $ref"
  cv=$(cargo_version "$sha")
  [ "$cv" = "$ver" ] || die "Cargo.toml at $ref (${sha:0:9}) is $cv, not $ver: release.sh bump $ver, and land it"
  [ -z "$(remote_tag_commit "$tag")" ] || die "$tag is already on origin"
  [ "$(release_state "$tag")" = none ] || die "$tag already has a release"
  # A run of an earlier push of this tag still going (a moved tag) would draft the old binaries.
  local stale
  stale=$(gh run list -R "$REPO" -w "$WORKFLOW" --branch "$tag" --event push -L 10 --json databaseId,status \
    --jq '[.[] | select(.status != "completed") | .databaseId] | join(" ")' 2>/dev/null) || gh_die "cannot list runs of $tag"
  [ -z "$stale" ] || die "run(s) of an earlier push of $tag still going: $stale (gh run cancel ID -R $REPO)"
  # A local tag that origin doesn't have is a leftover (a deleted or moved tag): replaced.
  if [ -n "$(git tag -l "$tag")" ]; then
    say "note: replacing the local leftover $tag ($(git rev-parse --short "$tag^{commit}"))"
    git tag -d "$tag" > /dev/null
  fi
  # The commit's own checks (CI, and the Release run on main that built its archives) must be done
  # and passed. --wait: until they are done, or a run that failed is over (GitHub gives the log of a
  # failed job, and re-runs it, only then). Just after a merge there may be none yet.
  local checks failed pending going last='' deadline=$(( $(date +%s) + wait * 60 )) more id
  while :; do
    more=''; [ "$(date +%s)" -ge "$deadline" ] || more=1
    if ! { going=$(runs_going "$sha") && checks=$(commit_checks_line "$sha"); }; then
      [ -n "$more" ] || exit 4
      sleep 15; continue
    fi
    failed=$(printf '%s\n' "$checks" | sed -n 's/.* failed=//p')
    pending=$(printf '%s\n' "$checks" | sed -n 's/.* pending=\([0-9]*\).*/\1/p')
    [ "${pending:-0}" -ge "$going" ] || pending=$going
    [ "$checks" = "$last" ] || say "checks on ${sha:0:9}: $checks"
    last=$checks
    [ -n "$more" ] || break
    [ -z "$failed" ] || [ -z "$(failed_runs "$sha")" ] || break
    case "$pending $checks" in "0 ok=0 pending=0") ;; "0 "*) break ;; esac
    sleep 15
  done
  if [ -z "$force" ]; then
    if [ -n "$failed" ]; then
      for id in $(failed_runs "$sha"); do
        show_failed "$id"
        say "if that was the runner: gh run rerun $id --failed -R $REPO"
      done
      die "not tagging a commit with failed checks (--force to anyway)"
    fi
    [ "${pending:-0}" -eq 0 ] || die "$pending check(s) still running on ${sha:0:9}: tag with --wait, or rerun when they finish (--force to tag now)"
    case $checks in ok=0\ *) die "no checks on ${sha:0:9} yet: tag with --wait (--force to tag anyway)" ;; esac
    # Skipped on a pull request, so a commit that only had one (--ref) was never tested on arm64.
    local arm64
    arm64=$(gh api "repos/$REPO/commits/$sha/check-runs?check_name=linux-arm64&per_page=100" \
      --jq '[.check_runs[] | select(.conclusion == "success")] | length' 2>/dev/null) || gh_die "cannot read the checks of $sha"
    [ "$arm64" -gt 0 ] || die "linux-arm64 did not run on ${sha:0:9}, it does on main only: tag a commit of main (--force to anyway)"
  fi
  git tag "$tag" "$sha"
  git push -q origin "refs/tags/$tag" || { git tag -d "$tag" > /dev/null; die "push of $tag failed"; }
  say "pushed $tag at ${sha:0:9} ($(git log -1 --format=%s "$sha" | cut -c1-80))"
  say "next: release.sh wait $ver   (~2 min: the draft takes the archives already built; much longer if there are none)"
}

# Polls the tag's run for the event until it finishes or (push) waits for approval.
cmd_wait() {
  [ $# -ge 1 ] || usage
  parse_version "$1"; shift
  local which=draft timeout=75
  while [ $# -gt 0 ]; do
    case $1 in draft|publish) which=$1 ;; --timeout) need "$@"; timeout=$2; shift ;; *) usage ;; esac
    shift
  done
  local event=push; [ "$which" = draft ] || event=release
  local deadline=$(( $(date +%s) + timeout * 60 )) id='' line='' last=''
  while :; do
    id=$(run_id "$tag" "$event")
    [ -z "$id" ] || break
    [ "$(date +%s)" -lt "$deadline" ] || die "no $event run of $WORKFLOW for $tag after $timeout min"
    sleep 10
  done
  say "run $id ($which): $(run_url "$id")"
  while :; do
    line=$(run_line "$id" 2>/dev/null) || line=$last
    # Only changes are printed: a long wait costs a few lines.
    [ -z "$line" ] || [ "$line" = "$last" ] || { say "  $(date +%H:%M) $line"; last=$line; }
    case $line in
      completed/success*)
        say "ok: $tag $which run succeeded"
        [ "$which" = publish ] || say "next: release.sh notes $ver (publish only if that was the chosen stop)"
        return 0 ;;
      completed/*)
        show_failed "$id"
        say "if that was the runner: gh run rerun $id --failed -R $REPO, then release.sh wait $ver $which"
        die "$tag $which run $line" ;;
    esac
    if [ "$event" = push ] && [ -n "$(pending_env_ids "$id")" ]; then
      say "waiting: the draft job needs approval of the '$ENVIRONMENT' environment (release.sh approve $ver)"
      exit 3
    fi
    if [ "$(date +%s)" -ge "$deadline" ]; then
      printf 'release.sh: STILL GOING after %s min, not failed (run wait again): %s: %s\n' "$timeout" "$line" "$(run_url "$id")" >&2
      exit 4
    fi
    sleep 30
  done
}

cmd_approve() {
  [ $# -eq 1 ] || usage
  parse_version "$1"
  local id envs
  id=$(run_id "$tag" push); [ -n "$id" ] || die "no build run for $tag at its current commit"
  envs=$(pending_env_ids "$id"); [ -n "$envs" ] || die "run $id is not waiting for approval: $(run_line "$id")"
  local args=() e
  for e in $envs; do args+=(-F "environment_ids[]=$e"); done
  gh api -X POST "repos/$REPO/actions/runs/$id/pending_deployments" "${args[@]}" \
    -f state=approved -f comment="greenlight $ver: every build leg passed" > /dev/null || gh_die "approval of run $id failed"
  say "approved '$ENVIRONMENT' for run $id; next: release.sh wait $ver"
}

cmd_notes() {
  [ $# -ge 1 ] || usage
  parse_version "$1"; shift
  local edit=''
  while [ $# -gt 0 ]; do
    case $1 in --edit) need "$@"; edit=$2; shift ;; *) usage ;; esac
    shift
  done
  if [ -n "$edit" ]; then
    [ -f "$edit" ] || die "no notes file $edit"
    gh release edit "$tag" -R "$REPO" --notes-file "$edit" > /dev/null || gh_die "gh release edit $tag"
    say "notes of $tag replaced from $edit"
    return
  fi
  local out=$LOGS/notes-$tag.md state
  state=$(release_state "$tag")
  [ "$state" != none ] || die "no release $tag (yet)"
  gh release view "$tag" -R "$REPO" --json body --jq .body > "$out" || gh_die "gh release view $tag"
  say "release $tag ($state): notes $out, $(wc -l < "$out" | tr -d ' ') lines; first 40:"
  head -n 40 "$out"
  check_assets
}

# Every asset of the contract is on the release.
check_assets() {
  local have missing='' a
  have=$(gh release view "$tag" -R "$REPO" --json assets --jq '.assets[].name') || gh_die "cannot list the assets of $tag"
  for a in $ASSETS; do printf '%s\n' "$have" | grep -qxF "$a" || missing="$missing $a"; done
  [ -z "$missing" ] || die "$tag is missing assets:$missing"
  say "assets: all $(echo "$ASSETS" | wc -w | tr -d ' ') present"
}

cmd_publish() {
  [ $# -ge 1 ] || usage
  parse_version "$1"; shift
  local pre=''
  while [ $# -gt 0 ]; do
    case $1 in --prerelease) pre=1 ;; *) usage ;; esac
    shift
  done
  ! is_prerelease "$ver" || pre=1
  local state; state=$(release_state "$tag")
  [ "$state" = draft ] || die "$tag is not a draft (it is $state)"
  check_assets
  if [ -n "$pre" ]; then
    gh release edit "$tag" -R "$REPO" --draft=false --prerelease --latest=false > /dev/null || gh_die "gh release edit $tag"
  else
    # Latest only if it is not older than the current Latest (a backport patch must not take it).
    local cur latest_flag=--latest
    cur=$(latest_release)
    if [ -n "$cur" ] && core_lt "$ver" "${cur#v}"; then latest_flag=--latest=false; fi
    gh release edit "$tag" -R "$REPO" --draft=false --prerelease=false "$latest_flag" > /dev/null || gh_die "gh release edit $tag"
  fi
  say "published $tag$([ -n "$pre" ] && echo " as a prerelease") (not listed on Marketplace: only the Releases page's checkbox does that)"
  say "next: release.sh verify $ver"
}

cmd_verify() {
  [ $# -ge 1 ] || usage
  parse_version "$1"; shift
  local nowait='' attest='' brew=''
  while [ $# -gt 0 ]; do
    case $1 in --no-wait) nowait=1 ;; --attest) attest=1 ;; --brew) brew=1 ;; *) usage ;; esac
    shift
  done
  local state; state=$(release_state "$tag")
  case $state in published|prerelease) ;; *) die "$tag is $state, not published" ;; esac
  local fail=0
  ok() { say "  ok    $*"; }
  bad() { say "  FAIL  $*"; fail=1; }
  skip() { say "  skip  $*"; }
  # The publish run first; its failure is reported with the checks below, not instead of them.
  if [ -z "$nowait" ]; then
    local rc=0
    ( cmd_wait "$ver" publish ) || rc=$?
    [ "$rc" -eq 0 ] || bad "publish run (see the failed jobs above; re-run them: gh run rerun ID --failed -R $REPO)"
  fi
  say "verify $tag:"
  if ( check_assets ) > /dev/null 2>&1; then ok "assets: all present"; else bad "assets: $( (check_assets) 2>&1 | tail -n 1)"; fi
  local sums=$LOGS/checksums-$tag.txt
  rm -f "$sums"
  gh release download "$tag" -R "$REPO" -p checksums.txt -O "$sums" 2>/dev/null || bad "checksums.txt not downloadable"
  # Latest, v0 and the tap follow the newest published release: an older one is not checked there.
  local current; current=$(latest_release)
  local cask; cask=$(tap_cask)
  local got; got=$(printf '%s\n' "$cask" | cask_version)
  if [ "$state" = prerelease ]; then
    skip "Latest and action tag: $tag is a prerelease"
    if [ "$got" = "$ver" ]; then bad "tap cask is the prerelease $ver (the tap job ran for a prerelease)"; else ok "tap cask not moved to the prerelease (at ${got:-?})"; fi
  elif [ -n "$current" ] && [ "$current" != "$tag" ] && core_lt "$ver" "${current#v}"; then
    skip "Latest, action tag and tap: $current is newer than $tag"
  else
    if [ "$current" = "$tag" ]; then ok "Latest release is $tag"; else bad "Latest release is ${current:-?}, not $tag"; fi
    local major=${tag%%.*} c mc
    c=$(remote_tag_commit "$tag"); mc=$(remote_tag_commit "$major")
    if [ -n "$c" ] && [ "$c" = "$mc" ]; then ok "action tag $major -> ${c:0:9}"; else bad "action tag $major -> ${mc:0:9}, $tag is ${c:0:9} (re-run the action-tag job)"; fi
    if [ "$got" != "$ver" ]; then
      bad "tap cask is ${got:-?}, not $ver (re-run the tap job, or: release.sh tap $ver)"
    elif [ ! -s "$sums" ]; then
      bad "tap cask is $ver, but its checksums can't be compared (no checksums.txt)"
    else
      local shas_ok=1 want t
      for t in aarch64-apple-darwin x86_64-apple-darwin; do
        want=$(awk -v f="greenlight-$t.tar.gz" '$2 == f || $2 == "*" f { print $1 }' "$sums")
        { [ -n "$want" ] && printf '%s\n' "$cask" | grep -q "$want"; } || shas_ok=''
      done
      if [ -n "$shas_ok" ]; then ok "tap cask $ver with the release's checksums"; else bad "tap cask $ver has other checksums than checksums.txt"; fi
    fi
  fi
  if [ -n "$attest" ]; then
    local d=$LOGS/attest-$tag; rm -rf "$d"; mkdir -p "$d"
    if gh release download "$tag" -R "$REPO" -p greenlight-aarch64-apple-darwin.tar.gz -D "$d" 2>/dev/null \
      && gh attestation verify "$d/greenlight-aarch64-apple-darwin.tar.gz" -R "$REPO" > "$LOGS/attest-$tag.log" 2>&1; then
      ok "provenance attestation verifies"
    else bad "attestation (log $LOGS/attest-$tag.log)"
    fi
  fi
  if [ -n "$brew" ]; then
    local out blog=$LOGS/brew-$tag.log prefix
    prefix=$(brew --prefix)
    {
      brew tap aglose/tap && brew trust aglose/tap 2>/dev/null || true
      brew update -q || true
      if brew list --cask greenlight > /dev/null 2>&1; then brew upgrade --cask greenlight
      else brew install --cask aglose/tap/greenlight
      fi
    } > "$blog" 2>&1 || bad "brew install/upgrade failed (log $blog)"
    out=$("$prefix/bin/greenlight" --version 2>/dev/null || true)
    case $out in "greenlight $ver"|"greenlight $ver "*) ok "brew: $out" ;; *) bad "brew: '$out' (log $blog)" ;; esac
  fi
  [ "$fail" -eq 0 ] || die "verify found problems"
  say "ok: $tag is out"
}

# The tap job's work, with the gh login instead of the deploy key: for when that job failed.
cmd_tap() {
  [ $# -ge 1 ] || usage
  parse_version "$1"; shift
  local dry=''
  while [ $# -gt 0 ]; do
    case $1 in --dry-run) dry=1 ;; *) usage ;; esac
    shift
  done
  [ "$(release_state "$tag")" = published ] || die "$tag is not a published, non-prerelease release"
  local sums=$LOGS/checksums-$tag.txt out=$LOGS/greenlight-$tag.rb
  rm -f "$sums"
  gh release download "$tag" -R "$REPO" -p checksums.txt -O "$sums" 2>/dev/null || gh_die "no checksums.txt on $tag"
  tools/release/homebrew-cask.sh "$ver" "$sums" > "$out"
  local cur_sha cur
  cur_sha=$(gh api "repos/$TAP/contents/$CASK_PATH" --jq .sha 2>/dev/null || true)
  cur=$(tap_cask)
  if [ -n "$cur_sha" ] && [ "$cur" = "$(cat "$out")" ]; then say "the tap already has $ver"; return 0; fi
  local curv; curv=$(printf '%s\n' "$cur" | cask_version)
  if [ -n "$curv" ] && core_lt "$ver" "$curv"; then die "the tap is at $curv, newer than $ver"; fi
  if [ -n "$dry" ]; then say "would push $out to $TAP $CASK_PATH (now ${curv:-absent}):"; diff <(printf '%s\n' "$cur") "$out" | head -n 20 || true; return 0; fi
  local args=(-f "message=greenlight $ver" -f "content=$(base64 < "$out" | tr -d '\n')")
  [ -z "$cur_sha" ] || args+=(-f "sha=$cur_sha")
  local commit
  commit=$(gh api -X PUT "repos/$TAP/contents/$CASK_PATH" "${args[@]}" --jq '.commit.sha[0:9]') || gh_die "push to $TAP failed"
  say "pushed $CASK_PATH $ver to $TAP ($commit)"
}

[ $# -ge 1 ] || usage
command -v gh > /dev/null 2>&1 || die "no gh"
cmd=$1; shift
case $cmd in
  status|next|bump|local|tag|wait|approve|notes|publish|verify|tap) "cmd_$cmd" "$@" ;;
  *) usage ;;
esac
