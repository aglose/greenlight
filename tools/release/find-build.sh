#!/bin/sh
# Prints the id of the Release run that built and checked every archive of a commit of main, or
# nothing (.github/workflows/release.yml, `changes`: `draft` then takes that run's archives instead
# of building them again):
#
#   tools/release/find-build.sh COMMIT [--pull-request]
#
# First, the run of the pull request that COMMIT merged (a version bump's builds in full), if what it
# built is what COMMIT has:
# - COMMIT merges the pull request's head, that head already had all of main (COMMIT's first parent),
#   and the two have the same files. So whatever main was when the run started, it built these files,
#   by this same release.yml.
# - It is a pull request of this repository into main, not of a fork.
# - The run has the archives by their release names. release.yml gives other names to those of an
#   unoptimized build (`unoptimized-<target>`), and of a run made while the pull request was into
#   another branch (`other-base-<target>`): GitHub says only what the base is now, and that run
#   built the other branch's files too.
# --pull-request: only this, for a push to main, whose own run is the one asking.
#
# Else a run of release.yml for a push to main, of exactly COMMIT, that succeeded and still has the
# archive of every target. While such a run is still going it waits for it (the tag was pushed early), at most
# GREENLIGHT_FIND_BUILD_WAIT seconds (default 7200). Every push to main starts a run, so with none
# at all it looks again for GREENLIGHT_FIND_BUILD_GRACE seconds (default 30): main and the tag may
# have been pushed together.
#
# Prints nothing, for a full build, when there is no such run: a tag on a commit that main never
# built, a failed run, archives past their retention days, or a GitHub call that failed five times
# in a row.
#
# Needs `gh` with a token that can read Actions (GH_TOKEN), and GITHUB_REPOSITORY.
set -eu

usage() { echo "usage: $0 COMMIT [--pull-request]" >&2; exit 2; }
[ $# -eq 1 ] || [ $# -eq 2 ] || usage
commit=$1
only_pr=${2:-}
[ -z "$only_pr" ] || [ "$only_pr" = --pull-request ] || usage
repo=${GITHUB_REPOSITORY:-aglose/greenlight}
started=$(date +%s)
deadline=$((started + ${GREENLIGHT_FIND_BUILD_WAIT:-7200}))
grace=$((started + ${GREENLIGHT_FIND_BUILD_GRACE:-30}))
poll=${GREENLIGHT_FIND_BUILD_POLL:-15}
targets='x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu x86_64-unknown-linux-musl aarch64-unknown-linux-musl aarch64-apple-darwin x86_64-apple-darwin x86_64-pc-windows-msvc aarch64-pc-windows-msvc'

say() { echo "find-build.sh: $*" >&2; }

printf '%s\n' "$commit" | grep -Eqx '[0-9a-f]{40}' || { say "not a full commit id: $commit"; exit 2; }

# `gh api`, trying again when a call fails: one bad answer in a long wait is not worth a rebuild.
# Prints only a good answer (gh prints the body of an error too).
api() {
  for try in 1 2 3 4 5; do
    if answer=$(gh api "$@"); then
      printf '%s\n' "$answer"
      return 0
    fi
    [ "$try" -eq 5 ] || sleep "$poll"
  done
  return 1
}

# "ID STATUS CONCLUSION" of each run, newest first.
runs() {
  api "repos/$repo/actions/workflows/release.yml/runs?head_sha=$commit&event=push&branch=main&per_page=100" \
    --jq '.workflow_runs[] | "\(.id) \(.status) \(.conclusion // "-")"'
}

# 0 if run $1 still has every target's archive.
has_archives() {
  names=$(api "repos/$repo/actions/runs/$1/artifacts?per_page=100" --jq '.artifacts[] | select(.expired | not) | .name') || { say "cannot list the archives of run $1"; return 1; }
  for t in $targets; do
    printf '%s\n' "$names" | grep -qx "greenlight-$t" || { say "run $1 has no archive of $t"; return 1; }
  done
}

# The id of the merged pull request's run, if COMMIT is such a merge (see the top). 1 if not.
pull_request_run() {
  # The tree, then the parents: a squash or a rebase has one, and its head is not in main.
  # shellcheck disable=SC2046
  set -- $(api "repos/$repo/git/commits/$commit" --jq '[.tree.sha, .parents[].sha] | join(" ")')
  [ $# -eq 3 ] || { say "$commit is not the merge of a pull request"; return 1; }
  tree=$1 before=$2 head=$3
  head_tree=$(api "repos/$repo/git/commits/$head" --jq .tree.sha) || return 1
  behind=$(api "repos/$repo/compare/$before...$head?per_page=1" --jq .behind_by) || return 1
  if [ "$tree" != "$head_tree" ] || [ "$behind" != 0 ]; then
    say "the pull request was not up to date with main when it was merged: its builds are of other files"
    return 1
  fi
  # GitHub may need a moment to say that COMMIT merged it.
  while :; do
    pulls=$(api "repos/$repo/commits/$head/pulls?per_page=100" --jq \
      '.[] | select(.head.sha == "'"$head"'") | "\(.base.ref) \(.head.repo.full_name) \(if .merged_at then .merge_commit_sha else "-" end)"') || return 1
    [ "$pulls" != "main $repo $commit" ] || break
    [ "$(date +%s)" -lt "$grace" ] || { say "not just one pull request of $repo into main, merged as $commit: ${pulls:-none}"; return 1; }
    sleep "$poll"
  done
  ids=$(api "repos/$repo/actions/workflows/release.yml/runs?head_sha=$head&event=pull_request&per_page=100" \
    --jq '.workflow_runs[] | select(.conclusion == "success" and .head_repository.full_name == "'"$repo"'") | .id') || return 1
  for id in $ids; do
    has_archives "$id" || continue
    say "run $id of the pull request built $head, the same files as $commit"
    echo "$id"
    return 0
  done
  say "no run of the pull request has the archives of $head"
  return 1
}

if pull_request_run; then exit 0; fi
[ -z "$only_pr" ] || exit 0

while :; do
  list=$(runs) || { say "cannot list the runs of $commit"; exit 0; }
  if [ -z "$list" ] && [ "$(date +%s)" -lt "$grace" ]; then
    sleep "$poll"
    continue
  fi
  going=
  while read -r id status conclusion; do
    [ -n "$id" ] || continue
    if [ "$status" != completed ]; then
      going=$id
    elif [ "$conclusion" = success ] && has_archives "$id"; then
      say "run $id on main built $commit"
      echo "$id"
      exit 0
    else
      say "run $id: $conclusion, not used"
    fi
  done <<EOF
$list
EOF
  [ -n "$going" ] || { say "no run on main has the archives of $commit"; exit 0; }
  [ "$(date +%s)" -lt "$deadline" ] || { say "run $going is still going: not waiting any longer"; exit 0; }
  say "run $going is building $commit: waiting for it"
  sleep "$poll"
done
