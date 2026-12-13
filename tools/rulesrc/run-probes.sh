#!/bin/sh
# Compiles and runs the WP02 probe rule sets through real detekt 2.0.0-alpha.7,
# 2.0.0-alpha.5, and 1.23.8, writing Checkstyle XML and baseline outputs under
# tests/fixtures/rulesrc/_probe/<version>/, and the configuration probe (WP04: severity,
# aliases, ignoreAnnotated, excludes, @Suppress by set, --all-rules) under
# tests/fixtures/rulesrc/_probe/<version>/config/.
#
# Usage:
#   tools/rulesrc/run-probes.sh                 # all three versions, both probes
#   tools/rulesrc/run-probes.sh 2.0.0-alpha.7   # single version
#   PROBES=config tools/rulesrc/run-probes.sh   # only the configuration probe (or PROBES=main)
#   PROBES=typed tools/rulesrc/run-probes.sh 2.0.0-alpha.5 2.0.0-alpha.7
#                                               # only the type resolution probe (2.x): rules that
#                                               # `RequiresAnalysisApi`, in `--analysis-mode full`
#   PROBES=transform ...                        # only the `by config(default) { transform }` probe (2.x)
#   PROBES=symbol ...                           # only the symbol probe (2.x; also part of PROBES=typed)
#   PROBES=call ...                             # only the resolveToCall() probe (2.x; also part of PROBES=typed)
#   PROBES=mapping ...                          # only its function call part (2.x; also part of PROBES=call)
#
# The typed probe needs the classpath list of tools/ci/classpath.sh (kotlin-stdlib, coroutines,
# java.base.jmod: the jars of the type fixtures) and a JDK 21 as --jdk-home; the first run fetches
# the two jars (or finds them in target/ci-libs). The goldens land in
# tests/fixtures/rulesrc/_probe/<version>/typed/:
#   explore.xml, explore-no-classpath.xml, explore-broken.xml   detekt only (probe/typed2-explore):
#                                      every field read through runCatching, what the Analysis API answers
#   expected.xml, baseline.xml         the parity rules (probe/typed2) over probe/typed-src, full mode
#   expected-light.xml                 the same rules in light mode: empty, detekt skips them
#   expected-no-classpath.xml          full mode with no --classpath (compiler errors accepted)
#   expected-broken.xml                full mode over probe/typed-broken-src (unresolved names)
#   expected-state.xml                 probe/typed2-state (rules that carry a `var` between visits)
#                                      over probe/typed-state-src, full mode
#   expected-platform.xml              the parity rules over probe/typed-platform-src (inferred
#                                      types through Java members: platform types), full mode
#   symbol-explore*.xml                detekt only (probe/typed2-symbol-explore): KtParameter.symbol
#                                      and mainReference.resolveToSymbol(), every read through
#                                      runCatching, over probe/typed-symbol-src (also with no
#                                      --classpath), probe/typed-symbol-broken-src and
#                                      probe/typed-symbol-fntype-src
#   expected-symbol*.xml               the symbol parity rules (probe/typed2-symbol) over
#                                      probe/typed-symbol-src (also with no --classpath) and
#                                      probe/typed-symbol-broken-src, full mode
#   PROBES=symbol runs only the last two groups (PROBES=typed runs them too).
#   call-explore*.xml                  detekt only (probe/typed2-call-explore): resolveToCall() of every
#                                      simple name, successfulVariableAccessCall() and its symbol, every
#                                      read through runCatching, over probe/typed-symbol-src and
#                                      probe/typed-call-src (each also with no --classpath) and
#                                      probe/typed-symbol-broken-src
#   expected-call*.xml                 the resolveToCall() parity rules (probe/typed2-call, the issue
#                                      183 rule verbatim among them) over the same five, full mode
#   PROBES=call runs these two groups and the next two (PROBES=typed runs them too).
#   mapping-explore*.xml               detekt only (probe/typed2-mapping-explore): resolveToCall() of every
#                                      call expression and the elements around it,
#                                      singleFunctionCallOrNull(), successfulFunctionCallOrNull(), the
#                                      function call's symbol and valueParameters, argumentMapping, every
#                                      read through runCatching, over probe/typed-mapping-src (also with
#                                      no --classpath) and probe/typed-mapping-broken-src
#   expected-mapping*.xml              the function call parity rules (probe/typed2-mapping, the issue
#                                      183 forwarding rule among them) over the same three, full mode
#   PROBES=mapping runs only these last two groups.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
. "$here/env.sh"
rulesrc_init_env

