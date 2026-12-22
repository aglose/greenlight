#!/bin/sh
# Prints the id of the Release run on main that built and checked every archive of a commit, or
# nothing (.github/workflows/release.yml, `changes`, on a tag: `draft` then takes that run's
# archives instead of building them again):
#
#   tools/release/find-build.sh COMMIT
#
# Only a run of release.yml for a push to main, of exactly COMMIT, that succeeded and still has the
# archive of every target. Not a pull request's run: its archives are unoptimized, and anyone can
# open one. While such a run is still going it waits for it (the tag was pushed early), at most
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

[ $# -eq 1 ] || { echo "usage: $0 COMMIT" >&2; exit 2; }
commit=$1
repo=${GITHUB_REPOSITORY:-aglose/greenlight}
started=$(date +%s)
deadline=$((started + ${GREENLIGHT_FIND_BUILD_WAIT:-7200}))
grace=$((started + ${GREENLIGHT_FIND_BUILD_GRACE:-30}))
poll=${GREENLIGHT_FIND_BUILD_POLL:-15}
targets='x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu x86_64-unknown-linux-musl aarch64-unknown-linux-musl aarch64-apple-darwin x86_64-apple-darwin'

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
