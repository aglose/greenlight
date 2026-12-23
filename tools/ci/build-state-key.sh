#!/bin/sh
# Prints `key=...`: the cache key, but for the commit, of rustc's incremental build state in
# .github/workflows/ci.yml, which says how it is used. rustc can use a state only with the same
# toolchain, and only for the same version of the crate (Cargo makes it part of the crate's id).
set -eu
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
[ -n "$version" ]
toolchain=$(rustc -vV)
echo "key=build-state-v4-$(uname -s)-$(uname -m)-$version-$(printf '%s' "$toolchain" | cksum | cut -d' ' -f1)"