probe_root="$here/probe"
out_root="$root/tests/fixtures/rulesrc/_probe"

run_probe_version() {
  ver=$1
  if rulesrc_is_detekt1 "$ver"; then
    rules_dir="$probe_root/detekt1"
    cfg="$probe_root/detekt1.yml"
  else
    rules_dir="$probe_root/detekt2"
    cfg="$probe_root/detekt2.yml"
  fi
  empty_cfg="$probe_root/empty.yml"
  out_dir="$out_root/$ver"
  mkdir -p "$out_dir"

  echo "=== Running probe suite for detekt $ver ===" >&2

  # 1. Main probe run (project config, without --build-upon-default-config) + baseline
  sh "$here/oracle.sh" \
    --version "$ver" \
    --rules "$rules_dir" \
    --src "$probe_root/src" \
    --config "$cfg" \
    --out-xml "$out_dir/expected.xml" \
    --out-baseline "$out_dir/baseline.xml" \
    "$probe_root"

  # 2. Same project config WITH --build-upon-default-config (tests bundled config.yml merging)
  sh "$here/oracle.sh" \
    --version "$ver" \
    --rules "$rules_dir" \
    --src "$probe_root/src" \
    --config "$cfg" \
    --out-xml "$out_dir/expected-build-upon-default.xml" \
    --no-baseline \
    --build-upon-default-config \
    "$probe_root"

  # 3. Empty project config WITHOUT --build-upon-default-config
  sh "$here/oracle.sh" \
    --version "$ver" \
    --rules "$rules_dir" \
    --src "$probe_root/src" \
    --config "$empty_cfg" \
    --out-xml "$out_dir/expected-empty.xml" \
    --no-baseline \
    "$probe_root"

  # 4. Empty project config WITH --build-upon-default-config
  sh "$here/oracle.sh" \
    --version "$ver" \
    --rules "$rules_dir" \
    --src "$probe_root/src" \
    --config "$empty_cfg" \
    --out-xml "$out_dir/expected-empty-build-upon-default.xml" \
    --no-baseline \
    --build-upon-default-config \
    "$probe_root"

  # 5. No configuration at all (detekt's default configuration, with the module's config.yml?)
  sh "$here/oracle.sh" \
    --version "$ver" \
    --rules "$rules_dir" \
    --src "$probe_root/src" \
    --no-config \
    --out-xml "$out_dir/expected-no-config.xml" \
    --no-baseline \
    "$probe_root"
}

run_config_probe_version() {
  ver=$1
  if rulesrc_is_detekt1 "$ver"; then
    rules_dir="$probe_root/config1"
    cfg="$probe_root/config1.yml"
  else
    rules_dir="$probe_root/config2"
    cfg="$probe_root/config2.yml"
  fi
  out_dir="$out_root/$ver/config"
  mkdir -p "$out_dir"

  echo "=== Running configuration probe for detekt $ver ===" >&2

  sh "$here/oracle.sh" \
    --version "$ver" \
    --rules "$rules_dir" \
    --src "$probe_root/config-src" \
    --config "$cfg" \
    --out-xml "$out_dir/expected.xml" \
    --out-baseline "$out_dir/baseline.xml" \
    "$probe_root"

  sh "$here/oracle.sh" \
    --version "$ver" \
    --rules "$rules_dir" \
    --src "$probe_root/config-src" \
    --config "$cfg" \
    --all-rules \
    --out-xml "$out_dir/expected-all-rules.xml" \
    --no-baseline \
    "$probe_root"
}

