#!/bin/sh
# Refreshes tests/fixtures/lint-tests-export, the committed export of the demonstration suite
# that tests/lint_tests_export.rs compares in `cargo test`, from a real lint-tests run: the
# expected results always come from the original test runner, never from an edit by hand. On
# demand only: it runs the JVM (Gradle), which nothing in cargo test, greenlight check or CI does.
#
# usage: refresh-fixtures.sh      (ANDROID_HOME, a JDK 17+ and Gradle 8: as export.sh)
#
# Then review `git diff tests/fixtures/lint-tests-export`, and run `cargo test --test
# lint_tests_export`: a changed expectation the ports do not meet fails there.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
fixtures=$here/../../../tests/fixtures/lint-tests-export
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
"$here/export.sh" "$tmp/export" > /dev/null
rm -rf "$fixtures"
mkdir -p "$fixtures"
cp -R "$tmp/export/." "$fixtures/"
echo "refreshed $(cd "$fixtures" && pwd): $(find "$fixtures" -name case.json | wc -l | tr -d ' ') cases"
