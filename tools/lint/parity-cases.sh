#!/bin/sh
# `greenlight parity --custom` over the cases a lint-tests suite exported (the adapter in
# tools/lint/test-export/adapter; the format is docs/CUSTOM-RULES.md section 5, "Exporting
# lint-tests cases"). One parity run per case, on the case's own tree and lint's report of it.
#
# usage: parity-cases.sh [--issue ID] [--case GLOB] [--strict] [--diagnose] [-v] EXPORT_DIR -- GREENLIGHT... [--with OPTION...]
#
#   EXPORT_DIR    the export: one directory per case, each with its case.json
#   GREENLIGHT…   the greenlight that has the port, as a command: the binary your rule crate
#                 builds, `greenlight`, or `cargo run -q --release --example X --`
#   --with OPTION…  options for greenlight, which the script puts after each subcommand it runs
#                 (rules, check, parity): `-- greenlight --with --plugin LIB`. They cannot go
#                 before the subcommand: greenlight takes --plugin and --rules after it.
#   --issue ID    only the cases whose test checks ID, compared for ID alone (parity --only ID)
#   --case GLOB   only the cases whose name (<test class>/<method>) matches GLOB
#   --strict      an unsupported case fails the run instead of being listed apart
#   --diagnose    print migration diagnostics for unsupported cases (from opt-in option validation)
#   -v            print greenlight's table for every case, not only for those that fail
#
# A case PASSes only when all of this holds, each shown by greenlight itself:
#   - its test passed and the export supports it ("test": "passed", "status": "findings"/"clean");
#   - its manifest is whole (root, report and every file of "files" exist under the case), and
#     lint's report agrees with it: it ends with its closing tag, and has as many <issue> of each
#     id as the manifest's "findings" says (none for a clean case);
#   - the port has every issue id the case checks (the manifest's "issues" and "findings" ids; with
#     --issue, that id alone), implemented and on;
#   - greenlight analysed at least as many files of the tree as the manifest lists;
#   - parity (--json) compared those ids and reproduced every finding of the manifest, exactly:
#     matched = the manifest's count of each id, nothing missed, nothing extra, columns, messages
#     and severities equal.
# The others are listed with why, and never count as passed: FAIL (compared, not the same),
# NOT-PORTED (the port lacks an id the case checks), UNSUPPORTED, UNVERIFIED (the test failed
# or did not finish), ERROR (the export or greenlight is not usable: nothing was compared).
#
# Exit status: 0 when at least one case was compared and passed, and no selected case failed, is
# NOT-PORTED or UNVERIFIED (nor, with --strict, UNSUPPORTED); 1 otherwise; 2 on a usage error,
# on an ERROR, or when greenlight itself fails or prints what this script cannot read.
set -u

usage() {
    echo "usage: parity-cases.sh [--issue ID] [--case GLOB] [--strict] [--diagnose] [-v] EXPORT_DIR -- GREENLIGHT... [--with OPTION...]" >&2
    exit 2
}
die() {
    echo "parity-cases.sh: $*" >&2
    exit 2
}

issue=""
pattern="*"
strict=0
diagnose=0
verbose=0
while [ $# -gt 0 ]; do
    case $1 in
        --issue)
            [ $# -ge 2 ] && [ -n "$2" ] || die "--issue needs an id"
            issue=$2
            shift 2
            ;;
        --case)
            [ $# -ge 2 ] && [ -n "$2" ] || die "--case needs a pattern"
            pattern=$2
            shift 2
            ;;
        --strict) strict=1; shift ;;
        --diagnose) diagnose=1; shift ;;
        -v) verbose=1; shift ;;
        --) die "no EXPORT_DIR" ;;
        -*) die "unknown option $1" ;;
        *) break ;;
    esac
