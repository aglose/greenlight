#!/usr/bin/env bash
# Reproducible parity & performance scorecard runner (`P1.3a`).
#
# Measures `greenlight parity` precision, recall, wall time, and peak RSS against
# upstream detekt, ktlint, and/or Android lint XML reports on any target project.
#
# Usage:
#   tools/ci/scorecard.sh --repo DIR --name LABEL \
#     [--target SUBDIR] [--bin PATH] \
#     [--detekt-report GLOB] [--ktlint-report GLOB] [--lint-report GLOB] \
#     [--classpath FILE] [--no-types] [--detekt-type-resolution off|auto|full] \
#     [--json OUT.json]
set -euo pipefail

REPO=""
TARGET=""
NAME=""
BIN="${GREENLIGHT_BIN:-target/release/greenlight}"
DETEKT_REPORTS=()
KTLINT_REPORTS=()
LINT_REPORTS=()
EXTRA_ARGS=()
JSON_OUT=""

while [ $# -gt 0 ]; do
  case "$1" in
    --repo) REPO=$2; shift 2 ;;
    --target) TARGET=$2; shift 2 ;;
    --name) NAME=$2; shift 2 ;;
    --bin) BIN=$2; shift 2 ;;
    --detekt-report) DETEKT_REPORTS+=("$2"); shift 2 ;;
    --ktlint-report) KTLINT_REPORTS+=("$2"); shift 2 ;;
    --lint-report) LINT_REPORTS+=("$2"); shift 2 ;;
    --json) JSON_OUT=$2; shift 2 ;;
    --classpath|--detekt-type-resolution|--detekt-config|--lint-config|--config|--only)
      EXTRA_ARGS+=("$1" "$2"); shift 2 ;;
    --no-types|--all-rules|--ktlint|--require-model)
      EXTRA_ARGS+=("$1"); shift ;;
    -h|--help)
      sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//'
      exit 0 ;;
    *) echo "scorecard.sh: unknown option: $1" >&2; exit 2 ;;
  esac
done

[ -n "$REPO" ] || { echo "scorecard.sh: --repo DIR is required" >&2; exit 2; }
[ -n "$NAME" ] || NAME=$(basename "$REPO")
[ -x "$BIN" ] || { echo "scorecard.sh: binary not found or not executable: $BIN" >&2; exit 2; }

