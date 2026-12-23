#!/bin/sh
# The real Android lint over a fixture, on a platform with data files of the fixture's own: for a
# check of platform data no published platform ships (`data/permission-versions.xml`). Writes the
# fixture's expected.xml with oracle.sh, or with gradle-fixture.sh when it is a Gradle build.
#
# usage: oracle-platform.sh DIR ISSUES
#
#   DIR     the fixture; the files of its platform/data/ are added to the platform's data/
#   ISSUES  as for oracle.sh (a Gradle build's own `lint { checkOnly … }` names them)
#
# From the environment: what oracle.sh or gradle-fixture.sh takes. COMPILE_SDK is the name of the
# platform after `android-` (default 35; for a Gradle build the one its `compileSdk` means). The SDK
# itself is not touched: lint runs on a directory of links to it.
set -e
: "${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
[ $# -eq 2 ] || { echo "usage: oracle-platform.sh DIR ISSUES" >&2; exit 2; }
tools=$(cd "$(dirname "$0")" && pwd)
dir=$(cd "$1" && pwd)
platform=platforms/android-${COMPILE_SDK:-35}
[ -d "$ANDROID_HOME/$platform/data" ] || { echo "no $platform in $ANDROID_HOME" >&2; exit 1; }
sdk=$(mktemp -d)
trap 'rm -rf "$sdk"' EXIT
mkdir -p "$sdk/$platform/data"
for f in "$ANDROID_HOME"/*; do [ "${f##*/}" = platforms ] || ln -s "$f" "$sdk/"; done
for f in "$ANDROID_HOME/$platform"/*; do [ "${f##*/}" = data ] || ln -s "$f" "$sdk/$platform/"; done
for f in "$ANDROID_HOME/$platform"/data/*; do ln -s "$f" "$sdk/$platform/data/"; done
for f in "$dir"/platform/data/*; do [ ! -f "$f" ] || cp "$f" "$sdk/$platform/data/"; done
export ANDROID_HOME="$sdk" ANDROID_SDK_ROOT="$sdk"
if [ -f "$dir/settings.gradle.kts" ]; then
    "$tools/gradle-fixture.sh" "$dir"
else
    "$tools/oracle.sh" "$dir" "$2"
fi
