#!/bin/bash
# bench/plugin-phases.sh [CORPUS] — issue #191, stage 1: what does a plugin that bundles XML, Kotlin
# syntax, typed and project-wide rules cost when only some of them are on, against a plugin that
# carries only those?
#
#   bench/plugin-phases.sh ~/scratch/element-x-android          # RUNS=11 WARMUP=2 by default
#   RUNS=21 bench/plugin-phases.sh PROJECT
#
# Builds the release binary and the five `examples/phases_*.rs` plugins, then runs every case
# round-robin (each round runs all cases once, starting from a different one) so that drift of the
# machine does not favour one side. Per case: median and min wall time and median peak RSS over RUNS
# timed runs after WARMUP rounds. Then one untimed run per case with GREENLIGHT_PHASE_COUNTS=1: how
# often each exported plugin hook was entered and how much it was handed (stderr of the plugin), and
# the findings, which must be identical between a mixed case and the matching dedicated one.
#
# A rule is turned on the way a user would from the command line: `--only ID[,ID]` (every other rule,
# the plugin's others included, is off). `--only NoTabs`, a built-in that finds nothing, stands for
# "every plugin rule off". `--stale-model drop`: the project's `.greenlight/model` may be older than
# its build files; library types are then unknown and the typed rule asks about a project-local
# function. Results: bench/results/plugin-phases-<timestamp>/ (summary.txt, raw.tsv, counts, findings).
# Before/after on one build: every case with a plugin also runs as `legacy-NAME` with
# GREENLIGHT_PHASES_LEGACY=1 (the host behaves as before per-rule phases). "Default path did not
# regress": set MAIN_BIN to a greenlight built from origin/main (separate target dir) and the case
# `control-main` runs that binary beside `control`; set BASE_BIN likewise for the merge base.
# Timing uses /usr/bin/time (-l on macOS, -v on Linux).
set -u
here="$(cd "$(dirname "$0")/.." && pwd)"
corpus="${1:-${CORPUS:-}}"
[ -d "$corpus" ] || { echo "usage: $0 PROJECT_DIR" >&2; exit 2; }
corpus="$(cd "$corpus" && pwd)"
RUNS="${RUNS:-11}"; WARMUP="${WARMUP:-2}"
ext=so; [ "$(uname)" = Darwin ] && ext=dylib
out="$here/bench/results/plugin-phases-$(date +%Y%m%d-%H%M%S)"; mkdir -p "$out/findings"
if [ -z "${SKIP_BUILD:-}" ]; then
  (cd "$here" && cargo build --release --locked --bin greenlight --examples 2>&1 | tail -1) || exit 1
fi
G="$here/target/release/greenlight"; P="$here/target/release/examples/libphases_"
X=PhasesXmlColor K=PhasesKotlinPrintln T=PhasesTypedLambdaError J=PhasesProjectDupe
OFF=NoTabs
ALL="$X,$K,$T,$J"
# name | plugin families (m = mixed, x k t j = dedicated) | --only
CASES=(
  "control||$OFF"
  "mixed-off|m|$OFF"
  "mixed-xml|m|$X"      "dedicated-xml|x|$X"
  "mixed-kotlin|m|$K"   "dedicated-kotlin|k|$K"
  "mixed-typed|m|$T"    "dedicated-typed|t|$T"
  "mixed-project|m|$J"  "dedicated-project|j|$J"
  "mixed-all|m|$ALL"    "dedicated-all|xktj|$ALL"
)
# legacy variants (same build, GREENLIGHT_PHASES_LEGACY=1) of every case that has a plugin
for c in "${CASES[@]}"; do
  IFS='|' read -r name fams only <<<"$c"
  [ -n "$fams" ] && CASES+=("legacy-$name|$fams|$only")
