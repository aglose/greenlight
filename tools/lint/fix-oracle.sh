#!/bin/sh
# The real Android lint's safe quick fixes over a fixture: the oracle for `greenlight fix --lint`.
# Writes the case's after/ tree (lint --apply-suggestions run on a copy of before/) and its
# expected.xml (lint's report of before/, through oracle.sh).
#
# usage: fix-oracle.sh CASE
#
#   CASE   a directory of tests/fixtures/lint-fix: before/ (a project in the layout lint's command
#          line reads: AndroidManifest.xml, res/, a lint.xml lint picks up by itself) and ids.txt
#          (the issues to check, comma-separated, lint's --check)
#
# From the environment: LINT, ANDROID_HOME, JAVA_HOME, KOTLIN_STDLIB, COMPILE_SDK, as oracle.sh.
set -e
: "${LINT:?set LINT to the lint command}"
: "${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
: "${JAVA_HOME:?set JAVA_HOME to a JDK}"
: "${KOTLIN_STDLIB:?set KOTLIN_STDLIB to the jar of kotlin-stdlib}"
[ $# -eq 1 ] || { echo "usage: fix-oracle.sh CASE" >&2; exit 2; }
case=$(cd "$1" && pwd)
[ -d "$case/before" ] && [ -f "$case/ids.txt" ] || { echo "$case: needs before/ and ids.txt" >&2; exit 2; }
issues=$(tr -d ' \n' < "$case/ids.txt")
sdk=${COMPILE_SDK:-35}
libraries="$ANDROID_HOME/platforms/android-$sdk/android.jar:$KOTLIN_STDLIB"
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The report, of an untouched copy.
cp -R "$case/before" "$work/report"
"$here/oracle.sh" "$work/report" "$issues" > /dev/null
cp "$work/report/expected.xml" "$case/expected.xml"

# The fixes: lint edits the files it reads in place.
cp -R "$case/before" "$work/fixed"
export JAVA_HOME
(cd "$work/fixed" && "$LINT" --quiet --sdk-home "$ANDROID_HOME" --compile-sdk-version "$sdk" --libraries "$libraries" \
    --check "$issues" --apply-suggestions --xml "$work/fixed.xml" . > "$work/fixed.log" 2>&1) || true
[ -f "$work/fixed.xml" ] || { cat "$work/fixed.log" >&2; echo "lint wrote no report" >&2; exit 1; }
rm -rf "$case/after"
cp -R "$work/fixed" "$case/after"
echo "$(grep -c '<issue$' "$case/expected.xml" || true) findings; edits:"
diff -r "$case/before" "$case/after" || true
