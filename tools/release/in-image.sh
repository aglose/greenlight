#!/bin/sh
# Runs a command of a release leg inside a container image, with this machine's Rust toolchain
# (.github/workflows/release.yml: the *-linux-gnu legs build in manylinux_2_28, for its glibc 2.28):
#
#   tools/release/in-image.sh IMAGE COMMAND [ARGUMENT...]
#
# The checkout, RUSTUP_HOME and CARGO_HOME are mounted at their own paths, so the command sees the
# paths it would see outside. The image's own compiler and linker are used, found by its own PATH.
# The variables of a release build are passed on. Needs `docker` and rustup. The command runs as the
# image's user, root: what it writes to target/ and dist/ then belongs to root.
#
# Not a job container: that would leave the leg without docker, for check-containers.sh.
set -eu

[ $# -ge 2 ] || { echo "usage: $0 IMAGE COMMAND [ARGUMENT...]" >&2; exit 2; }
image=$1
shift
root=$(cd "$(dirname "$0")/../.." && pwd)
rustup=${RUSTUP_HOME:-$HOME/.rustup}
cargo=${CARGO_HOME:-$HOME/.cargo}

pass=
for name in $(env | sed -n 's/^\(CARGO_INCREMENTAL\|CARGO_PROFILE_[A-Z_]*\|RUSTUP_TOOLCHAIN\|GITHUB_ACTIONS\|GREENLIGHT_[A-Z_]*\|GLIBC_FLOOR\|RUSTFLAGS\)=.*/\1/p'); do
  pass="$pass -e $name"
done

# shellcheck disable=SC2016,SC2086 # expanded in the container; $pass is a list of flags
exec docker run --rm -v "$root:$root" -v "$rustup:$rustup" -v "$cargo:$cargo" -w "$root" \
  -e "RUSTUP_HOME=$rustup" -e "CARGO_HOME=$cargo" $pass \
  "$image" sh -c 'PATH="$CARGO_HOME/bin:$PATH"; export PATH; exec "$@"' sh "$@"
