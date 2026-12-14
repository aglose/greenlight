#!/bin/sh
# Exports the cases of the demonstration suite (demo/) for tools/lint/parity-cases.sh: on demand
# only, never from cargo test, greenlight check or CI. A team's own suite exports the same way:
# its test task given -PgreenlightLintExport=DIR (docs/CUSTOM-RULES.md section 5, "Exporting
# lint-tests cases").
#
# usage: export.sh [--validate-options] [EXPORT_DIR]   default demo/build/greenlight-lint-export; prints it last
#
# From the environment: ANDROID_HOME (lint-tests reads the SDK's platforms), a JDK 17+ and
# Gradle 8 on the PATH. lint-tests 32.6.0-alpha02 (lint 9.6, the version of greenlight's lint
# oracles) and everything it depends on are fetched by Gradle and checked against the sha256
# sums of demo/gradle/verification-metadata.xml.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
validate=""
if [ "${1:-}" = "--validate-options" ]; then
    validate="-PgreenlightLintExportValidateOptions=true"
    shift
fi
out=${1:-$here/demo/build/greenlight-lint-export}
case $out in /*) ;; *) out=$(pwd)/$out ;; esac
: "${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
cd "$here/demo"
# The test task empties $out first. A failing test still exports its cases, marked "failed".
# shellcheck disable=SC2086 # optional Gradle property flag
gradle --console=plain -q test -PgreenlightLintExport="$out" $validate
echo "$out"
