#!/bin/bash
# The whole fidelity check: unit tests, every fixture against its saved real-tool report, and every
# implemented rule against the four project oracles. Prints one summary line per part and exits
# non-zero if anything differs. Run from the crate root (or any copy of it).
#   scripts/verify.sh            everything
#   scripts/verify.sh quick      unit tests and fixtures only
# Everything needs the project oracles, which are not in the repository: GREENLIGHT_ORACLES is the
# directory that holds oracle/, bench/ and compose/. HOMESAFE and ELEMENT_X are the two projects.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 2
export PATH="$PATH:/opt/homebrew/opt/rustup/bin"
if [ "${1:-}" != quick ]; then
  S=${GREENLIGHT_ORACLES:?set GREENLIGHT_ORACLES to the oracle directory, or run: scripts/verify.sh quick}
  H=${HOMESAFE:?set HOMESAFE to the HomeSafe checkout the oracles were made from}
  E=${ELEMENT_X:?set ELEMENT_X to the Element X checkout the oracles were made from}
  for f in oracle/homesafe-detekt-all.xml oracle/elementx-detekt-all.xml oracle/homesafe-lint-full.norm.xml \
    oracle/elementx-lint-full.xml oracle/homesafe-compose-default.xml oracle/elementx-compose-default.xml \
    bench/homesafe-copy compose/default.yml; do
    [ -e "$S/$f" ] || { echo "verify.sh: no $S/$f" >&2; exit 2; }
  done
fi
OUT=${VERIFY_OUT:-target/verify}
mkdir -p "$OUT"
fail=0
cargo build --release -q || { echo "build: FAILED"; exit 1; }
# The status is cargo's, not grep's: a failing test fails this script.
run_tests() {
  local name=$1; shift
  cargo test --release -q "$@" > "$OUT/$name.txt" 2>&1 || fail=1
  grep -E 'test result|FAILED|panicked|^error' "$OUT/$name.txt" | sed "s/^/$name: /"
}
run_tests unit --lib
run_tests parser --test parser
cargo test --release -q --test fixtures -- --nocapture > "$OUT/fixtures.txt" 2>&1 || fail=1
grep -oE '(detekt|lint|custom) fixtures: .*' "$OUT/fixtures.txt" | sed 's/^/fixtures: /'
[ "${1:-}" = quick ] && exit $fail
L=./target/release/greenlight
$L parity "$H" --config scripts/no-config.toml --all-rules --include '*/src/**/*.kt,features/*/src/**/*.kt' --detekt-report $S/oracle/homesafe-detekt-all.xml --examples > "$OUT/hs-detekt.txt" 2>&1 || fail=1
# The Element X detekt oracle was made with every *.kts excluded; HomeSafe's included only *.kt.
$L parity "$E" --all-rules --exclude 'tools/**,**/build/**,**/*.kts' --detekt-report $S/oracle/elementx-detekt-all.xml --examples > "$OUT/ex-detekt.txt" 2>&1 || fail=1
$L parity $S/bench/homesafe-copy --min-sdk 33 --lint-report $S/oracle/homesafe-lint-full.norm.xml --examples > "$OUT/hs-lint.txt" 2>&1 || fail=1
$L parity "$E" --exclude 'tools/**' --min-sdk 24 --lint-config "$E/tools/lint/lint.xml" --lint-report $S/oracle/elementx-lint-full.xml --examples > "$OUT/ex-lint.txt" 2>&1 || fail=1
# compose-rules 0.6.8 (detekt 2.0.0-alpha.6 with the plugin, the plugin's default configuration).
$L parity "$H" --config scripts/no-config.toml --detekt-config $S/compose/default.yml --include '*/src/**/*.kt,features/*/src/**/*.kt' --only-set Compose --detekt-report $S/oracle/homesafe-compose-default.xml --examples > "$OUT/hs-compose.txt" 2>&1 || fail=1
$L parity "$E" --detekt-config $S/compose/default.yml --exclude 'tools/**,**/build/**' --only-set Compose --detekt-report $S/oracle/elementx-compose-default.xml --examples > "$OUT/ex-compose.txt" 2>&1 || fail=1
for f in hs-detekt ex-detekt hs-lint ex-lint hs-compose ex-compose; do
  echo "$f: $(tail -1 "$OUT/$f.txt")"
  grep -E 'DIFFERS' "$OUT/$f.txt" | sed "s/^/  $f /"
done
echo "details in $OUT/"
exit $fail
