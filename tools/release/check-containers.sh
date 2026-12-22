#!/bin/sh
# Runs a Linux release archive inside clean distribution containers, as a user's CI image would
# (.github/workflows/release.yml, at the end of each Linux build leg):
#
#   tools/release/check-containers.sh TARGET ARCHIVE
#
# For each image it starts a fresh container (`docker run --rm`, no network) with this checkout
# mounted read-only, and runs tools/release/check-installed.sh in it with the image's own /bin/sh
# (busybox on Alpine): the archive is unpacked into a fresh read-only folder, `greenlight
# --version` runs, and a real `check` of tests/fixtures/detekt-sets must exit 1 with the known
# UnusedParameter finding. The images have no binutils, so the ELF checks (tools/release/
# check-linux.sh, which the build leg already ran on the runner) are skipped inside them.
#
# Images (GREENLIGHT_CONTAINER_IMAGES, space-separated, overrides):
#   *-linux-gnu   ubuntu:22.04 debian:12      (glibc 2.35 and 2.36; the binary needs 2.28)
#   *-linux-musl  alpine:latest ubuntu:22.04  (static: musl's own distribution, and a glibc one)
#
# The container's platform is the target's architecture (linux/amd64 or linux/arm64): on a runner
# of that architecture the containers run natively. Needs `docker`.
set -eu

say() { echo "check-containers.sh: $*" >&2; }

[ $# -eq 2 ] || { echo "usage: $0 TARGET ARCHIVE" >&2; exit 2; }
target=$1
archive=$2
root=$(cd "$(dirname "$0")/../.." && pwd)
case $archive in /*) ;; *) archive=$PWD/$archive ;; esac
[ -f "$archive" ] || { say "no archive $archive"; exit 2; }
name=$(basename "$archive")

case $target in
  *-linux-gnu) images=${GREENLIGHT_CONTAINER_IMAGES:-ubuntu:22.04 debian:12} ;;
  *-linux-musl) images=${GREENLIGHT_CONTAINER_IMAGES:-alpine:latest ubuntu:22.04} ;;
  *) say "$target is not a Linux target"; exit 2 ;;
esac
case $target in
  x86_64-*) platform=linux/amd64 ;;
  aarch64-*) platform=linux/arm64 ;;
  *) say "no container platform for $target"; exit 2 ;;
esac
command -v docker >/dev/null 2>&1 || { say "no docker"; exit 2; }

failed=
for image in $images; do
  say "== $image ($platform): $target"
  # Pulled first, so the run itself can have no network at all.
  docker pull -q --platform "$platform" "$image" >/dev/null || { failed="$failed $image"; continue; }
  if docker run --rm --platform "$platform" --network none \
    -v "$root:/src:ro" -v "$archive:/archive/$name:ro" \
    -e GREENLIGHT_SKIP_ELF_CHECK=1 \
    "$image" sh /src/tools/release/check-installed.sh "$target" "/archive/$name"; then
    say "ok: $image"
  else
    say "FAILED: $image"
    [ -z "${GITHUB_ACTIONS:-}" ] || echo "::error title=container check $target::$target does not run in a clean $image container"
    failed="$failed $image"
  fi
done

[ -z "$failed" ] || { say "FAILED in:$failed"; exit 1; }
say "ok: $target in $images"
