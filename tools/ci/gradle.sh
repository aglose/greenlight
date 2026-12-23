#!/bin/sh
# Fetches the Gradle that tests/model_gradle.rs runs in CI, checks it against the SHA-256 sum below
# (https://gradle.org/release-checksums/) and unpacks it. Prints the launcher's path on its last line.
#
#   tools/ci/gradle.sh [DIR]      DIR: where it is kept (default: target/ci-gradle in the checkout).
#                                 A Gradle of this version already there is not fetched again.
set -eu

version=9.7.1
sum=acd53f1edaf02f1a8ff99879f8a34b302661a057d9b063ae9e35b552f804d20a

root=$(cd "$(dirname "$0")/../.." && pwd)
dir=${1:-$root/target/ci-gradle}
launcher=$dir/gradle-$version/bin/gradle

if [ ! -x "$launcher" ]; then
  mkdir -p "$dir"
  tmp=$(mktemp -d "$dir/fetch.XXXXXX")
  trap 'rm -rf "$tmp"' EXIT
  zip=$tmp/gradle-$version-bin.zip
  curl --fail --silent --show-error --location --retry 3 --retry-delay 2 --output "$zip" \
    "https://services.gradle.org/distributions/gradle-$version-bin.zip"
  if command -v sha256sum >/dev/null 2>&1; then got=$(sha256sum "$zip"); else got=$(shasum -a 256 "$zip"); fi
  [ "${got%% *}" = "$sum" ] || { echo "gradle.sh: CHECKSUM MISMATCH for $zip: ${got%% *}, not $sum" >&2; exit 1; }
  unzip -q "$zip" -d "$tmp"
  rm -rf "$dir/gradle-$version"
  mv "$tmp/gradle-$version" "$dir/"
fi
echo "$launcher"
