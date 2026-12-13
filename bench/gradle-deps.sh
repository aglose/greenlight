#!/bin/bash
# bench/gradle-deps.sh [CORPUS] — issue #192, stage 2: what does the dependency-declaration callback
# (`check_dsl_property_assignment`, docs/CUSTOM-RULES.md section 5) cost?
#
#   BASE_BIN=/path/to/greenlight-of-origin/claude/191-plugin-phases bench/gradle-deps.sh ~/scratch/element-x-android
#   RUNS=21 WARMUP=2 bench/gradle-deps.sh PROJECT      # the defaults
#
# Cases, run round-robin (each round runs every case once, starting from a different one, so that
# drift of the machine does not favour one side), `--no-cache --stale-model drop`:
#   control-base     no plugin, the greenlight of BASE_BIN (origin/claude/191-plugin-phases, the branch
#                    this one is stacked on): the default path before the callback. Only if BASE_BIN is set.
#   control          no plugin, this branch: the default path must not regress against control-base
#   native-off       a greenlight with the ported rules linked in (examples/ported_greenlight), the
#                    Gradle rule off (`--only NoTabs`)
#   native-on        the same, `--only SampleOnlyDependency`: the same check linked into the binary
#   plugin-off       greenlight + the example plugin (the same ports as a shared library), rule off
#   plugin-on        the same, `--only SampleOnlyDependency`
#   mixed-off        greenlight + examples/phases_mixed (XML, Kotlin, typed, project and Gradle rules in one
#                    plugin, hook counters), every rule off
#   mixed-gradle     the same, `--only PhasesGradleCoordinate` (the Gradle rule alone)
# Per case: median and min wall time, median peak RSS and CPU time over RUNS timed runs after WARMUP
# rounds. Then one untimed run per case: findings, `--stats` (the file counts: the same files are
# read and parsed whatever the case) and, for the plugins, GREENLIGHT_PHASE_COUNTS=1 (how often each
# exported hook was entered and handed what). Results: bench/results/gradle-deps-<timestamp>/.
# Timing uses /usr/bin/time (-l on macOS, -v on Linux).
set -u
here="$(cd "$(dirname "$0")/.." && pwd)"
corpus="${1:-${CORPUS:-}}"
[ -d "$corpus" ] || { echo "usage: $0 PROJECT_DIR" >&2; exit 2; }
corpus="$(cd "$corpus" && pwd)"
RUNS="${RUNS:-21}"; WARMUP="${WARMUP:-2}"
ext=so; [ "$(uname)" = Darwin ] && ext=dylib
out="$here/bench/results/gradle-deps-$(date +%Y%m%d-%H%M%S)"; mkdir -p "$out/findings"
if [ -z "${SKIP_BUILD:-}" ]; then
  (cd "$here" && cargo build --release --locked --bin greenlight --examples 2>&1 | tail -1) || exit 1