# The rules that `RequiresAnalysisApi`: 2.x only, full analysis (tools/rulesrc/oracle.sh
# --analysis-mode full), the explorer (detekt only) and the parity rules (greenlight runs them too).
run_typed_probe_version() {
  ver=$1
  if rulesrc_is_detekt1 "$ver"; then
    echo "=== Skipping the typed probe for detekt $ver (2.x only) ===" >&2
    return 0
  fi
  out_dir="$out_root/$ver/typed"
  mkdir -p "$out_dir"
  echo "=== Running the typed probe for detekt $ver ===" >&2

  explore="$probe_root/typed2-explore"
  parity="$probe_root/typed2"
  # The explorer (never run by greenlight): what the Analysis API answers, and what it throws.
  sh "$here/oracle.sh" --version "$ver" --analysis-mode full --rules "$explore" \
    --src "$probe_root/typed-src" --config "$probe_root/typed2-explore.yml" \
    --out-xml "$out_dir/explore.xml" --no-baseline "$probe_root"
  sh "$here/oracle.sh" --version "$ver" --analysis-mode full --no-classpath --allow-compiler-errors \
    --rules "$explore" --src "$probe_root/typed-src" --config "$probe_root/typed2-explore.yml" \
    --out-xml "$out_dir/explore-no-classpath.xml" --no-baseline "$probe_root"
  sh "$here/oracle.sh" --version "$ver" --analysis-mode full --allow-compiler-errors \
    --rules "$explore" --src "$probe_root/typed-broken-src" --config "$probe_root/typed2-explore.yml" \
    --out-xml "$out_dir/explore-broken.xml" --no-baseline "$probe_root"

  # The parity rules: full analysis with the classpath of the type fixtures, and its baseline.
  sh "$here/oracle.sh" --version "$ver" --analysis-mode full --rules "$parity" \
    --src "$probe_root/typed-src" --config "$probe_root/typed2.yml" \
    --out-xml "$out_dir/expected.xml" --out-baseline "$out_dir/baseline.xml" "$probe_root"
  # Light mode (detekt's default): a rule that RequiresAnalysisApi does not run, nothing is reported.
  sh "$here/oracle.sh" --version "$ver" --analysis-mode light --rules "$parity" \
    --src "$probe_root/typed-src" --config "$probe_root/typed2.yml" \
    --out-xml "$out_dir/expected-light.xml" --no-baseline "$probe_root"
  # No classpath: full mode, the JDK only. Inferred types that need the stdlib are error types.
  sh "$here/oracle.sh" --version "$ver" --analysis-mode full --no-classpath --allow-compiler-errors \
    --rules "$parity" --src "$probe_root/typed-src" --config "$probe_root/typed2.yml" \
    --out-xml "$out_dir/expected-no-classpath.xml" --no-baseline "$probe_root"
  sh "$here/oracle.sh" --version "$ver" --analysis-mode full --allow-compiler-errors \
    --rules "$parity" --src "$probe_root/typed-broken-src" --config "$probe_root/typed2.yml" \
    --out-xml "$out_dir/expected-broken.xml" --no-baseline "$probe_root"
  # Rules with state one visit leaves to the next: greenlight withholds the whole file there.
  sh "$here/oracle.sh" --version "$ver" --analysis-mode full --rules "$probe_root/typed2-state" \
    --src "$probe_root/typed-state-src" --config "$probe_root/typed2-state.yml" \
    --out-xml "$out_dir/expected-state.xml" --no-baseline "$probe_root"
  # Inferred types through Java members (platform types), with the classpath greenlight gets too.
  sh "$here/oracle.sh" --version "$ver" --analysis-mode full --rules "$parity" \
    --src "$probe_root/typed-platform-src" --config "$probe_root/typed2.yml" \
    --out-xml "$out_dir/expected-platform.xml" --no-baseline "$probe_root"
  run_symbol_probe_version "$ver"
  run_call_probe_version "$ver"
}