done
[ -n "${MAIN_BIN:-}" ] && CASES+=("control-main||$OFF")
[ -n "${BASE_BIN:-}" ] && CASES+=("control-base||$OFF")
gbin() { # case name -> the greenlight binary that runs it
  case "$1" in control-main) echo "$MAIN_BIN" ;; control-base) echo "$BASE_BIN" ;; *) echo "$G" ;; esac
}
genv() { case "$1" in legacy-*) echo GREENLIGHT_PHASES_LEGACY=1 ;; *) echo GREENLIGHT_NOOP=1 ;; esac; }
plugin_args() { # families -> --plugin flags
  local f="$1" i
  for ((i = 0; i < ${#f}; i++)); do
    case "${f:i:1}" in
      m) printf -- '--plugin %smixed.%s ' "$P" "$ext" ;;
      x) printf -- '--plugin %sxml.%s ' "$P" "$ext" ;;
      k) printf -- '--plugin %skotlin.%s ' "$P" "$ext" ;;
      t) printf -- '--plugin %styped.%s ' "$P" "$ext" ;;
      j) printf -- '--plugin %sproject.%s ' "$P" "$ext" ;;
    esac
  done
}
run() { # name fams only -> stdout: findings; stderr: findings/NAME.err
  # shellcheck disable=SC2046
  env "$(genv "$1")" "$(gbin "$1")" check "$corpus" --quiet --no-cache --stale-model drop --only "$3" $(plugin_args "$2") 2>"$out/findings/$1.err"
}
timed() { # name fams only -> "wall maxrss_bytes" on one line
  local t; t="$(mktemp)"
  if [ "$(uname)" = Darwin ]; then
    # shellcheck disable=SC2046
    /usr/bin/time -l -o "$t" env "$(genv "$1")" "$(gbin "$1")" check "$corpus" --quiet --no-cache --stale-model drop --only "$3" $(plugin_args "$2") >/dev/null 2>&1
    awk '/ real /{w=$1; c=$3+$5} /maximum resident/{r=$1} END{print w, r, c}' "$t"
  else
    # shellcheck disable=SC2046
    /usr/bin/time -v -o "$t" env "$(genv "$1")" "$(gbin "$1")" check "$corpus" --quiet --no-cache --stale-model drop --only "$3" $(plugin_args "$2") >/dev/null 2>&1
    awk -F': ' '/Elapsed/{n=split($2,a,":"); w=(n==3)?a[1]*3600+a[2]*60+a[3]:a[1]*60+a[2]} /Maximum resident/{r=$2*1024} /User time/{c+=$2} /System time/{c+=$2} END{print w, r, c}' "$t"
  fi
  rm -f "$t"
}
LOAD_START="$(uptime | sed 's/.*load averages*: //')"
n=${#CASES[@]}
{
  echo "corpus: $corpus"; echo "date: $(date)"; echo "machine: $(uname -sm) $(sysctl -n machdep.cpu.brand_string 2>/dev/null)"
  echo "load at start: ${LOAD_START:-$(uptime | sed 's/.*load averages*: //')}"; echo "greenlight: $("$G" --version 2>&1 | head -1)  runs=$RUNS warmup=$WARMUP"
  echo "kotlin files: $(find "$corpus" -name '*.kt' -not -path '*/build/*' | wc -l | tr -d ' ')  xml files: $(find "$corpus" -name '*.xml' -not -path '*/build/*' | wc -l | tr -d ' ')"
} | tee "$out/summary.txt"
raw="$out/raw.tsv"; : >"$raw"
for ((round = 0; round < WARMUP + RUNS; round++)); do
  for ((j = 0; j < n; j++)); do
    c="${CASES[$(((j + round) % n))]}"; IFS='|' read -r name fams only <<<"$c"
    res="$(timed "$name" "$fams" "$only")"
    [ "$round" -ge "$WARMUP" ] && printf '%s\t%s\t%s\n' "$name" "$round" "${res// /$'\t'}" >>"$raw"
  done
  echo "round $round done, load $(uptime | sed 's/.*load averages*: //')" | tee -a "$out/rounds.log" >&2
done
# one untimed run per case: findings and hook counts
for c in "${CASES[@]}"; do
  IFS='|' read -r name fams only <<<"$c"
  GREENLIGHT_PHASE_COUNTS=1 run "$name" "$fams" "$only" | sort >"$out/findings/$name.txt"
  grep '^PHASES ' "$out/findings/$name.err" | sed "s/^/$name: /" >>"$out/counts.txt"
  grep -v '^PHASES ' "$out/findings/$name.err" >"$out/findings/$name.warnings"
done
{
  echo; printf '%-18s %10s %10s %12s %10s %s\n' case wall_med_s wall_min_s rss_med_MB cpu_med_s findings
  for c in "${CASES[@]}"; do
    IFS='|' read -r name _ _ <<<"$c"
    w=$(awk -F'\t' -v n="$name" '$1==n{print $3}' "$raw" | sort -n)
    r=$(awk -F'\t' -v n="$name" '$1==n{print $4}' "$raw" | sort -n)
    cp=$(awk -F'\t' -v n="$name" '$1==n{print $5}' "$raw" | sort -n)
    med() { awk '{a[NR]=$1} END{print (NR%2)?a[(NR+1)/2]:(a[NR/2]+a[NR/2+1])/2}'; }
    printf '%-18s %10.2f %10.2f %12.1f %10.2f %s\n' "$name" "$(med <<<"$w")" "$(head -1 <<<"$w")" "$(awk -v x="$(med <<<"$r")" 'BEGIN{print x/1048576}')" "$(med <<<"$cp")" "$(wc -l <"$out/findings/$name.txt" | tr -d ' ')"
  done
  for ctl in control control-main control-base; do
    awk -F'\t' -v n="$ctl" '$1==n{print $3}' "$raw" | sort -n | awk -v n="$ctl" '{a[NR]=$1} END{if(NR) printf "spread of %s wall s: min %.2f p25 %.2f med %.2f p75 %.2f max %.2f (IQR %.1f%% of median)\n", n, a[1], a[int((NR+3)/4)], a[int((NR+1)/2)], a[int(3*NR/4+0.5)], a[NR], 100*(a[int(3*NR/4+0.5)]-a[int((NR+3)/4)])/a[int((NR+1)/2)]}'
  done
  echo; echo "load at start/end: ${LOAD_START:-?} / $(uptime | sed 's/.*load averages*: //')"
  echo; echo "findings (stdout) identical, before (legacy) vs after, same case:"
  for c in "${CASES[@]}"; do IFS='|' read -r name _ _ <<<"$c"
    case "$name" in legacy-*) cmp -s "$out/findings/$name.txt" "$out/findings/${name#legacy-}.txt" && echo "  ${name#legacy-}: identical ($(wc -l <"$out/findings/$name.txt" | tr -d ' '))" || echo "  ${name#legacy-}: DIFFER" ;; esac
  done
  echo; echo "findings (stdout) identical, mixed vs dedicated:"
  for f in xml kotlin typed project all; do
    cmp -s "$out/findings/mixed-$f.txt" "$out/findings/dedicated-$f.txt" && echo "  $f: identical ($(wc -l <"$out/findings/mixed-$f.txt" | tr -d ' ') findings)" || echo "  $f: DIFFER"
  done
  echo; echo "stderr warnings (lines), by case:"
  for c in "${CASES[@]}"; do IFS='|' read -r name _ _ <<<"$c"; echo "  $name: $(wc -l <"$out/findings/$name.warnings" | tr -d ' ')"; done
  echo; echo "hook counts (one run per case):"; sed 's/^/  /' "$out/counts.txt"
} | tee -a "$out/summary.txt"
echo "results in $out"
