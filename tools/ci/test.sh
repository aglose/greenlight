#!/bin/sh
# Everything CI runs, in one command: .github/workflows/ci.yml calls this script, so the two
# cannot drift.
#
#   tools/ci/test.sh [--no-run] [--part PART]... [-- extra arguments for the test binaries]
#
# With no --part it runs every part, one after the other. CI runs them in jobs side by side:
#   unit    the library's unit tests
#   lint    the integration tests named lint_*
#   gradle  tests/model_gradle.rs, `greenlight model` against a real Gradle
#   suite   every other integration test, the binary's own tests and the doc tests
# With --no-run it only builds what those run (all but the doc tests, which are built as they run).
#
# It makes the library list the type fixtures need (tools/ci/classpath.sh: fetches two jars on
# first use, then keeps them), then builds with warnings as errors and runs the tests without
# stopping at the first failure. With the libraries required, a missing classpath fails the type
# tests instead of skipping them.
#
# Needs a JDK (JAVA_HOME or `java` on the PATH) for java.base.jmod, and `curl` the first time.
#
# Environment:
#   GREENLIGHT_REQUIRE_LINT_CLASSPATH  set: no Android SDK is an error. Without it the lint-type
#                                     fixtures are skipped where there is none.
#   GREENLIGHT_TEST_GRADLE             a Gradle launcher, for tests/model_gradle.rs. Without it those
#                                     tests skip, but `--part gradle` by name is an error.
set -eu
cd "$(dirname "$0")/../.."

parts=
asked=
no_run=
while [ $# -gt 0 ]; do
  case $1 in
    --part)
      case ${2:-} in
        unit|lint|gradle|suite) parts="$parts $2"; asked=1; shift 2 ;;
        *) echo "test.sh: --part is unit, lint, gradle or suite, not '${2:-}'" >&2; exit 2 ;;
      esac ;;
    --no-run) no_run=1; shift ;;
    --) shift; break ;;
    *) echo "usage: $0 [--no-run] [--part unit|lint|gradle|suite]... [-- arguments for the test binaries]" >&2; exit 2 ;;
  esac
done
[ -n "$parts" ] || parts="unit lint gradle suite"

# `cargo test` builds the library, the binary, the example plugin and every test: all of it with this.
RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-D warnings"
export RUSTFLAGS

# Unoptimized test frames in deep recursive parser/resolver unit tests can exceed libtest's 2 MiB
# default worker thread stack; 8 MiB matches the standard OS main-thread stack.
RUST_MIN_STACK="${RUST_MIN_STACK:-8388608}"
export RUST_MIN_STACK

# A part asked for by name must have what it is for: skipping would pass with nothing tested.
case " $parts " in *' gradle '*)
  if [ -n "$asked" ] && { [ ! -f "${GREENLIGHT_TEST_GRADLE:-}" ] || [ ! -x "${GREENLIGHT_TEST_GRADLE:-}" ]; }; then
    echo "test.sh: --part gradle needs GREENLIGHT_TEST_GRADLE, the path of a Gradle launcher" >&2
    exit 1
  fi ;;
esac

# The library lists. tests/model_gradle.rs reads none.
if [ "$parts" != " gradle" ]; then
  GREENLIGHT_TEST_CLASSPATH=$(tools/ci/classpath.sh)
  export GREENLIGHT_TEST_CLASSPATH
  export GREENLIGHT_REQUIRE_CLASSPATH=1

  if [ -z "${GREENLIGHT_TEST_LINT_CLASSPATH:-}" ]; then
    _sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
    if [ -n "$_sdk" ] && [ -f "$_sdk/platforms/android-35/android.jar" ]; then
      GREENLIGHT_TEST_LINT_CLASSPATH=$(tools/ci/lint-classpath.sh)
      export GREENLIGHT_TEST_LINT_CLASSPATH
    fi
  fi
  if [ -n "${GREENLIGHT_REQUIRE_LINT_CLASSPATH:-}" ] && [ ! -f "${GREENLIGHT_TEST_LINT_CLASSPATH:-}" ]; then
    echo "test.sh: the lint-type fixtures are required here and need ANDROID_HOME with platforms/android-35" >&2
    exit 1
  fi
fi

