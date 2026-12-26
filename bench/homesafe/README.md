# HomeSafe source check

HomeSafe runs the action with its default `greenlight check` arguments. Measure the whole
process from launch through exit, including baseline loading and output. The timed command
uses each revision's unchanged configuration, with no JVM or Gradle model. This excludes
installation, queueing and the separate Gradle lint job.

On each Greenlight pull request, the HomeSafe source checks workflow replays seven consecutive
public HomeSafe merges on Ubuntu 24.04. The baseline is the checksum-verified v0.5.1 release
pinned by those revisions. To run locally from a Greenlight checkout with a HomeSafe clone
containing those commits, use

```sh
cargo build --release --locked
GREENLIGHT_VERSION=v0.5.1 GREENLIGHT_INSTALL_DIR="$PWD/target/base" sh scripts/install.sh
python3 bench/homesafe/check.py --repo /path/to/HomeSafe --base target/base/greenlight \
    --candidate target/release/greenlight --json target/homesafe.json
```

To check a new HomeSafe PR, use its merge checkout as `--repo` and add
`--current-pr "$PR_NUMBER"`. This mode reads the checkout's committed HEAD. Both modes
use `git archive` in fresh temporary directories and leave the clone untouched.

Each revision must produce the same nonempty, byte-identical JSON report with its baseline
disabled, then the same successful default output. Each of 32 measured rounds runs both
binaries back to back, alternating which goes first and rotating snapshot order. The JSON
records each pair in nanoseconds, the source SHA, versions and unfiltered diagnostics digest.
The median of the 32 candidate/base ratios must be at most 0.80 **on every revision**.
The two median wall times are descriptive. Their quotient can differ from the paired median.
A failed command, changed output or a single slow PR fails the job. Future PRs need their
own measurements.
