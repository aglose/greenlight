# Prototypes: custom detekt rules to Rust

Throwaway code behind `docs/CONVERT-PLAN.md`, which is in pull request #269. It shows that the
approach works and where it stops. It is **not meant to be merged**: it is based on `63c162a3`
(v0.6.1), has compiler warnings that CI refuses, and the generator needs a rewrite before it ships
(work package D in the plan).

## What is here

| Path | What it is |
|---|---|
| `examples/typegen/` | The generator: reads a rule's Kotlin through source mode's own parser and types, writes Rust, or says why it can't |
| `src/api/psi/` | The API that converted rules are written against. `generated.rs` comes from `facade/` |
| `src/rulesrc/converted.rs`, `src/cli.rs`, `src/config.rs` | A project's own greenlight binary: which Rust stands in for which Kotlin rule, checked by file hash, and the `own-rules` key |
| `src/rulesrc/{eval,ir,lower,admit}.rs`, `src/sem/` | What the generator needs from source mode, and two fixes to it that only run when `ORACLE` is set |
| `convert.py` | Converts rule modules, builds them, and compares the findings of the Rust and the Kotlin |
| `runner/` | The crate `convert.py` builds the converted rules in. `src/kt.rs` holds Kotlin's string, list and regex behaviour |
| `own-binary/` | A small Gradle project that builds its own greenlight, and 14 checks of what happens when the Kotlin, the Rust or the configuration changes |
| `facade/` | Writes `src/api/psi/generated.rs` and `facade.tsv`, the generator's list of members, from source mode's tables and the two detekt jars |
| `rare/` | Kotlin written for this test, to make rules fire that no other input reached |
| `rejected/` | Two approaches that were tried and dropped, as one patch against `63c162a3` |

The rules and code used for the measurements are other people's, so neither they nor the Rust
generated from them are here. `convert.py` writes them to folders that git ignores.

## Run it

Needs `detekt-cli-1.23.8-all.jar` and `detekt-cli-2.0.0-alpha.7-all.jar` in one folder, and
`JAVA_HOME` set to a JDK 21. The first run builds greenlight twice, which takes several minutes.

```bash
# greenlight's own fixture rules, compared over its fixtures: 94 accepted, 53 converted, 51 compile,
# 50 give the same findings as the Kotlin and one never fires
prototypes/convert/convert.py tests/fixtures/rulesrc --jars JARS --over tests/fixtures

# a folder that holds projects with detekt rules, compared over a project's code with a released greenlight
prototypes/convert/convert.py PROJECTS --jars JARS --over APP/src --greenlight "$(which greenlight)"

# the project with its own binary
(cd prototypes/convert/own-binary/sample/greenlight-rules && cargo build --target-dir /tmp/own)
prototypes/convert/own-binary/staleness.sh /tmp/own/debug/greenlight prototypes/convert/own-binary/sample
```

## Results

**What converts.** Of 326 rules in 46 public repositories, source mode accepts 170. The generator was
tuned on those and converts 167. Of published rule sets nobody tuned for:

| | Rules | Accepted by source mode | Converted |
|---|---:|---:|---:|
| Third-party | 199 | 34, of them 31 in Koin | 3, none of them Koin's |
| detekt's own, 1.x and 2.x counted separately | 403 | 33 | 25 (18 different rules) |

It refuses the rest instead of guessing. One of the three third-party rules also has a copy in the 46
repositories.

**On published code of eleven projects.** 6,975 files and 1.8 million lines, 1.56 million of them one
SDK, with every `@Suppress` removed. All 167 converted rules were compared with the Kotlin they came
from, run by source mode with the two fixes:

- 39,361 findings match and none differ, for the rules that both sides ran.
- 69 of the 167 rules fire, 22 of them fewer than ten times. The other 98 found nothing on either
  side, which proves little.
- Source mode, even with the fixes, stops on three rules that the Rust runs to the end. Real detekt
  confirms all 182 of their findings (below). v0.6.1 stops on more: four of the eleven rules of the
  Anthropic SDK.
- One module of 37 rules was too slow for the SDK and was run on the other ten projects only.

**Against real detekt.** Two rule libraries were compiled and run in detekt itself, over the same
eleven projects:

| Rules | detekt | Rust | Extra | Missed |
|---|---:|---:|---:|---:|
| Anthropic, 11 rules (1.23.8) | 1,095 | 989 | 0 | 106 |
| Faire, 23 rules (2.0.0-alpha.7) | 105 | 105 | 0 | 0 |

The 106 missed findings are all in 23 files that source mode skips for detekt 1.x, 21 of them for a
Markdown link in a doc comment. It skips 326 of the SDK's 4,493 files for the same reason.

**Each project's own rules on its own code.** The converted rules of eight of the eleven projects, all
switched on:

| Project | Files | Own rules converted | Findings, `@Suppress` kept | `@Suppress` removed |
|---|---:|---:|---:|---:|
| RevenueCat Purchases | 556 | 3 of 3 | 358 | 361 |
| Anthropic Java SDK | 4,493 | 11 of 20 | 1 | 9 |
| Airwallex | 170 | 1 of 1 | 0 | 0 |
| DivKit | 568 | 1 of 2 | 0 | 0 |
| github-workflows-kt | 87 | 1 of 1 | 0 | 0 |
| LiveKit | 194 | 1 of 1 | 0 | 0, and one missed |
| Corda | 248 | 1 of 1 | 0 | 0 |
| Viaduct | 36 | 1 of 4 | 0 | 0 |

The Rust and the Kotlin agree in every row, and for the Anthropic SDK so does real detekt. The zeros
prove little: Corda's rule needs a `@Test` and Viaduct's a `@StableApi`, and the published code has
neither. LiveKit suppresses its rule once, in a file that source mode skips for a Markdown link.

The code is each project's latest published source jar, mostly one module, without tests. The rules
come from the repository, so the two can be some commits apart.

## Known limits

- **What source mode refuses is not converted.** That is the main limit, as the first table shows.
- **Speed can be bad.** One module of 37 rules takes 9 to 10 s on 194 files in Rust, and about 7 s from
  the Kotlin. Its rules look up every import's name for each call, and `Q::fq_of` works it out anew
  each time.
- Two of greenlight's own fixture rules convert to Rust that does not compile (a shared object that
  changes). `convert.py` leaves such rules out and lists them.
- Not tested: a whole switch in a real repository with its own `detekt.yml`, excludes, baseline and
  Gradle build; real detekt over the rules of the other projects; the projects' test code and
  unpublished modules.

## The rejected approaches

- **Rust that calls the interpreter's runtime** (`examples/kt2rs.rs`, `src/rulesrc/{codegen,rt}.rs`).
  Its findings were exact, but it is no faster than the Kotlin, hard to maintain by hand, and breaks
  when the interpreter changes.
- **Compiled plugins and a lock file** (`src/plugin_lock.rs`), in place of the project's own binary.
  A greenlight upgrade or any edit in the rule module turned the Rust off, and the static musl build
  can't load plugins.
