#!/usr/bin/env bash
# The Marketplace verifier takes a certificate file. Keep both PEMs outside
# the checkout and pass only paths to the Gradle tasks.
set -euo pipefail
: "${JETBRAINS_CERTIFICATE_CHAIN:?missing signing certificate}"
: "${JETBRAINS_PRIVATE_KEY:?missing signing key}"
umask 077
signing=$(mktemp -d)
trap 'rm -rf "$signing"' EXIT
export JETBRAINS_CERTIFICATE_FILE="$signing/chain.pem"
export JETBRAINS_KEY_FILE="$signing/key.pem"
printf '%s\n' "$JETBRAINS_CERTIFICATE_CHAIN" > "$JETBRAINS_CERTIFICATE_FILE"
printf '%s\n' "$JETBRAINS_PRIVATE_KEY" > "$JETBRAINS_KEY_FILE"
unset JETBRAINS_CERTIFICATE_CHAIN JETBRAINS_PRIVATE_KEY
./gradlew --no-configuration-cache "$@"
