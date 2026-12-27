# HomeSafe source check

HomeSafe runs the action with its default `greenlight check` arguments. Measure the whole
process from launch through exit, including baseline loading and output. The timed command
uses each revision's unchanged configuration, with no JVM or Gradle model. This excludes
installation, queueing and the separate Gradle lint job.

On each Greenlight pull request, the HomeSafe source checks workflow replays seven consecutive
public HomeSafe merges on Ubuntu 24.04. The baseline is the checksum-verified v0.5.1 release
pinned by those revisions. To reproduce a PR run from a Greenlight checkout with a HomeSafe
clone containing those commits, use

```sh
CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_OPT_LEVEL=2 \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=64 cargo build --release --locked --bin greenlight
GREENLIGHT_VERSION=v0.5.1 GREENLIGHT_INSTALL_DIR="$PWD/target/base" sh scripts/install.sh
python3 bench/homesafe/check.py --repo /path/to/HomeSafe --base target/base/greenlight \
    --candidate target/release/greenlight --stop-when-decided --json target/homesafe.json
```

To check a new HomeSafe PR, use its merge checkout as `--repo` and add
`--current-pr "$PR_NUMBER"`. This mode reads the checkout's committed HEAD. Both modes
use `git archive` in fresh temporary directories and leave the clone untouched.

PRs use an optimized build with local thin LTO to reduce compile time. It can differ in speed
from the shipped binary. A manual workflow run uses the unmodified release profile and all 32
pairs. Reproduce that run with `cargo build --release --locked` and omit `--stop-when-decided`.

Each revision must produce the same nonempty, byte-identical JSON report with its baseline
disabled, then the same successful default output. Each measured round runs both binaries
back to back, alternating which goes first and rotating snapshot order. The JSON records the
round budget, each observed pair in nanoseconds, the source SHA, versions and unfiltered
diagnostics digest. The median candidate/base ratio must be at most 0.80 **on every revision**.

With `--stop-when-decided`, each revision stops independently after a balanced block of two
rounds if a strict majority of the entire budget has already passed or failed. For 32 pairs,
17 votes on one side put both middle ratios on that side for every possible remaining sample.
A 16–16 split needs all 32 pairs and uses the average of the two middle ratios. Savings and
median times describe only the measured pairs. The quotient of the two median wall times can
differ from the paired median. Use full runs for trend comparisons.

A failed command, changed output or a single slow PR fails the job. Future PRs need their
own measurements.