measure_tool() {
  local tool=$1
  shift
  local flag=$1
  shift
  local reports=("$@")
  [ ${#reports[@]} -gt 0 ] || return 0

  local cmd=("$BIN" parity)
  if [ -n "$TARGET" ]; then
    cmd+=("$REPO/$TARGET" --root "$REPO")
  else
    cmd+=("$REPO")
  fi
  cmd+=(--json)
  for r in "${reports[@]}"; do
    cmd+=("$flag" "$r")
  done
  if [ ${#EXTRA_ARGS[@]} -gt 0 ]; then
    cmd+=("${EXTRA_ARGS[@]}")
  fi

  for r in "${reports[@]}"; do
    # Verify non-glob report paths exist up front so missing reports fail loudly instead of 0/0/0.
    if [[ "$r" != *"*"* && "$r" != *"?"* && ! -e "$r" ]]; then
      echo "scorecard.sh: report not found: $r" >&2
      return 2
    fi
  done

  local tmp_out tmp_time
  tmp_out=$(mktemp)
  tmp_time=$(mktemp)

  local t0 t1 wall_ms rss_kb=0 rc=0
  t0=$(python3 -c 'import time; print(int(time.perf_counter()*1000))')
  if [ "$(uname -s)" = "Darwin" ]; then
    set +e
    /usr/bin/time -l "${cmd[@]}" >"$tmp_out" 2>"$tmp_time"
    rc=$?
    set -e
    rss_kb=$(awk '/maximum resident set size/ { printf "%d", $1 / 1024 }' "$tmp_time" 2>/dev/null || echo 0)
  else
    set +e
    /usr/bin/time -v "${cmd[@]}" >"$tmp_out" 2>"$tmp_time"
    rc=$?
    set -e
    rss_kb=$(awk -F: '/Maximum resident set size/ { gsub(/ /, "", $2); print $2 }' "$tmp_time" 2>/dev/null || echo 0)
  fi
  t1=$(python3 -c 'import time; print(int(time.perf_counter()*1000))')
  wall_ms=$((t1 - t0))

  # `greenlight parity` exits 0 (exact parity) or 1 (parity diff); exit >= 2 is a fatal error.
  if [ "$rc" -ge 2 ]; then
    echo "scorecard.sh: greenlight parity ($tool) failed with exit code $rc:" >&2
    cat "$tmp_time" >&2
    rm -f "$tmp_out" "$tmp_time"
    return "$rc"
  fi

  python3 - "$NAME" "$tool" "$wall_ms" "$rss_kb" "$tmp_out" <<'PY'
import json, sys

name, tool, wall_ms, rss_kb, path = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), sys.argv[5]
raw = open(path, "r", encoding="utf-8", errors="replace").read().strip()
if not raw.startswith("{"):
    sys.stderr.write(f"scorecard.sh: parity ({tool}) did not produce JSON output\n")
    sys.exit(2)
data = json.loads(raw)
s = data.get("summary", data)
if "matched" not in s and "both" not in s:
    sys.stderr.write(f"scorecard.sh: parity ({tool}) JSON missing summary counts\n")
    sys.exit(2)
matched = int(s.get("matched", s.get("both", 0)))
missed = int(s.get("missed", 0))
extra = int(s.get("extra", 0))
total_up = matched + missed
total_gl = matched + extra
recall = (matched * 100.0 / total_up) if total_up else 100.0
precision = (matched * 100.0 / total_gl) if total_gl else 100.0
rss_mb = rss_kb / 1024.0
row = {
    "repo": name,
    "tool": tool,
    "matched": matched,
    "missed": missed,
    "extra": extra,
    "precision_pct": round(precision, 2),
    "recall_pct": round(recall, 2),
    "wall_ms": wall_ms,
    "peak_rss_mb": round(rss_mb, 1),
}
print(f"| {name} | {tool} | {matched} | {missed} | {extra} | {precision:.2f}% | {recall:.2f}% | {wall_ms} ms | {rss_mb:.1f} MB |")
print("JSON:" + json.dumps(row), file=sys.stderr)
PY
  local py_rc=$?
  rm -f "$tmp_out" "$tmp_time"
  return "$py_rc"
}

echo "| Project | Tool | Matched | Missed | Extra | Precision | Recall | Wall | Peak RSS |"
echo "|---|---|---:|---:|---:|---:|---:|---:|---:|"

rows_json="[]"
capture() {
  local err_tmp
  err_tmp=$(mktemp)
  measure_tool "$@" 2>"$err_tmp"
  local jline
  jline=$(grep '^JSON:' "$err_tmp" | sed 's/^JSON://' || true)
  rm -f "$err_tmp"
  if [ -n "$jline" ]; then
    rows_json=$(python3 -c 'import json, sys; a=json.loads(sys.argv[1]); a.append(json.loads(sys.argv[2])); print(json.dumps(a))' "$rows_json" "$jline")
  fi
}

[ ${#DETEKT_REPORTS[@]} -gt 0 ] && capture detekt --detekt-report "${DETEKT_REPORTS[@]}"
[ ${#KTLINT_REPORTS[@]} -gt 0 ] && capture ktlint --ktlint-report "${KTLINT_REPORTS[@]}"
[ ${#LINT_REPORTS[@]} -gt 0 ] && capture lint --lint-report "${LINT_REPORTS[@]}"

if [ -n "$JSON_OUT" ]; then
  printf '%s\n' "$rows_json" > "$JSON_OUT"
fi
