#!/bin/sh
# Gradle whose lint runs on another day: gradle-fixture.sh's GRADLE for a case that holds only on
# some days (its greenlight.toml has the same date as `[lint] today`).
#
#   LINT_TODAY=2023-06-01 REAL_GRADLE=… LINT_HOME=… GRADLE=tools/lint/gradle-today/gradle.sh \
#       tools/lint/gradle-fixture.sh DIR
#
# From the environment:
#   LINT_TODAY    the date
#   LINT_HOME     a lint 9.6 whose lib/*.jar compile the registry
#   REAL_GRADLE   the Gradle command (default gradle)
#   JAVA_HOME     a JDK
# The environment must reach lint's worker: no Gradle daemon started without LINT_TODAY.
set -eu
: "${LINT_TODAY:?set LINT_TODAY to a date (2023-06-01)}"
: "${LINT_HOME:?set LINT_HOME to the directory of lint 9.6}"
: "${JAVA_HOME:?set JAVA_HOME to a JDK}"
here=$(cd "$(dirname "$0")" && pwd)
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
"$JAVA_HOME/bin/javac" --release 17 -cp "$LINT_HOME/lib/*" -d "$out/classes" "$here/TodayRegistry.java"
printf 'Lint-Registry-v2: TodayRegistry\n' > "$out/manifest"
"$JAVA_HOME/bin/jar" cfm "$out/today.jar" "$out/manifest" -C "$out/classes" .
cat > "$out/init.gradle" <<INIT
allprojects {
    ["com.android.application", "com.android.library"].each { id ->
        plugins.withId(id) { dependencies.add("lintChecks", files("$out/today.jar")) }
    }
}
INIT
"${REAL_GRADLE:-gradle}" -I "$out/init.gradle" "$@"