# Symbols (issue 172): `KtParameter.symbol` and `mainReference.resolveToSymbol()`, 2.x, full mode.
run_symbol_probe_version() {
  ver=$1
  if rulesrc_is_detekt1 "$ver"; then
    echo "=== Skipping the symbol probe for detekt $ver (2.x only) ===" >&2
    return 0
  fi
  out_dir="$out_root/$ver/typed"
  mkdir -p "$out_dir"
  echo "=== Running the symbol probe for detekt $ver ===" >&2

  explore="$probe_root/typed2-symbol-explore"
  explore_cfg="$probe_root/typed2-symbol-explore.yml"
  parity="$probe_root/typed2-symbol"
  parity_cfg="$probe_root/typed2-symbol.yml"
  # The explorer (never run by greenlight).
  sh "$here/oracle.sh" --version "$ver" --analysis-mode full --rules "$explore" \
    --src "$probe_root/typed-symbol-src" --config "$explore_cfg" \
    --out-xml "$out_dir/symbol-explore.xml" --no-baseline "$probe_root"
  sh "$here/oracle.sh" --version "$ver" --analysis-mode full --no-classpath --allow-compiler-errors \
    --rules "$explore" --src "$probe_root/typed-symbol-src" --config "$explore_cfg" \
    --out-xml "$out_dir/symbol-explore-no-classpath.xml" --no-baseline "$probe_root"
  sh "$here/oracle.sh" --version "$ver" --analysis-mode full --allow-compiler-errors \
    --rules "$explore" --src "$probe_root/typed-symbol-broken-src" --config "$explore_cfg" \
    --out-xml "$out_dir/symbol-explore-broken.xml" --no-baseline "$probe_root"
  # Parameters of a function type, whose `symbol` throws (no parity rule runs over them).
  sh "$here/oracle.sh" --version "$ver" --analysis-mode full --rules "$explore" \
    --src "$probe_root/typed-symbol-fntype-src" --config "$explore_cfg" \
    --out-xml "$out_dir/symbol-explore-function-type.xml" --no-baseline "$probe_root"

  # The parity rules: with the classpath, with none, and over unresolved names.
  sh "$here/oracle.sh" --version "$ver" --analysis-mode full --rules "$parity" \
    --src "$probe_root/typed-symbol-src" --config "$parity_cfg" \
    --out-xml "$out_dir/expected-symbol.xml" --no-baseline "$probe_root"
  sh "$here/oracle.sh" --version "$ver" --analysis-mode full --no-classpath --allow-compiler-errors \
    --rules "$parity" --src "$probe_root/typed-symbol-src" --config "$parity_cfg" \
    --out-xml "$out_dir/expected-symbol-no-classpath.xml" --no-baseline "$probe_root"
  sh "$here/oracle.sh" --version "$ver" --analysis-mode full --allow-compiler-errors \
    --rules "$parity" --src "$probe_root/typed-symbol-broken-src" --config "$parity_cfg" \
    --out-xml "$out_dir/expected-symbol-broken.xml" --no-baseline "$probe_root"
}

# Variable access calls (issue 183): `resolveToCall()`, `successfulVariableAccessCall()` and its
# `symbol`, 2.x, full mode. Each source set with the classpath and with none, and the broken one.
run_call_probe_version() {
  ver=$1
  if rulesrc_is_detekt1 "$ver"; then
    echo "=== Skipping the call probe for detekt $ver (2.x only) ===" >&2
    return 0
  fi
  out_dir="$out_root/$ver/typed"
  mkdir -p "$out_dir"
  echo "=== Running the call probe for detekt $ver ===" >&2

  for kind in explore parity; do
    if [ "$kind" = explore ]; then
      rules="$probe_root/typed2-call-explore"; cfg="$probe_root/typed2-call-explore.yml"; prefix=call-explore
    else
      rules="$probe_root/typed2-call"; cfg="$probe_root/typed2-call.yml"; prefix=expected-call
    fi
    for set in symbol call; do
      suffix=$([ "$set" = call ] && echo "-positions" || true)
      sh "$here/oracle.sh" --version "$ver" --analysis-mode full --rules "$rules" \
        --src "$probe_root/typed-$set-src" --config "$cfg" \
        --out-xml "$out_dir/$prefix$suffix.xml" --no-baseline "$probe_root"
      sh "$here/oracle.sh" --version "$ver" --analysis-mode full --no-classpath --allow-compiler-errors \
        --rules "$rules" --src "$probe_root/typed-$set-src" --config "$cfg" \
        --out-xml "$out_dir/$prefix$suffix-no-classpath.xml" --no-baseline "$probe_root"
    done
    sh "$here/oracle.sh" --version "$ver" --analysis-mode full --allow-compiler-errors \
      --rules "$rules" --src "$probe_root/typed-symbol-broken-src" --config "$cfg" \
      --out-xml "$out_dir/$prefix-broken.xml" --no-baseline "$probe_root"
  done
  run_mapping_probe_version "$ver"
}

