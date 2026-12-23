#!/bin/sh
# Everything CI runs, in one command: .github/workflows/ci.yml calls this script, so the two
# cannot drift.
#
#   tools/ci/test.sh [--together] [--no-run] [--part PART]... [-- extra arguments for the test binaries]
#
# With no --part it runs the first four, one after the other:
#   unit    the library's unit tests
#   lint    the integration tests named lint_*
#   gradle  tests/model_gradle.rs, `greenlight model` against a real Gradle
#   suite   every other integration test, the binary's own tests and the doc tests
#   docs    the crate's documented surface (src/lib.rs lists it) builds without a broken link
#   msrv    everything, tests included, compiles for x86_64 Linux with the oldest toolchain the crate
#           builds with, Cargo.toml's `rust-version` (rustup installs it)
# With --together, as CI has it, they run side by side: what one part has to wait for (one rustc
# that uses a single core, a Gradle) leaves the machine to the others. Each part's output is printed
# whole when it ends, and that of those that failed at the very end. `unit`, `docs` and `msrv` then
# build in directories of their own under target/, so that they need not wait for the others' builds.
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
#   GREENLIGHT_TEST_LIMIT              with --together: after so many seconds the parts not done are
#                                     stopped, and fail. (A CI job that reaches its own limit shows
#                                     no output of a part that hangs.)
set -eu
cd "$(dirname "$0")/../.."

parts=
asked=
no_run=
together=
while [ $# -gt 0 ]; do
  case $1 in
    --part)
      case ${2:-} in
        unit|lint|gradle|suite|docs|msrv)
          case "$parts " in *" $2 "*) ;; *) parts="$parts $2" ;; esac
          asked=1; shift 2 ;;
        *) echo "test.sh: --part is unit, lint, gradle, suite, docs or msrv, not '${2:-}'" >&2; exit 2 ;;
      esac ;;
    --together) together=1; shift ;;
    --no-run) no_run=1; shift ;;
    --) shift; break ;;
    *) echo "usage: $0 [--together] [--no-run] [--part unit|lint|gradle|suite|docs|msrv]... [-- arguments for the test binaries]" >&2; exit 2 ;;
  esac
done
[ -n "$parts" ] || parts="unit lint gradle suite"

# `cargo test` builds the library, the binary, the example plugin and every test: all of it with this.
RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-D warnings"
# On arm64 Linux rustc links with the system's ld, though it comes with the LLD that it uses by
# default on x86_64. LLD takes a fifth of the time, for each of the thirty test binaries.
if [ "$(uname -sm)" = 'Linux aarch64' ]; then
  lld=$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld
  case $lld in
    *' '*) ;;  # RUSTFLAGS has no way to say it
    *)
      # GCC before 9 does not know the option.
      if [ -x "$lld/ld.lld" ] && cc -fuse-ld=lld "-B$lld" -Wl,--version >/dev/null 2>&1; then
        RUSTFLAGS="$RUSTFLAGS -C link-arg=-fuse-ld=lld -C link-arg=-B$lld"
      fi ;;
  esac
fi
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

# The library lists, for the parts that read them.
case " $parts " in *' unit '*|*' lint '*|*' suite '*) libraries=1 ;; *) libraries= ;; esac
if [ -n "$libraries" ]; then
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
work=$(mktemp -d "${TMPDIR:-/tmp}/greenlight-ci.XXXXXX")
trap 'rm -rf "$work"' EXIT
GREENLIGHT_CACHE_DIR=$work/cache
export GREENLIGHT_CACHE_DIR
mkdir "$GREENLIGHT_CACHE_DIR"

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

# A build directory of its own for part $1, where it would wait for the others' builds.
own_target() {
  [ -z "$together" ] || export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target}/$1"
}

# Runs part $1 (in a subshell: it may set what it likes), with the other arguments for its test
# binaries. Fails if any of it did, after all of it.
run_part() (
  part=$1
  shift
  GREENLIGHT_CACHE_DIR=$GREENLIGHT_CACHE_DIR/$part
  mkdir "$GREENLIGHT_CACHE_DIR"
  step="build with warnings as errors"
  [ -n "$no_run" ] || step="$step, then test"
  failed=
  case $part in
    unit)
      echo "== $part: $step"
      own_target unit
      cargo test --locked --no-fail-fast ${no_run:+--no-run} --lib -- --nocapture "$@" || failed="$failed $part" ;;
    gradle)
      echo "== $part: $step"
      # One test at a time: they then share a Gradle daemon, and three at once cost twice the CPU time.
      RUST_TEST_THREADS=${RUST_TEST_THREADS:-1}
      export RUST_TEST_THREADS
      optimized cargo test --locked --no-fail-fast ${no_run:+--no-run} --test model_gradle -- --nocapture "$@" || failed="$failed $part" ;;
    lint|suite)
      echo "== $part: $step"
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
    docs)
      echo "== $part: build with warnings as errors"
      own_target docs
      RUSTDOCFLAGS="${RUSTDOCFLAGS:+$RUSTDOCFLAGS }-D warnings" cargo doc --locked --no-deps || failed="$failed $part" ;;
    msrv)
      msrv=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)
      echo "== $part: check with Rust $msrv, warnings as errors"
      own_target msrv
      # build.rs by itself: Cargo has no RUSTFLAGS for it where --target is given, so its warnings
      # would pass.
      { [ -n "$msrv" ] \
        && rustup toolchain install "$msrv" --profile minimal --target x86_64-unknown-linux-gnu \
        && cargo +"$msrv" check --locked --all-targets --target x86_64-unknown-linux-gnu \
        && rustc +"$msrv" --edition 2021 --crate-type bin --emit metadata --out-dir "$work" -D warnings build.rs
      } || failed="$failed $part" ;;
  esac
  [ -z "$failed" ] || { echo "== $part: failed:$failed"; exit 1; }
  # For ci.yml: a job that needs this one can read which parts passed.
  [ -z "${GITHUB_OUTPUT:-}" ] || [ -n "$no_run" ] || echo "$part=passed" >> "$GITHUB_OUTPUT"
)