fi
G="$here/target/release/greenlight"; E="$here/target/release/examples"
NATIVE="$E/ported_greenlight"
OFF=NoTabs; ON=SampleOnlyDependency; MIXED_ON=PhasesGradleCoordinate
# name | binary | plugin | --only
CASES=()
[ -n "${BASE_BIN:-}" ] && CASES+=("control-base|$BASE_BIN||$OFF")
CASES+=(
  "control|$G||$OFF"
  "native-off|$NATIVE||$OFF"
  "native-on|$NATIVE||$ON"
  "plugin-off|$G|$E/libexample_plugin.$ext|$OFF"
  "plugin-on|$G|$E/libexample_plugin.$ext|$ON"
  "mixed-off|$G|$E/libphases_mixed.$ext|$OFF"
  "mixed-gradle|$G|$E/libphases_mixed.$ext|$MIXED_ON"
)
n=${#CASES[@]}
setargs() { # plugin only -> ARGS, the arguments after the binary (bash 3.2 on macOS: no mapfile)
  ARGS=(check "$corpus" --quiet --no-cache --stale-model drop --only "$2")
  [ -n "$1" ] && ARGS+=(--plugin "$1")
}
timed() { # binary plugin only -> "wall maxrss_bytes cpu" on one line
  local bin="$1" t; t="$(mktemp)"
  setargs "$2" "$3"
  if [ "$(uname)" = Darwin ]; then
    /usr/bin/time -l -o "$t" "$bin" "${ARGS[@]}" >/dev/null 2>&1
    awk '/ real /{w=$1; c=$3+$5} /maximum resident/{r=$1} END{print w, r, c}' "$t"
  else
    /usr/bin/time -v -o "$t" "$bin" "${ARGS[@]}" >/dev/null 2>&1
    awk -F': ' '/Elapsed/{n=split($2,a,":"); w=(n==3)?a[1]*3600+a[2]*60+a[3]:a[1]*60+a[2]} /Maximum resident/{r=$2*1024} /User time/{c+=$2} /System time/{c+=$2} END{print w, r, c}' "$t"
  fi
  rm -f "$t"
}
LOAD_START="$(uptime | sed 's/.*load averages*: //')"
{
  echo "corpus: $corpus"; echo "date: $(date)"; echo "machine: $(uname -sm) $(sysctl -n machdep.cpu.brand_string 2>/dev/null)"
  echo "load at start: $LOAD_START"; echo "greenlight: $("$G" --version 2>&1 | head -1)  runs=$RUNS warmup=$WARMUP"
  [ -n "${BASE_BIN:-}" ] && echo "base: $("$BASE_BIN" --version 2>&1 | head -1) ($BASE_BIN)"
  echo "kotlin files: $(find "$corpus" -name '*.kt' -not -path '*/build/*' | wc -l | tr -d ' ')  build scripts: $(find "$corpus" -name 'build.gradle.kts' -not -path '*/build/*' | wc -l | tr -d ' ')"
} | tee "$out/summary.txt"
raw="$out/raw.tsv"; : >"$raw"
for ((round = 0; round < WARMUP + RUNS; round++)); do
  for ((j = 0; j < n; j++)); do
    IFS='|' read -r name bin plugin only <<<"${CASES[$(((j + round) % n))]}"
    res="$(timed "$bin" "$plugin" "$only")"
    [ "$round" -ge "$WARMUP" ] && printf '%s\t%s\t%s\n' "$name" "$round" "${res// /$'\t'}" >>"$raw"
  done
  echo "round $round done, load $(uptime | sed 's/.*load averages*: //')" | tee -a "$out/rounds.log" >&2
done
# one untimed run per case: findings, statistics, hook counts
for c in "${CASES[@]}"; do
  IFS='|' read -r name bin plugin only <<<"$c"
  setargs "$plugin" "$only"
  GREENLIGHT_PHASE_COUNTS=1 "$bin" "${ARGS[@]}" --stats 2>"$out/findings/$name.err" | sort >"$out/findings/$name.txt"
  grep '^PHASES ' "$out/findings/$name.err" | sed "s/^/$name: /" >>"$out/counts.txt"
  grep -E '^greenlight: [0-9]+ Kotlin' "$out/findings/$name.err" | sed -e "s/^greenlight: /$name: /" -e 's/ in [0-9.]* ms (setup [0-9.]* ms)//' >>"$out/files.txt"
done
med() { awk '{a[NR]=$1} END{print (NR%2)?a[(NR+1)/2]:(a[NR/2]+a[NR/2+1])/2}'; }
{
  echo; printf '%-14s %10s %10s %12s %10s %s\n' case wall_med_s wall_min_s rss_med_MB cpu_med_s findings
  for c in "${CASES[@]}"; do
    IFS='|' read -r name _ <<<"$c"
    w=$(awk -F'\t' -v n="$name" '$1==n{print $3}' "$raw" | sort -n)
    r=$(awk -F'\t' -v n="$name" '$1==n{print $4}' "$raw" | sort -n)
    cp=$(awk -F'\t' -v n="$name" '$1==n{print $5}' "$raw" | sort -n)
    printf '%-14s %10.2f %10.2f %12.1f %10.2f %s\n' "$name" "$(med <<<"$w")" "$(head -1 <<<"$w")" "$(awk -v x="$(med <<<"$r")" 'BEGIN{print x/1048576}')" "$(med <<<"$cp")" "$(wc -l <"$out/findings/$name.txt" | tr -d ' ')"
  done
  for ctl in control-base control native-off native-on plugin-off plugin-on; do
    awk -F'\t' -v n="$ctl" '$1==n{print $3}' "$raw" | sort -n | awk -v n="$ctl" '{a[NR]=$1} END{if(NR) printf "spread of %-12s wall s: min %.2f p25 %.2f med %.2f p75 %.2f max %.2f (IQR %.1f%% of median)\n", n, a[1], a[int((NR+3)/4)], a[int((NR+1)/2)], a[int(3*NR/4+0.5)], a[NR], 100*(a[int(3*NR/4+0.5)]-a[int((NR+3)/4)])/a[int((NR+1)/2)]}'
  done
  echo; echo "load at start/end: $LOAD_START / $(uptime | sed 's/.*load averages*: //')"
  echo; echo "files read and checked (--stats), by case:"; sed 's/^/  /' "$out/files.txt"
  echo; echo "hook counts (one run per case; the plugins that count):"; sed 's/^/  /' "$out/counts.txt"
} | tee -a "$out/summary.txt"
echo "results in $out"