done
[ $# -ge 3 ] && [ "$2" = "--" ] || usage
export_dir=$1
shift 2
[ -d "$export_dir" ] || die "$export_dir: no such directory"

# The greenlight command, and the options that follow its subcommand: each word shell-quoted,
# for eval (the words are the caller's own; quoting keeps spaces and quotes in a path intact).
q() { printf "'%s' " "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"; }
GL_CMD="" GL_OPTS="" in_opts=0
for word in "$@"; do
    if [ $in_opts = 0 ] && [ "$word" = "--with" ]; then
        in_opts=1
    elif [ $in_opts = 0 ]; then
        GL_CMD="$GL_CMD$(q "$word")"
    else
        GL_OPTS="$GL_OPTS$(q "$word")"
    fi
done
[ -n "$GL_CMD" ] || usage
# gl SUBCOMMAND ARGS...: GREENLIGHT SUBCOMMAND ARGS... OPTION...
gl() {
    # Expand positional parameters inside the quoted command. Manifest
    # paths stay data, and each argument saves a shell and a sed process.
    eval "$GL_CMD" '"$@"' "$GL_OPTS"
}

# A top-level value of a manifest: the adapter writes one key per line. In the shell itself, since
# several are read of every case. Return via $value to avoid a subshell per field.
field() { value_between "$1" "  \"$2\": \"" '",'; }
line() { value_between "$1" "  \"$2\": " ','; }
# value_between FILE BEFORE AFTER: of the first line that starts with BEFORE and ends with AFTER,
# what is between them.
value_between() {
    value=
    while IFS= read -r vb_l || [ -n "$vb_l" ]; do
        case $vb_l in
            "$2"*"$3")
                vb_l=${vb_l#"$2"}
                value=${vb_l%"$3"}
                return
                ;;
        esac
    done < "$1"
}
# The strings of a JSON array on one line, one per line.
strings() {
    printf '%s\n' "$1" | awk '{
        gsub(/^\[|\]$/, "")
        n = split($0, a, /", *"/)
        for (i = 1; i <= n; i++) { s = a[i]; gsub(/^"|"$/, "", s); if (s != "") print s }
    }'
}
# {"Id": 2, "Other": 1} as "Id 2" lines, sorted; a part that is not that as "!bad PART".
counts() {
    printf '%s\n' "$1" | awk '{
        gsub(/^\{|\}$/, "")
        n = split($0, p, /, */)
        for (i = 1; i <= n; i++) {
            if (p[i] == "") continue
            if (match(p[i], /^"[A-Za-z0-9_.-]+": [0-9]+$/)) {
                split(p[i], kv, /": /); id = kv[1]; sub(/^"/, "", id); print id, kv[2]
            } else print "!bad", p[i]
        }
    }' | LC_ALL=C sort
}
# A lint report's issues by id as "Id N" lines, sorted; "!truncated" when it does not begin and
# end as an <issues> document, "!no-id" for an <issue> with no id before the next one.
report_counts() {
    awk '
        /[^[:space:]]/ { if (first == "") first = $0; last = $0 }
        /<issue([[:space:]]|$)/ { if (pending) bad = 1; pending = 1 }
        pending && match($0, /[[:space:]]id="[^"]+"/) {
            id = substr($0, RSTART, RLENGTH); sub(/^[[:space:]]id="/, "", id); sub(/"$/, "", id)
            n[id]++; pending = 0
        }
        END {
            s = last; gsub(/^[[:space:]]+|[[:space:]]+$/, "", s)
            if (s != "</issues>" || first !~ /^<(\?xml|issues)/) print "!truncated"
            if (pending || bad) print "!no-id"
            for (id in n) print id, n[id]
        }' "$1" | LC_ALL=C sort
}

