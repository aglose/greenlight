#!/bin/sh
# Everything CI runs, in one command: .github/workflows/ci.yml calls this script, so the two
# cannot drift.
#
#   tools/ci/test.sh [-- extra arguments for the test binaries]
#
# It makes the library list the type fixtures need (tools/ci/classpath.sh: fetches two jars on
# first use, then keeps them), then builds with warnings as errors and runs every test binary
# (unit tests, tests/*.rs, the doc tests) without stopping at the first failure. With the
# libraries required, a missing classpath fails the type tests instead of skipping them.
#
# Needs a JDK (JAVA_HOME or `java` on the PATH) for java.base.jmod, and `curl` the first time.
set -eu
cd "$(dirname "$0")/../.."

# `cargo test` builds the library, the binary, the example plugin and every test: all of it with this.
RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-D warnings"
export RUSTFLAGS

# Unoptimized test frames in deep recursive parser/resolver unit tests can exceed libtest's 2 MiB
# default worker thread stack; 8 MiB matches the standard OS main-thread stack.
RUST_MIN_STACK="${RUST_MIN_STACK:-8388608}"
export RUST_MIN_STACK

GREENLIGHT_TEST_CLASSPATH=$(tools/ci/classpath.sh)
export GREENLIGHT_TEST_CLASSPATH
export GREENLIGHT_REQUIRE_CLASSPATH=1

# tests/model_gradle.rs runs `greenlight model` against real Gradle builds when
# GREENLIGHT_TEST_GRADLE names a Gradle launcher (CI sets it up); without it they say so and pass.

if [ -z "${GREENLIGHT_TEST_LINT_CLASSPATH:-}" ]; then
  _sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
  if [ -n "$_sdk" ] && [ -f "$_sdk/platforms/android-35/android.jar" ]; then
    GREENLIGHT_TEST_LINT_CLASSPATH=$(tools/ci/lint-classpath.sh)
    export GREENLIGHT_TEST_LINT_CLASSPATH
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
  GREENLIGHT_TEST_CLASSPATH=$(native_list "$GREENLIGHT_TEST_CLASSPATH")
  if [ -n "${GREENLIGHT_TEST_LINT_CLASSPATH:-}" ]; then
    GREENLIGHT_TEST_LINT_CLASSPATH=$(native_list "$GREENLIGHT_TEST_LINT_CLASSPATH")
  fi
  GREENLIGHT_CACHE_DIR=$(cygpath -m "$GREENLIGHT_CACHE_DIR")
fi

[ "${1:-}" != -- ] || shift

echo "== build with warnings as errors, then every test binary"
cargo test --locked --no-fail-fast -- --nocapture "$@"