# Nothing a test does may depend on, or touch, the user's own cache of library answers.
GREENLIGHT_CACHE_DIR=$(mktemp -d "${TMPDIR:-/tmp}/greenlight-ci-cache.XXXXXX")
export GREENLIGHT_CACHE_DIR
trap 'rm -rf "$GREENLIGHT_CACHE_DIR"' EXIT

# Windows (Git Bash / MSYS): the scripts above write POSIX paths (/d/a/...), which a native
# greenlight cannot open. Rewrite the lists, and the paths handed to the tests, as C:/a/... .
if command -v cygpath >/dev/null 2>&1; then
  # Prints the native form of the list file LIST after rewriting its lines in place.
  native_list() {
    cygpath -m -f "$1" > "$1.win" && mv "$1.win" "$1" && cygpath -m "$1"
  }
  if [ -n "${GREENLIGHT_TEST_CLASSPATH:-}" ]; then
    GREENLIGHT_TEST_CLASSPATH=$(native_list "$GREENLIGHT_TEST_CLASSPATH")
  fi
  if [ -n "${GREENLIGHT_TEST_LINT_CLASSPATH:-}" ]; then
    GREENLIGHT_TEST_LINT_CLASSPATH=$(native_list "$GREENLIGHT_TEST_LINT_CLASSPATH")
  fi
  GREENLIGHT_CACHE_DIR=$(cygpath -m "$GREENLIGHT_CACHE_DIR")
fi

# The integration tests run the analysis itself, over thousands of fixtures: optimized, they take a
# fifth of the time. Debug assertions and overflow checks stay on. The other two
# settings are for rebuilding after an edit (CI restores main's incremental state): without LTO
# between codegen units, and with more units than the crate has modules, so that rustc does not
# merge them, an edit to a module rebuilds that module's code and not half of the crate.
# `unit` stays unoptimized: its tests take seconds, and optimizing that build takes minutes.
optimized() {
  CARGO_PROFILE_DEV_OPT_LEVEL="${CARGO_PROFILE_DEV_OPT_LEVEL:-1}" \
    CARGO_PROFILE_DEV_LTO="${CARGO_PROFILE_DEV_LTO:-off}" \
    CARGO_PROFILE_DEV_CODEGEN_UNITS="${CARGO_PROFILE_DEV_CODEGEN_UNITS:-4096}" \
    "$@"
}

# The integration tests of part $1. From the directory, so a new one is in a part without being named
# here: Cargo makes one of each tests/NAME.rs and tests/NAME/main.rs.
integration_tests() {
  for t in tests/*.rs tests/*/main.rs; do
    [ -f "$t" ] || continue
    t=${t#tests/} t=${t%/main.rs} t=${t%.rs}
    case $t in
      model_gradle) in=gradle ;;
      lint_*) in=lint ;;
      *) in=suite ;;
    esac
    [ "$in" != "$1" ] || printf -- '--test %s ' "$t"
  done
}

failed=
for part in $parts; do
  step="build with warnings as errors"
  [ -n "$no_run" ] || step="$step, then test"
  echo "== $part: $step"
  case $part in
    unit)
      cargo test --locked --no-fail-fast ${no_run:+--no-run} --lib -- --nocapture "$@" || failed="$failed $part" ;;
    gradle)
      optimized cargo test --locked --no-fail-fast ${no_run:+--no-run} --test model_gradle -- --nocapture "$@" || failed="$failed $part" ;;
    lint|suite)
      # The plugins tests/plugin.rs and tests/lint_tests_export.rs load: naming the tests to run,
      # as the next command does, leaves the examples out.
      optimized cargo build --locked --examples || failed="$failed examples"
      bins=
      [ "$part" = lint ] || bins=--bins
      # shellcheck disable=SC2046 # a list of flags
      optimized cargo test --locked --no-fail-fast ${no_run:+--no-run} $bins $(integration_tests "$part") -- --nocapture "$@" || failed="$failed $part"
      if [ "$part" = suite ] && [ -z "$no_run" ]; then
        optimized cargo test --locked --no-fail-fast --doc -- --nocapture "$@" || failed="$failed doc-tests"
      fi ;;
  esac
done

if [ -n "$failed" ]; then
  echo "test.sh: failed:$failed" >&2
  exit 1
fi
