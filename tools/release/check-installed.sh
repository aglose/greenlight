#!/bin/sh
# Checks a release archive as an installed copy would run (.github/workflows/release.yml, each
# build leg):
#
#   tools/release/check-installed.sh TARGET ARCHIVE
#
# Unpacks ARCHIVE into a fresh folder, which must hold just the binary, makes the folder read-only,
# and from another directory runs `greenlight --version` and a real `check` of a small fixture
# (tests/fixtures/detekt-sets: detekt's default rules, with a type pass), which must exit 1 with
# the findings it is known to have. The version must be Cargo.toml's, and the commit
# $GREENLIGHT_GIT_SHA if that is set (build.rs put it in the binary). On Linux it also runs
# tools/release/check-linux.sh (the glibc floor, or a static musl binary).
#
# GREENLIGHT_RUN_PREFIX: a command to run the binary with (`arch -x86_64` for an Intel Mac binary
# on Apple Silicon).
# GREENLIGHT_SKIP_ELF_CHECK=1: skip check-linux.sh (tools/release/check-containers.sh, whose clean
# images have no readelf; the build leg already ran it).
#
# Plain POSIX sh and the tools of a minimal image (busybox on Alpine), so it runs inside one.
set -eu
[ $# -eq 2 ] || { echo "usage: $0 TARGET ARCHIVE" >&2; exit 2; }
target=$1
archive=$2
root=$(cd "$(dirname "$0")/../.." && pwd)
case $archive in /*) ;; *) archive=$PWD/$archive ;; esac

say() { echo "check-installed.sh: $*" >&2; }
die() { say "FAILED: $*"; [ -z "${GITHUB_ACTIONS:-}" ] || echo "::error title=installed check $target::$*"; exit 1; }

work=$(mktemp -d "${TMPDIR:-/tmp}/greenlight-installed.XXXXXX")
trap 'chmod -R u+w "$work" 2>/dev/null; rm -rf "$work"' EXIT
mkdir "$work/install" "$work/cwd"
case $archive in
  *.zip)
    exe=greenlight.exe
    if command -v unzip >/dev/null 2>&1; then unzip -q "$archive" -d "$work/install"
    else 7z x -bd -o"$work/install" "$archive" >/dev/null
    fi
    ;;
  *.tar.gz) exe=greenlight; tar -xzf "$archive" -C "$work/install" ;;
  *) die "not an archive: $archive" ;;
esac
contents=$(ls -A "$work/install")
[ "$contents" = "$exe" ] || die "the archive holds '$contents', not just $exe at its root"
chmod -R a-w "$work/install"
bin=$work/install/$exe

case $target in
  *-linux-*)
    if [ "${GREENLIGHT_SKIP_ELF_CHECK:-}" = 1 ]; then say "ELF checks skipped (GREENLIGHT_SKIP_ELF_CHECK)"
    else GLIBC_FLOOR=${GLIBC_FLOOR:-2.28} "$root/tools/release/check-linux.sh" "$target" "$bin"
    fi
    ;;
esac

# The native form of a path, for a Windows binary run from Git Bash.
native() {
  if command -v cygpath >/dev/null 2>&1; then cygpath -m "$1"; else printf '%s\n' "$1"; fi
}

cd "$work/cwd"
# Nothing of the user's: a cache of its own, removed with the rest.
GREENLIGHT_CACHE_DIR=$(native "$work/cache")
export GREENLIGHT_CACHE_DIR
# shellcheck disable=SC2086
version=$(${GREENLIGHT_RUN_PREFIX:-} "$bin" --version) || die "greenlight --version failed"
say "version: $version"
want=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -n 1)
case $version in
  "greenlight $want (${GREENLIGHT_GIT_SHA:-}"*) ;;
  *) die "it says '$version', not $want${GREENLIGHT_GIT_SHA:+ of $GREENLIGHT_GIT_SHA}" ;;
esac

rc=0
# shellcheck disable=SC2086
${GREENLIGHT_RUN_PREFIX:-} "$bin" check "$(native "$root/tests/fixtures/detekt-sets")" --no-baseline --format text > "$work/report.txt" 2>&1 || rc=$?
[ "$rc" -eq 1 ] || { cat "$work/report.txt" >&2; die "check exited $rc, not 1 (findings)"; }
grep -q 'Ext.kt:4:53: .*\[UnusedParameter\]' "$work/report.txt" || { cat "$work/report.txt" >&2; die "check did not report the known UnusedParameter finding"; }
say "check: $(tail -n 1 "$work/report.txt")"
[ -z "$(ls -A "$work/cwd")" ] || die "the run wrote into its working directory: $(ls -A "$work/cwd")"
say "ok: $target"
