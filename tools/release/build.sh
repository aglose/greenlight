#!/bin/sh
# Builds one release binary and its archive, as .github/workflows/release.yml does for each target.
#
#   tools/release/build.sh TARGET [--pgo]
#
# Writes dist/greenlight-TARGET.tar.gz (the bare `greenlight` at its root), or for Windows
# dist/greenlight-TARGET.zip (`greenlight.exe` at its root). The asset names are a contract:
# action.yml, scripts/install.sh, Cargo.toml's binstall metadata and the Homebrew cask
# download them by these names.
#
# --pgo: profile-guided optimization. Releases are built without it: on bench/synth its binary runs
# as fast as the plain one (x86-64 Linux, within 1%), and it more than doubles the build. It is kept
# to measure again with other fixtures or toolchains. An instrumented build is run over tests/fixtures (detekt,
# lint, ktlint and type fixtures: the lexer, parser, resolver and rules on real code), its
# profiles merged with the toolchain's llvm-profdata (`rustup component add llvm-tools`), and the
# release rebuilt with them. It needs a binary the build machine can run (no cross builds). If any
# step of it fails, the plain release build is made instead and a warning says so.
set -eu
cd "$(dirname "$0")/../.."

[ $# -ge 1 ] || { echo "usage: $0 TARGET [--pgo]" >&2; exit 2; }
target=$1
pgo=${2:-}

case $target in
  *windows*) exe=greenlight.exe ;;
  *) exe=greenlight ;;
esac

say() { echo "build.sh: $*" >&2; }
warn() {
  say "warning: $*"
  # A GitHub Actions annotation, so a release without PGO is visible on the run's summary.
  [ -z "${GITHUB_ACTIONS:-}" ] || echo "::warning title=PGO skipped for $target::$*"
}

# The native form of a path, for rustc and llvm-profdata on Windows (Git Bash's /d/a/... is not).
native() {
  if command -v cygpath >/dev/null 2>&1; then cygpath -m "$1"; else printf '%s\n' "$1"; fi
}

# Unset RUSTFLAGS from the environment is fine; one that is set is kept and added to.
base_flags=${RUSTFLAGS:-}

# macOS: thin LTO, not Cargo.toml's fat. These are the slowest legs, on three or four cores, and a release
# waits for them: fat LTO's last step runs on one core. The higher import limit (LLVM's default is
# 100) gives back most of the speed that thin LTO costs: on x86-64 Linux the build takes 200 s
# instead of 289 on three cores, for a binary about 1% slower on bench/synth. A profile set in the
# environment wins.
case $target in
  *-apple-darwin)
    export CARGO_PROFILE_RELEASE_LTO="${CARGO_PROFILE_RELEASE_LTO:-thin}"
    export CARGO_PROFILE_RELEASE_CODEGEN_UNITS="${CARGO_PROFILE_RELEASE_CODEGEN_UNITS:-6}"
    base_flags="${base_flags:+$base_flags }-Cllvm-args=-import-instr-limit=300"
    ;;
esac
flags() { printf '%s' "${base_flags:+$base_flags }$1"; }

build() {
  # $1: extra RUSTFLAGS, $2: target directory.
  RUSTFLAGS=$(flags "$1") cargo build --locked --release --target "$target" --target-dir "$2" --bin greenlight
}

pgo_build() {
  host=$(rustc -vV | sed -n 's/^host: //p')
  profdata=$(rustc --print sysroot)/lib/rustlib/$host/bin/llvm-profdata
  [ -f "$profdata" ] || [ -f "$profdata.exe" ] || { warn "no llvm-profdata (rustup component add llvm-tools)"; return 1; }
  [ -f "$profdata" ] || profdata=$profdata.exe

  prof=$PWD/target/pgo-profiles/$target
  rm -rf "$prof"
  mkdir -p "$prof"
  prof_n=$(native "$prof")

  say "PGO 1/3: instrumented build"
  build "-Cprofile-generate=$prof_n" target/pgo-instrumented || { warn "the instrumented build failed"; return 1; }
  inst=target/pgo-instrumented/$target/release/$exe

  say "PGO 2/3: running over tests/fixtures"
  # One run per fixture set. Exit 1 (findings) is what these runs are for. A run that aborts (a
  # crash: the release profile has panic = "abort") writes no profile, so that set's profile is
  # lost and a warning names it; the build goes on with the rest.
  LLVM_PROFILE_FILE="$prof_n/greenlight-%p-%m.profraw"
  export LLVM_PROFILE_FILE
  for dir in tests/fixtures/*/; do
    dir=${dir%/}
    say "  check $dir"
    rc=0
    "$inst" check "$dir" --all-rules --ktlint --no-baseline --quiet >/dev/null 2>&1 || rc=$?
    [ "$rc" -le 2 ] && continue
    say "warning: the instrumented run over $dir aborted (exit $rc): no profile from it"
    [ -z "${GITHUB_ACTIONS:-}" ] || echo "::warning title=PGO corpus crash ($target)::greenlight check $dir --all-rules --ktlint aborted (exit $rc)"
  done
  "$inst" fix tests/fixtures/ktlint-fix --dry-run --quiet >/dev/null 2>&1 || true
  "$inst" rules >/dev/null 2>&1 || true
  unset LLVM_PROFILE_FILE
  set -- "$prof"/*.profraw
  [ -f "$1" ] || { warn "the instrumented binary wrote no profiles"; return 1; }
  say "  $# profiles"

  say "PGO 3/3: merge, and the optimized build"
  "$profdata" merge -o "$prof/merged.profdata" "$prof"/*.profraw || { warn "llvm-profdata merge failed"; return 1; }
  build "-Cprofile-use=$(native "$prof/merged.profdata")" target || { warn "the profile-use build failed"; return 1; }
}

start=$(date +%s)
if [ "$pgo" = --pgo ]; then
  pgo_build || { say "plain release build instead"; build "" target; }
else
  build "" target
fi
# What the build cost, PGO or not, for comparing the two.
say "build of $target${pgo:+ ($pgo)}: $(($(date +%s) - start)) s"

bin=target/$target/release/$exe
[ -f "$bin" ] || { say "no $bin"; exit 1; }

mkdir -p dist
case $target in
  *windows*)
    zip=$PWD/dist/greenlight-$target.zip
    rm -f "$zip"
    # From the binary's own directory, so it is at the archive's root.
    if command -v 7z >/dev/null 2>&1; then
      (cd "target/$target/release" && 7z a -tzip -bd "$(native "$zip")" "$exe" >/dev/null)
    else
      (cd "target/$target/release" && powershell.exe -NoProfile -Command "Compress-Archive -Path '$exe' -DestinationPath '$(native "$zip")'")
    fi
    say "wrote dist/greenlight-$target.zip"
    ;;
  *)
    tar -czf "dist/greenlight-$target.tar.gz" -C "target/$target/release" greenlight
    say "wrote dist/greenlight-$target.tar.gz"
    ;;
esac
