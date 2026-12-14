#!/bin/bash
# bench/paired.sh RESULTS_DIR [BASELINE_CASE] — per case, the median over rounds of wall(case)/wall(baseline)
# of the same round (COL=5 for user+sys CPU instead of wall) (the cases of a round run seconds apart, so drift of the machine cancels), and the
# 25th..75th percentile of that ratio. Default baseline: control. Reads RESULTS_DIR/raw.tsv.
set -u
dir="${1:?usage: $0 RESULTS_DIR [BASELINE_CASE]}"; base="${2:-control}"
col="${COL:-3}"
awk -F'\t' -v base="$base" -v col="$col" '
  { w[$1 SUBSEP $2] = $col; if (!($1 in seen)) { seen[$1] = 1; order[++n] = $1 } rounds[$2] = 1 }
  function pct(a, m, p,   i) { i = int(p * m + 0.5); if (i < 1) i = 1; if (i > m) i = m; return a[i] }
  END {
    printf "%-26s %9s %9s %9s  (wall ratio to %s, same round)\n", "case", "p25", "median", "p75", base
    for (k = 1; k <= n; k++) {
      c = order[k]; m = 0; delete a
      for (r in rounds) if (((c SUBSEP r) in w) && ((base SUBSEP r) in w) && w[base SUBSEP r] > 0) a[++m] = w[c SUBSEP r] / w[base SUBSEP r]
      # insertion sort
      for (i = 2; i <= m; i++) { v = a[i]; j = i - 1; while (j > 0 && a[j] > v) { a[j + 1] = a[j]; j-- } a[j + 1] = v }
      if (m) printf "%-26s %9.3f %9.3f %9.3f\n", c, pct(a, m, 0.25), pct(a, m, 0.5), pct(a, m, 0.75)
    }
  }' "$dir/raw.tsv"
