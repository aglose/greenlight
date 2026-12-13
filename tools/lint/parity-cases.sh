#!/bin/sh
# `greenlight parity --custom` over the cases a lint-tests suite exported (the adapter in
# tools/lint/test-export/adapter; the format is docs/CUSTOM-RULES.md section 5, "Exporting
# lint-tests cases"). One parity run per case, on the case's own tree and lint's report of it.
#
# usage: parity-cases.sh [--issue ID] [--case GLOB] [--strict] [-v] EXPORT_DIR -- GREENLIGHT...
#
#   EXPORT_DIR    the export: one directory per case, each with its case.json
#   GREENLIGHT…   the greenlight that has the port, as a command: the binary your rule crate
#                 builds, `greenlight --plugin LIB`, or `cargo run -q --release --example X --`
#   --issue ID    only the cases whose test checks ID, compared for ID alone (parity --only ID)
#   --case GLOB   only the cases whose name (<test class>/<method>) matches GLOB
#   --strict      an unsupported case fails the run instead of being listed apart
#   -v            print greenlight's table for every case, not only for those that fail
#
# A case is compared only when its test passed ("test": "passed") and the export supports it
# ("status": "findings" or "clean"). The others are listed with why and never count as passed.
#
# Exit status: 0 when at least one case was compared, every compared case passed (nothing
# missed, nothing extra: parity's own status), and no selected case is unverified (its test
# failed or did not finish), nor, with --strict, unsupported; 1 otherwise; 2 on a usage error or
# when greenlight itself failed.
set -u

issue=""
pattern="*"
strict=0
verbose=0
while [ $# -gt 0 ]; do
    case $1 in
        --issue) issue=${2:?--issue needs an id}; shift 2 ;;
        --case) pattern=${2:?--case needs a pattern}; shift 2 ;;
        --strict) strict=1; shift ;;
        -v) verbose=1; shift ;;
        --) echo "parity-cases.sh: no EXPORT_DIR" >&2; exit 2 ;;
        -*) echo "parity-cases.sh: unknown option $1" >&2; exit 2 ;;
        *) break ;;
    esac
done
[ $# -ge 3 ] && [ "$2" = "--" ] || {
    echo "usage: parity-cases.sh [--issue ID] [--case GLOB] [--strict] [-v] EXPORT_DIR -- GREENLIGHT..." >&2
    exit 2
}
export_dir=$1
shift 2
[ -d "$export_dir" ] || { echo "parity-cases.sh: $export_dir: no such directory" >&2; exit 2; }

# A top-level string value of a manifest: the adapter writes one key per line.
field() { sed -n "s/^  \"$2\": \"\\(.*\\)\",\$/\\1/p" "$1"; }
line() { sed -n "s/^  \"$2\": \\(.*\\),\$/\\1/p" "$1"; }

passed=0 failed=0 unsupported=0 unverified=0 errors=0 selected=0
out=$(mktemp)
list=$(mktemp)
trap 'rm -f "$out" "$list"' EXIT
find "$export_dir" -name case.json -type f | LC_ALL=C sort > "$list"
while IFS= read -r manifest; do
    dir=$(dirname "$manifest")
    name=$(field "$manifest" case)
    # shellcheck disable=SC2254 # GLOB is a pattern
    case $name in $pattern) ;; *) continue ;; esac
    if [ -n "$issue" ] && ! line "$manifest" issues | grep -qF "\"$issue\""; then
        continue
    fi
    selected=$((selected + 1))
    format=$(line "$manifest" format)
    status=$(field "$manifest" status)
    test=$(field "$manifest" test)
    if [ "$format" != 1 ]; then
        echo "ERROR        $name: manifest format $format, this script reads format 1"
        errors=$((errors + 1))
        continue
    fi
    if [ "$test" != passed ]; then
        echo "UNVERIFIED   $name: its test $test; lint's findings are not the suite's"
        unverified=$((unverified + 1))
        continue
    fi
    case $status in
        findings|clean) ;;
        unsupported)
            echo "UNSUPPORTED  $name: $(line "$manifest" reasons)"
            unsupported=$((unsupported + 1))
            continue
            ;;
        *)
            echo "ERROR        $name: unknown status '$status'"
            errors=$((errors + 1))
            continue
            ;;
    esac
    root=$dir/$(field "$manifest" root)
    report=$dir/$(field "$manifest" report)
    if [ -n "$issue" ]; then
        "$@" parity "$root" --custom --only "$issue" --lint-report "$report" --examples > "$out" 2>&1
    else
        "$@" parity "$root" --custom --lint-report "$report" --examples > "$out" 2>&1
    fi
    st=$?
    case $st in
        0)
            echo "PASS         $name ($status)"
            passed=$((passed + 1))
            [ $verbose = 1 ] && sed 's/^/    /' "$out"
            ;;
        1)
            echo "FAIL         $name ($status)"
            failed=$((failed + 1))
            sed 's/^/    /' "$out"
            ;;
        *)
            echo "ERROR        $name: greenlight exited $st"
            errors=$((errors + 1))
            sed 's/^/    /' "$out"
            ;;
    esac
done < "$list"

compared=$((passed + failed))
echo "$selected cases${issue:+ for $issue}: $compared compared, $passed passed, $failed failed, $unsupported unsupported, $unverified unverified, $errors errors"
[ $errors -eq 0 ] || exit 2
if [ $compared -eq 0 ]; then
    echo "parity-cases.sh: no case compared${issue:+ for $issue}: nothing is verified" >&2
    exit 1
fi
[ $failed -eq 0 ] && [ $unverified -eq 0 ] && { [ $strict = 0 ] || [ $unsupported -eq 0 ]; } && exit 0
exit 1
