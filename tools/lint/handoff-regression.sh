#!/bin/sh
# The lint hand-off against a real Gradle lint run (#189): a Kotlin-only Android app (compileSdk 36,
# minSdk 25, XML report, warningsAsErrors, abortOnError false, and an id lint does not know in its
# own `lint { disable += ... }`) is linted plain, then with the init script `greenlight rules
# --lint-handoff` makes. It checks that
#
#   (a) the hand-off adds no UnknownIssueId: every one in its report is in the plain report too;
#   (b) the app's own unknown id (NoSuchIssueGreenlightTest) is still reported, in both;
#   (c) the ids the script disables are gone: each one the plain report has is not in the other
#       (and the plain report has at least one).
#
# CI has neither Gradle nor an Android SDK, so this is run by hand, for an AGP version and the
# Gradle that goes with it (AGP 8.x does not run on Gradle 9.6 or later):
#
#   tools/lint/handoff-regression.sh 9.3.2 ~/.gradle/wrapper/dists/gradle-9.7.1-bin/*/gradle-9.7.1/bin/gradle
#   tools/lint/handoff-regression.sh 8.13.0 ~/.gradle/wrapper/dists/gradle-8.14.2-bin/*/gradle-8.14.2/bin/gradle
#
# usage: handoff-regression.sh AGP-VERSION GRADLE [greenlight rules options...]
#
# The options after GRADLE go to `greenlight rules --lint-handoff` (`--lint-version 9.6`, to check
# that the script leaves out at run time what the AGP applied does not know). Runs offline: AGP
# must be in the Gradle cache.
#
# From the environment:
#   GREENLIGHT     the greenlight binary (default: target/debug/greenlight of this checkout)
#   ANDROID_HOME   the Android SDK, with platforms/android-36
#   JAVA_HOME      a JDK AGP runs on (17 or 21)
#   KEEP           a directory to leave the project and reports in (default: a temporary one,
#                  removed afterwards)
set -e
: "${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
: "${JAVA_HOME:?set JAVA_HOME to a JDK}"
[ $# -ge 2 ] || { echo "usage: handoff-regression.sh AGP-VERSION GRADLE [greenlight rules options...]" >&2; exit 2; }
agp=$1
gradle=$2
shift 2
here=$(cd "$(dirname "$0")" && pwd)
greenlight=${GREENLIGHT:-$here/../../target/debug/greenlight}
[ -x "$greenlight" ] || { echo "no greenlight binary at $greenlight (cargo build, or set GREENLIGHT)" >&2; exit 1; }
if [ -n "$KEEP" ]; then
    work=$KEEP
    mkdir -p "$work"
else
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
fi
proj=$work/proj
rm -rf "$proj"
mkdir -p "$proj/app/src/main/java/com/example/repro"
cat > "$proj/settings.gradle.kts" <<'EOF'
pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement { repositories { google(); mavenCentral() } }
rootProject.name = "handoff-regression"
include(":app")
EOF
printf 'plugins {\n    id("com.android.application") version "%s" apply false\n}\n' "$agp" > "$proj/build.gradle.kts"
cat > "$proj/app/build.gradle.kts" <<'EOF'
plugins { id("com.android.application") }
android {
    namespace = "com.example.repro"
    compileSdk = 36
    defaultConfig { minSdk = 25; targetSdk = 36 }
    lint {
        xmlReport = true
        warningsAsErrors = true
        abortOnError = false
        disable += "NoSuchIssueGreenlightTest"
    }
}
EOF
cat > "$proj/app/src/main/AndroidManifest.xml" <<'EOF'
<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <application android:label="Repro" />
</manifest>
EOF
cat > "$proj/app/src/main/java/com/example/repro/A.kt" <<'EOF'
package com.example.repro

class A {
    fun price(x: Double): String = String.format("%.2f", x)
}
EOF
echo "sdk.dir=$ANDROID_HOME" > "$proj/local.properties"
# A daemon that has run several AGP versions runs out of Metaspace on the default.
echo "org.gradle.jvmargs=-Xmx2g -XX:MaxMetaspaceSize=1g" > "$proj/gradle.properties"
report=$proj/app/build/reports/lint-results-debug.xml
cd "$proj"

"$greenlight" model . --build-type debug --no-tests --gradlew "$gradle" >"$work/model.log" 2>&1 || { cat "$work/model.log" >&2; exit 1; }
"$gradle" --offline -q :app:lintDebug >"$work/plain.log" 2>&1 || { cat "$work/plain.log" >&2; exit 1; }
cp "$report" "$work/plain.xml"
"$greenlight" rules --lint-handoff . --output "$work/handoff.gradle" "$@"
"$greenlight" rules --lint-handoff . --format ids --quiet --output "$work/handoff.ids" "$@"
rm -rf "$proj/app/build/reports"
"$gradle" --offline --info :app:lintDebug -I "$work/handoff.gradle" >"$work/handoff.log" 2>&1 || { tail -40 "$work/handoff.log" >&2; exit 1; }
cp "$report" "$work/handoff.xml"

ids() { grep -o ' id="[A-Za-z0-9_]*"' "$1" | sed 's/ id="\(.*\)"/\1/' | sort -u; }
unknown() { grep -A3 'id="UnknownIssueId"' "$1" | grep -o 'message="[^"]*"' | sort -u; }
fail=0
echo "AGP $agp: plain report: $(ids "$work/plain.xml" | tr '\n' ' ')"
echo "AGP $agp: hand-off report: $(ids "$work/handoff.xml" | tr '\n' ' ')"
grep "greenlight:" "$work/handoff.log" || true
unknown "$work/plain.xml" >"$work/plain.unknown"
added=$(unknown "$work/handoff.xml" | grep -v -x -F -f "$work/plain.unknown" || true)
if [ -n "$added" ]; then
    echo "FAIL (a): the hand-off adds UnknownIssueId: $added"
    fail=1
else
    echo "ok (a): no UnknownIssueId the plain run lacks"
fi
for r in plain handoff; do
    if unknown "$work/$r.xml" | grep -q NoSuchIssueGreenlightTest; then
        echo "ok (b): $r report has UnknownIssueId for NoSuchIssueGreenlightTest"
    else
        echo "FAIL (b): $r report lacks UnknownIssueId for NoSuchIssueGreenlightTest"
        fail=1
    fi
done
gone=0
for id in $(ids "$work/plain.xml"); do
    if grep -q -x -F "$id" "$work/handoff.ids"; then
        if ids "$work/handoff.xml" | grep -q -x -F "$id"; then
            echo "FAIL (c): $id is disabled but still reported"
            fail=1
        else
            gone=$((gone + 1))
            echo "ok (c): $id, reported plainly, is disabled"
        fi
    fi
done
[ "$gone" -gt 0 ] || { echo "FAIL (c): the plain report has none of the ids the hand-off disables"; fail=1; }
[ -n "$KEEP" ] && echo "project and reports in $work"
exit $fail
