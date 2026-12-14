#!/bin/sh
# Regenerates the expected.xml of tests/fixtures/ported-gradle-lint and
# tests/fixtures/ported-gradle-lint-conventions with the real Android lint: the references of
# issue #192. On demand only: nothing here runs in cargo test, greenlight check or CI (`cargo test`
# compares greenlight's ports with the committed reports, tests/ported_gradle_lint.rs).
#
# Each fixture is a Gradle project whose build.gradle.kts files hold the declaration forms and
# the layouts of docs/CUSTOM-RULES.md section 5. lint's command line refuses a directory with
# Gradle build files, so lint runs as `gradle lint` (the AGP lint task, the version
# docs/PORTING-LINT.md names), with the detectors of checks/ (the original Kotlin of
# examples/ported/sample_only_dependency.rs, and a probe reporting what lint hands over at each
# of its three cookies, and the calls of the dependency blocks it hands to checkMethodCall, issue
# #211) on the lintChecks of every module that has lint, through init.gradle. A
# fixture is copied first, so that it stays as committed; its dependencies resolve against a stub
# repository of empty artifacts made here.
#
# usage: regenerate.sh [FIXTURE...]   default tests/fixtures/ported-gradle-lint and
#                                    tests/fixtures/ported-gradle-lint-conventions
#
# For each fixture it fails, and writes nothing for it, unless Gradle succeeded and every module
# the init script gave the detectors (each Android module, and each JVM module applying
# com.android.lint) wrote its report: lint finding errors is expected (abortOnError is off, so
# that is no failure), lint not running in a module is not.
#
# From the environment:
#   ANDROID_HOME   the Android SDK, with platforms/android-35
#   GRADLE         the Gradle command (default gradle): 9.x, as AGP 9.6.0-alpha02 asks
#   JAVA_HOME      a JDK 17+ (the one on the PATH otherwise)
set -eu
LC_ALL=C
export LC_ALL
here=$(cd "$(dirname "$0")" && pwd)
: "${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
gradle=${GRADLE:-gradle}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if [ $# -eq 0 ]; then
    set -- "$here/../../../tests/fixtures/ported-gradle-lint" "$here/../../../tests/fixtures/ported-gradle-lint-conventions"
fi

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

n=0
for fixture in "$@"; do
    fixture=$(cd "$fixture" && pwd)
    n=$((n + 1))
    project=$work/project$n
    cp -R "$fixture" "$project"
    rm -f "$project/expected.xml"
    status=0
    (cd "$project" && "$gradle" --console=plain -q -I "$here/init.gradle" \
        -Dgreenlight.checksJar="$jar" -Dgreenlight.stubRepo="file://$repo" lint --continue) || status=$?
    if [ "$status" -ne 0 ]; then
        echo "$fixture: Gradle failed (status $status), so lint did not run everywhere: see its output above" >&2
        exit 1
    fi
    reports=$project/build/lint-reports
    expected=$project/build/lint-expected
    [ -d "$expected" ] || { echo "$fixture: no module has lint" >&2; exit 1; }
    for m in "$expected"/*; do
        name=$(basename "$m")
        [ -f "$reports/$name.xml" ] || { echo "$fixture: lint did not run in $(cat "$m") (no $name.xml)" >&2; exit 1; }
    done
    for r in "$reports"/*.xml; do
        [ -f "$expected/$(basename "$r" .xml)" ] || { echo "$fixture: a report of no module set up: $r" >&2; exit 1; }
    done

    # One report: the modules' in the order of their names, paths relative to the project (what
    # lint's own Gradle report of a multi-module project holds for a module's files, as the
    # fixtures of tests/fixtures/lint/gradle).
    out=$fixture/expected.xml.new
    by=$(sed -n 's/^<issues format="6" by="\(.*\)">$/\1/p' "$(ls "$reports"/*.xml | head -n 1)")
    {
        printf '<?xml version="1.0" encoding="UTF-8"?>\n<issues format="6" by="%s (./gradlew lint)">\n' "$by"
        for r in "$reports"/*.xml; do
            sed -e '1,2d' -e '$d' "$r"
        done | sed -e "s#file=\"$project/#file=\"#" -e "s#file=\"/private$project/#file=\"#"
        printf '\n</issues>\n'
    } > "$out"
    if grep -q "$project" "$out"; then
        rm -f "$out"
        echo "$fixture: an absolute path is left in the report" >&2
        exit 1
    fi
    mv "$out" "$fixture/expected.xml"
    echo "$(grep -c '<issue$' "$fixture/expected.xml") findings from $(ls "$reports" | wc -l | tr -d ' ') modules in $fixture/expected.xml"
done