# Stops process $1 and then all it started: the other way round it could start something in between.
stop_tree() {
  # shellcheck disable=SC2046 # a list of process ids
  set -- "$1" $(ps -A -o pid= -o ppid= 2>/dev/null | awk -v of="$1" '$2 == of { print $1 }')
  kill -TERM "$1" 2>/dev/null || :
  shift
  for child; do
    stop_tree "$child"
  done
}

# Stops the parts that are not done: `running` has PART:PID of each.
stop_parts() {
  for job in $running; do
    stop_tree "${job#*:}"
  done
}

# Ends the script with status $1, and the parts that run beside it: them first, as what the script
# prints to may be gone.
interrupted() {
  trap '' INT TERM
  stop_parts
  stopped=$running
  running=
  for job in $stopped; do
    echo "${job%:*}: stopped; its last lines:"
    tail -n 5 "$work/${job%:*}.log" || :
  done
  wait
  exit "$1"
}

failed=
if [ -z "$together" ]; then
  for part in $parts; do
    run_part "$part" "$@" || failed="$failed $part"
  done
else
  case ${GREENLIGHT_TEST_LIMIT:-0} in
    *[!0-9]*) echo "test.sh: GREENLIGHT_TEST_LIMIT is a number of seconds, not '$GREENLIGHT_TEST_LIMIT'" >&2; exit 2 ;;
  esac
  # What stop_tree finds a part's processes with.
  ps -A -o pid= -o ppid= >/dev/null 2>&1 || { echo "test.sh: --together needs a ps that takes -A and -o" >&2; exit 2; }
  # The parts are in the background, where Ctrl-C does not reach them, and would outlive the script.
  running=
  trap 'stop_parts; rm -rf "$work"' EXIT
  trap 'interrupted 130' INT
  trap 'interrupted 143' TERM
  # Whatever reads the output is gone. dash runs no EXIT trap if the signal itself ends it.
  trap 'exit 141' PIPE
  began=$(date +%s)
  for part in $parts; do
    (
      trap - INT TERM PIPE EXIT
      status=0
      run_part "$part" "$@" > "$work/$part.log" 2>&1 || status=$?
      echo "$status $(($(date +%s) - began))" > "$work/$part.end"
    ) &
    running="$running $part:$!"
  done
  echo "side by side:$parts"
  while [ -n "$running" ]; do
    sleep 0.2
    if [ -n "${GREENLIGHT_TEST_LIMIT:-}" ] && [ $(($(date +%s) - began)) -ge "$GREENLIGHT_TEST_LIMIT" ]; then
      for job in $running; do
        stop_tree "${job#*:}"
        echo "== ${job%:*}: stopped, not done after $GREENLIGHT_TEST_LIMIT s" >> "$work/${job%:*}.log"
      done
      wait
    fi
    left=
    for job in $running; do
      part=${job%:*}
      if kill -0 "${job#*:}" 2>/dev/null; then
        left="$left $job"
        continue
      fi
      # One that was killed has said nothing.
      status= seconds=
      read -r status seconds 2>/dev/null < "$work/$part.end" || :
      if [ "$status" = 0 ]; then
        [ -z "${GITHUB_ACTIONS:-}" ] || printf '::group::'
        echo "$part: passed in $seconds s"
        cat "$work/$part.log" || :
        [ -z "${GITHUB_ACTIONS:-}" ] || echo '::endgroup::'
      else
        failed="$failed $part"
        echo "$part: FAILED after $(($(date +%s) - began)) s (its output follows when the others are done)"
      fi
    done
    running=$left
  done
  for part in $failed; do
    echo "$part: FAILED"
    cat "$work/$part.log" || :
  done
fi

if [ -n "$failed" ]; then
  echo "test.sh: failed:$failed" >&2
  exit 1
fi
