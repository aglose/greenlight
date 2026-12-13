#!/bin/sh
# Regenerates tests/fixtures/ported-gradle-lint/expected.xml with the real Android lint: the
# reference of issue #192. On demand only: nothing here runs in cargo test, greenlight check or CI
# (`cargo test` compares greenlight's port with the committed report, tests/ported_gradle_lint.rs).
#
# The fixture is a Gradle project of Android library modules whose build.gradle.kts files hold
# every declaration form of docs/CUSTOM-RULES.md section 5. lint's command line refuses a
# directory with Gradle build files, so lint runs as `gradle lint` (the AGP lint task, the
# version docs/PORTING-LINT.md names), with the detectors of checks/ (the original Kotlin of
# examples/ported/sample_only_dependency.rs, and a probe reporting what lint hands over at each
# of its three cookies) on every module's lintChecks, through init.gradle. The fixture is copied
# first, so that it stays as committed; its dependencies resolve against a stub repository of
# empty artifacts made here.
#
# usage: regenerate.sh [FIXTURE]   default tests/fixtures/ported-gradle-lint
#
# From the environment:
#   ANDROID_HOME   the Android SDK, with platforms/android-35
#   GRADLE         the Gradle command (default gradle): 9.x, as AGP 9.6.0-alpha02 asks
#   JAVA_HOME      a JDK 17+ (the one on the PATH otherwise)
set -eu
LC_ALL=C
export LC_ALL
here=$(cd "$(dirname "$0")" && pwd)
fixture=${1:-$here/../../../tests/fixtures/ported-gradle-lint}
fixture=$(cd "$fixture" && pwd)
: "${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
gradle=${GRADLE:-gradle}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

(cd "$here/checks" && "$gradle" --console=plain -q jar)
jar=$here/checks/build/libs/gradle-deps-checks.jar

# The stub repository: an empty jar and a bare pom per catalog library.
repo=$work/repo
for a in core images images-extra ui-compose-material x; do
    d=$repo/com/example/$a/1.0.0
    mkdir -p "$d"
    printf '<project><modelVersion>4.0.0</modelVersion><groupId>com.example</groupId><artifactId>%s</artifactId><version>1.0.0</version></project>\n' "$a" > "$d/$a-1.0.0.pom"
    printf 'PK\005\006\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000\000' > "$d/$a-1.0.0.jar"
done

cp -R "$fixture" "$work/project"
rm -f "$work/project/expected.xml"
(cd "$work/project" && "$gradle" --console=plain -q -I "$here/init.gradle" \
    -Dgreenlight.checksJar="$jar" -Dgreenlight.stubRepo="file://$repo" lint --continue) || true
reports=$work/project/build/lint-reports
[ -d "$reports" ] || { echo "lint wrote no report: see the Gradle output above" >&2; exit 1; }

# One report: the modules' in the order of their names, paths relative to the project (what
# lint's own Gradle report of a multi-module project holds for a module's files, as the
# fixtures of tests/fixtures/lint/gradle).
out=$fixture/expected.xml
by=$(sed -n 's/^<issues format="6" by="\(.*\)">$/\1/p' "$reports/_.xml")
{
    printf '<?xml version="1.0" encoding="UTF-8"?>\n<issues format="6" by="%s (./gradlew lint)">\n' "$by"
    for r in "$reports"/*.xml; do
        sed -e '1,2d' -e '$d' "$r"
    done | sed -e "s#file=\"$work/project/#file=\"#" -e "s#file=\"/private$work/project/#file=\"#"
    printf '\n</issues>\n'
} > "$out"
grep -q "$work" "$out" && { echo "an absolute path is left in $out" >&2; exit 1; }
echo "$(grep -c '<issue$' "$out") findings in $out"