# Function calls (issue 183, part B): `singleFunctionCallOrNull()`, `successfulFunctionCallOrNull()`,
# the call's `symbol` and `valueParameters`, `argumentMapping`, 2.x, full mode. The source set with
# the classpath and with none, and the broken one.
run_mapping_probe_version() {
  ver=$1
  if rulesrc_is_detekt1 "$ver"; then
    echo "=== Skipping the function call probe for detekt $ver (2.x only) ===" >&2
    return 0
  fi
  out_dir="$out_root/$ver/typed"
  mkdir -p "$out_dir"
  echo "=== Running the function call probe for detekt $ver ===" >&2

  for kind in explore parity; do
    if [ "$kind" = explore ]; then
      rules="$probe_root/typed2-mapping-explore"; cfg="$probe_root/typed2-mapping-explore.yml"; prefix=mapping-explore
    else
      rules="$probe_root/typed2-mapping"; cfg="$probe_root/typed2-mapping.yml"; prefix=expected-mapping
    fi
    sh "$here/oracle.sh" --version "$ver" --analysis-mode full --rules "$rules" \
      --src "$probe_root/typed-mapping-src" --config "$cfg" \
      --out-xml "$out_dir/$prefix.xml" --no-baseline "$probe_root"
    sh "$here/oracle.sh" --version "$ver" --analysis-mode full --no-classpath --allow-compiler-errors \
      --rules "$rules" --src "$probe_root/typed-mapping-src" --config "$cfg" \
      --out-xml "$out_dir/$prefix-no-classpath.xml" --no-baseline "$probe_root"
    sh "$here/oracle.sh" --version "$ver" --analysis-mode full --allow-compiler-errors \
      --rules "$rules" --src "$probe_root/typed-mapping-broken-src" --config "$cfg" \
      --out-xml "$out_dir/$prefix-broken.xml" --no-baseline "$probe_root"
  done
}

# `by config(default) { transform }` (light mode): once with the project's values, once with none.
run_transform_probe_version() {
  ver=$1
  if rulesrc_is_detekt1 "$ver"; then
    echo "=== Skipping the transform probe for detekt $ver (2.x only) ===" >&2
    return 0
  fi
  out_dir="$out_root/$ver/transform"
  mkdir -p "$out_dir"
  echo "=== Running the config transform probe for detekt $ver ===" >&2
  sh "$here/oracle.sh" --version "$ver" --rules "$probe_root/transform2" \
    --src "$probe_root/transform-src" --config "$probe_root/transform2.yml" \
    --out-xml "$out_dir/expected.xml" --out-baseline "$out_dir/baseline.xml" "$probe_root"
  sh "$here/oracle.sh" --version "$ver" --rules "$probe_root/transform2" \
    --src "$probe_root/transform-src" --config "$probe_root/transform2-defaults.yml" \
    --out-xml "$out_dir/expected-defaults.xml" --no-baseline "$probe_root"
}

run_version() {
  case "${PROBES:-all}" in
    main) run_probe_version "$1" ;;
    config) run_config_probe_version "$1" ;;
    typed) run_typed_probe_version "$1" ;;
    symbol) run_symbol_probe_version "$1" ;;
    call) run_call_probe_version "$1" ;;
    mapping) run_mapping_probe_version "$1" ;;
    transform) run_transform_probe_version "$1" ;;
    *) run_probe_version "$1"; run_config_probe_version "$1"; run_typed_probe_version "$1"; run_transform_probe_version "$1" ;;
  esac
}

if [ $# -eq 0 ]; then
  run_version 2.0.0-alpha.7
  run_version 2.0.0-alpha.5
  run_version 1.23.8
else
  for v in "$@"; do
    run_version "$v"
  done
fi
