#!/bin/sh
# Writes the expected.xml of a fixture of greenlight's built-in Gradle checks
# (tests/fixtures/lint/gradle/<case>/) with the real Android lint, run as `gradle lint` on a copy of
# the fixture (lint's command line refuses a directory with Gradle build files). Each module's
# own `lint { checkOnly … }` names the issues, as in the existing cases. On demand only: nothing
# here runs in cargo test or CI.
#
# usage: gradle-fixture.sh DIR
#
# It fails, and writes nothing, unless Gradle succeeded and every module that ran lint wrote its
# XML report (`lint { xmlReport = true }`, abortOnError off: lint finding errors is no failure).
#
# From the environment:
#   ANDROID_HOME   the Android SDK
#   GRADLE         the Gradle command (default gradle): 9.x, as AGP 9.6.0-alpha02 asks
#   JAVA_HOME      a JDK 17+ (the one on the PATH otherwise)
set -eu
LC_ALL=C
export LC_ALL
fixture=$(cd "${1:?usage: gradle-fixture.sh DIR}" && pwd)
: "${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
gradle=${GRADLE:-gradle}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
project=$work/project
cp -R "$fixture" "$project"
rm -f "$project/expected.xml"
status=0
(cd "$project" && "$gradle" --console=plain -q lint --continue) || status=$?
[ "$status" -eq 0 ] || { echo "Gradle failed (status $status): lint did not run everywhere" >&2; exit 1; }

# Whether a directory of the project belongs to an included build, which has settings of its own.
in_included_build() {
    d=$1
    while [ "$d" != . ]; do
        [ ! -e "$project/$d/settings.gradle.kts" ] && [ ! -e "$project/$d/settings.gradle" ] || return 0
        d=$(dirname "$d")
    done
    return 1
}

# The modules lint ran in: those with a lint task's intermediate output.
reports=""
for dir in $(cd "$project" && find . -path '*/build/intermediates/lint*' -prune -print | sed 's#/build/intermediates/.*##' | sort -u); do
    r=$(ls "$project/$dir"/build/reports/lint-results*.xml 2>/dev/null | head -n 1)
    # A dynamic feature's findings are in its application's report.
    [ -n "$r" ] || ! grep -qs 'com\.android\.dynamic-feature' "$project/$dir/build.gradle.kts" "$project/$dir/build.gradle" || continue
    # `gradle lint` does not run in an included build, whose libraries only give lint their models.
    [ -n "$r" ] || ! in_included_build "$dir" || continue
    [ -n "$r" ] || { echo "lint ran in $dir but wrote no XML report" >&2; exit 1; }
    reports="$reports $r"
done
[ -n "$reports" ] || { echo "lint ran in no module" >&2; exit 1; }

out=$fixture/expected.xml
by=$(sed -n 's/^<issues format="6" by="\(.*\)">$/\1/p' $(echo $reports | cut -d' ' -f1))
{
    printf '<?xml version="1.0" encoding="UTF-8"?>\n<issues format="6" by="%s (./gradlew lint)">\n' "$by"
    for r in $reports; do
        sed -e '1,2d' -e '$d' "$r"
    done | sed -e "s#file=\"$project/#file=\"#" -e "s#file=\"/private$project/#file=\"#"
    printf '\n</issues>\n'
} > "$out.new"
if grep -q "$project" "$out.new"; then
    rm -f "$out.new"
    echo "an absolute path is left in the report" >&2
    exit 1
fi
mv "$out.new" "$out"
echo "$(grep -c '<issue$' "$out") findings in $out"
