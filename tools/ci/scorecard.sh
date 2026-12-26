#!/usr/bin/env bash
# Stable CLI for local reports and release automation.
set -eu
exec python3 "$(dirname "$0")/scorecard.py" "$@"