# Locations in a lint report that escape the case root (absolute, .., drive/URI).
report_locations() {
    awk '
        match($0, /[[:space:]]file="[^"]*"/) {
            p = substr($0, RSTART, RLENGTH)
            sub(/^[[:space:]]file="/, "", p)
            sub(/"$/, "", p)
            print p
        }' "$1"
}

passed=0 failed=0 unsupported=0 unverified=0 notported=0 errors=0 selected=0 migratable=0
out=$(mktemp)
err=$(mktemp)
list=$(mktemp)
ported=$(mktemp)
trap 'rm -f "$out" "$err" "$list" "$ported"' EXIT

# The rules the port carries: its `rules --json`. Without them nothing can be said of any case.
if ! gl rules --json > "$out" 2> "$err"; then
    cat "$err" >&2
    die "greenlight rules --json failed: is GREENLIGHT the greenlight that has the port (options after --with)?"
fi
tr '{}' '\n\n' < "$out" | grep '^"id":"[^"][^"]*","origin":"[a-z][a-z]*","set":"[^"]*","implemented":true,' | cut -d'"' -f4 | LC_ALL=C sort > "$ported"
[ -s "$ported" ] || die "greenlight rules --json lists no implemented rule: not a greenlight this script can read"

find "$export_dir" -name case.json -type f | LC_ALL=C sort > "$list"
while IFS= read -r manifest; do
    dir=${manifest%/*}
    field "$manifest" case; name=$value
    if [ -z "$name" ]; then
        echo "ERROR        $manifest: no case name"
        errors=$((errors + 1))
        continue
    fi
    # shellcheck disable=SC2254 # GLOB is a pattern
    case $name in $pattern) ;; *) continue ;; esac
    line "$manifest" issues; issues_json=$value
    if [ -n "$issue" ]; then
        case $issues_json in *"\"$issue\""*) ;; *) continue ;; esac
    fi
    selected=$((selected + 1))
    line "$manifest" format; format=$value
    field "$manifest" status; status=$value
    field "$manifest" test; test=$value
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
            line "$manifest" reasons
            echo "UNSUPPORTED  $name: $value"
            line "$manifest" removableOptions; removable=$value
            line "$manifest" retainedOptions; retained=$value
            line "$manifest" eligibleAfterOptionRemoval; eligible=$value
            if [ -n "$removable" ] || [ -n "$retained" ]; then
                echo "    migration: removable=${removable:-[]} retained=${retained:-[]} eligible=${eligible:-false}"
                if [ "$eligible" = "true" ]; then
                    migratable=$((migratable + 1))
                fi
            elif [ $diagnose = 1 ]; then
                echo "    migration: not validated (export with -PgreenlightLintExportValidateOptions=true)"
            fi
            unsupported=$((unsupported + 1))
            continue
            ;;
        *)
            echo "ERROR        $name: unknown status '$status'"
            errors=$((errors + 1))
            continue
            ;;
    esac

    # ---- The case must be whole, and lint's report must be the manifest's ------------------
    problem=""
    field "$manifest" root; root_rel=$value
    field "$manifest" report; report_rel=$value
    line "$manifest" findings; findings_json=$value
    value_between "$manifest" '  "files": ' ''; files_json=$value
    if [ -z "$root_rel" ] || [ -z "$report_rel" ]; then
        problem="the manifest names no root or no report (root '$root_rel', report '$report_rel')"
    fi
    for rel in "$root_rel" "$report_rel"; do
        case "/$rel/" in
            //) ;;
            *//*|*/../*|*/./*) [ -n "$problem" ] || problem="$rel: not a path inside the case" ;;
        esac
    done
    if [ -z "$problem" ]; then
        case $root_rel in
            tree/?*) ;;
            *) problem="root $root_rel: not a module directory under tree/" ;;
        esac
    fi
    [ -n "$problem" ] || [ -d "$dir/$root_rel" ] || problem="root $root_rel: no such directory in the case"
    [ -n "$problem" ] || [ -f "$dir/$report_rel" ] || problem="report $report_rel: no such file in the case"
    if [ -z "$problem" ] && { [ -z "$issues_json" ] || [ -z "$findings_json" ] || [ -z "$files_json" ]; }; then
        problem="the manifest lacks issues, findings or files"
    fi
    analysable=0
    if [ -z "$problem" ]; then
        prefix=${root_rel#tree/}/
        strings "$files_json" > "$out"
        while IFS= read -r f; do
            case "/$f/" in
                *//*|*/../*|*/./*|*:*) problem="the manifest lists $f, which escapes tree/"; break ;;
            esac
            [ -f "$dir/tree/$f" ] || { problem="the manifest lists $f, which is not under tree/"; break; }
            case $f in
                "$prefix"*.kt|"$prefix"*.kts|"$prefix"*.xml) analysable=$((analysable + 1)) ;;
            esac
        done < "$out"
        [ -n "$problem" ] || [ $analysable -gt 0 ] || problem="no file of the manifest under $root_rel is one greenlight analyses (.kt, .kts, .xml)"
    fi
    if [ -z "$problem" ]; then
        report_locations "$dir/$report_rel" > "$out"
        while IFS= read -r loc; do
            case "/$loc/" in
                //|*//*|*/../*|*/./*|*:*) problem="$report_rel references $loc, which escapes $root_rel"; break ;;
            esac
            [ -f "$dir/$root_rel/$loc" ] || { problem="$report_rel references $loc, which is not under $root_rel"; break; }
        done < "$out"
    fi
    if [ -z "$problem" ]; then
        counts "$findings_json" > "$out"
        expected_counts=$(cat "$out")
        actual_counts=$(report_counts "$dir/$report_rel")
        case $expected_counts$actual_counts in
            *'!'*)
                marker=$(printf '%s\n%s\n' "$expected_counts" "$actual_counts" | grep '^!' | sed 1q)
                case $marker in
                    '!truncated') problem="$report_rel is truncated or not a lint report (it does not begin and end as an <issues> document)" ;;
                    '!no-id') problem="$report_rel has an <issue> without an id" ;;
                    *) problem="the manifest's findings are not readable: ${marker#!bad }" ;;
                esac ;;
        esac
        if [ -z "$problem" ] && [ "$expected_counts" != "$actual_counts" ]; then
            problem="$report_rel has [$(echo "$actual_counts" | tr '\n' ',' | sed 's/,$//')] issues, the manifest says [$(echo "$expected_counts" | tr '\n' ',' | sed 's/,$//')]"
        fi
        if [ -z "$problem" ]; then
            if [ "$status" = clean ] && [ -n "$expected_counts" ]; then
                problem="a clean case with findings"
            elif [ "$status" = findings ] && [ -z "$expected_counts" ]; then
                problem="a findings case with none"
            fi
        fi
    fi
    if [ -n "$problem" ]; then
        echo "ERROR        $name: $problem"
        errors=$((errors + 1))
        continue
    fi
    root=$dir/$root_rel
    report=$dir/$report_rel

    # ---- What the case checks, and whether the port has it ------------------------------------
    if [ -n "$issue" ]; then
        ids=$issue
    else
        ids=$( { strings "$issues_json"; echo "$expected_counts" | awk 'NF { print $1 }'; } | LC_ALL=C sort -u)
    fi
    if [ -z "$ids" ]; then
        echo "ERROR        $name: the manifest lists no issue id: nothing to verify"
        errors=$((errors + 1))
        continue
    fi
    missing=$(printf '%s\n' "$ids" | LC_ALL=C comm -23 - "$ported")
    if [ -n "$missing" ]; then
        missing=$(printf '%s' "$missing" | tr '\n' ' ')
        echo "NOT-PORTED   $name: the port has no rule for: $missing"
        notported=$((notported + 1))
        continue
    fi
    only="" separator="" nids=0
    while IFS= read -r id; do
        only=$only$separator$id
        separator=,
        nids=$((nids + 1))
    done <<EOF
$ids
EOF
    # The count of findings the manifest says for these ids.
    want=$(echo "$expected_counts" | awk -v ids="$only" 'BEGIN { n = split(ids, a, ","); for (i = 1; i <= n; i++) w[a[i]] = 1 } ($1 in w) { s += $2 } END { print s + 0 }')

    # ---- greenlight analysed the tree, with those rules on --------------------------------
    gl check "$root" --only "$only" --stats > /dev/null 2> "$err"
    st=$?
    stats=$(sed -En 's/^greenlight: ([0-9]+) Kotlin \+ ([0-9]+) XML \+ ([0-9]+) Gradle files.*; ([0-9]+) rules on;.*/\1 \2 \3 \4/p' "$err" | sed 1q)
    if [ "$st" -gt 1 ] || [ -z "$stats" ]; then
        echo "ERROR        $name: greenlight check exited $st, and printed no file count (--stats)"
        errors=$((errors + 1))
        sed 's/^/    /' "$err"
        continue
    fi
    # shellcheck disable=SC2086 # four numbers
    set -- $stats
    if [ $(($1 + $2 + $3)) -lt $analysable ]; then
        echo "ERROR        $name: greenlight analysed $(($1 + $2 + $3)) files of $root_rel, the manifest lists $analysable: a wrong root?"
        errors=$((errors + 1))
        continue
    fi
    if [ "$4" -lt "$nids" ]; then
        echo "ERROR        $name: only $4 of the $nids rules ($only) are on in greenlight"
        errors=$((errors + 1))
        continue
    fi

    # ---- parity --json is the verdict --------------------------------------------------------
    gl parity "$root" --custom --only "$only" --lint-report "$report" --json > "$out" 2> "$err"
    st=$?
    if [ "$st" -gt 1 ]; then
        echo "ERROR        $name: greenlight exited $st"
        errors=$((errors + 1))
        sed 's/^/    /' "$err" "$out"
        continue
    fi
    summary=$(sed -En 's/^  "summary": \{"rules_compared": ([0-9]+), "rules_exact": ([0-9]+), "matched": ([0-9]+), "missed": ([0-9]+), "extra": ([0-9]+), "reproduced_pct": [0-9.]+\},?$/\1 \2 \3 \4 \5/p' "$out")
    if [ -z "$summary" ]; then
        echo "ERROR        $name: parity --json printed no summary this script can read"
        errors=$((errors + 1))
        sed 's/^/    /' "$err" "$out"
        continue
    fi
    # shellcheck disable=SC2086 # five numbers
    set -- $summary
    rules_compared=$1 rules_exact=$2 matched=$3 missed=$4 extra=$5
    why=""
    [ "$st" = 0 ] || why="$why; parity exited $st"
    [ "$missed" = 0 ] || why="$why; $missed missed"
    [ "$extra" = 0 ] || why="$why; $extra extra"
    [ "$matched" = "$want" ] || why="$why; matched $matched findings, the manifest says $want"
    if [ -z "$why" ] && [ "$rules_exact" != "$rules_compared" ]; then
        why="; $((rules_compared - rules_exact)) of $rules_compared rules differ in column, message or severity"
    fi
    # Each id the manifest has findings for was compared, implemented, exact, with all of them.
    rows=$(sed -En 's/^ *\{"rule":"([^"]+)","implemented":(true|false),"exact":(true|false),"status":"[a-z_]+","both":([0-9]+),"missed":([0-9]+),"extra":([0-9]+),.*/\1 \2 \3 \4/p' "$out")
    while IFS= read -r id; do
        [ -z "$why" ] || break
        n=$(echo "$expected_counts" | awk -v id="$id" '$1 == id { print $2 }')
        [ -n "$n" ] || continue
        row=$(echo "$rows" | awk -v id="$id" '$1 == id')
        case $row in
            "$id true true $n") ;;
            "") why="$why; $id: not in parity's table" ;;
            *) why="$why; $id: parity says '${row#"$id "}', the manifest has $n findings" ;;
        esac
    done <<EOF
$ids
EOF
    if [ -z "$why" ]; then
        echo "PASS         $name ($status)"
        passed=$((passed + 1))
        if [ $verbose = 1 ]; then
            gl parity "$root" --custom --only "$only" --lint-report "$report" --examples 2>&1 | sed 's/^/    /'
        fi
    else
        echo "FAIL         $name ($status):${why#;}"
        failed=$((failed + 1))
        gl parity "$root" --custom --only "$only" --lint-report "$report" --examples 2>&1 | sed 's/^/    /'
    fi
done < "$list"

compared=$((passed + failed))
echo "$selected cases${issue:+ for $issue}: $compared compared, $passed passed, $failed failed, $unsupported unsupported, $unverified unverified, $notported not ported, $errors errors"
if [ $diagnose = 1 ] || [ $migratable -gt 0 ]; then
    echo "migration: $migratable unsupported case(s) eligible for comparison after removing validated options"
fi
[ $errors -eq 0 ] || exit 2
if [ $compared -eq 0 ]; then
    echo "parity-cases.sh: no case compared${issue:+ for $issue}: nothing is verified" >&2
    exit 1
fi
[ $failed -eq 0 ] && [ $unverified -eq 0 ] && [ $notported -eq 0 ] && { [ $strict = 0 ] || [ $unsupported -eq 0 ]; } && exit 0
exit 1
