# Differential gate for detekt 1.x rule modules

The 2.x rule modules are checked against real detekt end to end (`tests/rulesrc.rs` cases, the
probes). This is the same gate for the 1.x ones (detekt 1.23.8, Kotlin 2.0.21's compiler, the
`io.gitlab.arturbosch.detekt.api` API): every corpus module with at least one admitted 1.x rule is
run by real detekt and by greenlight over the same Kotlin, and the findings are compared. The rule
is the project's: greenlight must never report what detekt does not (an EXTRA finding is a release
blocker); a finding it misses is a fidelity gap (`docs/KNOWN-GAPS.md` style), not a blocker.

Scope: this run was made on the table that admitted 93 of 325 corpus rules. The release admits 170
(`CORPUS-PARTITION.md`); the 77 added after this run are covered by the end-to-end cases and the
probes, and the corpus-scale comparison below has not been repeated for them.

Result of the recorded run (greenlight at the commit that adds this file): **0 EXTRA findings over
16 modules, 64 admitted rules, ~39,000 Kotlin files plus each module's own test snippets**; and the
1.x view now models 99.5% of the files of that corpus instead of 94.1% (Element X: 99.7%, from
96.3%), by a port of the 1.x KDoc lexer that is token-for-token equal to the compiler's on about 1.9M
comments.

## Method

For each module (`common.py modules()`: the corpus repositories' `rules --sources --json` with every
rule switched on, those whose `api` is `1.x` and `runs`):

1. **Compile** the module's rules (`h.py compile`) with detekt 1.23.8's embedded Kotlin compiler
   (`K2JVMCompiler`, 15 modules) or, for `santimattius/structured-coroutines` (it needs Kotlin
   2.2), `kotlinc` 2.2 against the 1.23.8 jar; the resources (`META-INF/services`) go into the same
   jar.
2. **Run real detekt 1.23.8** (`h.py detekt`) with `--plugins <that jar> --disable-default-rulesets
   --config <yml enabling every admitted rule, default options>` and `--report xml:`, once over each
   input below, then again with `--create-baseline` (1.x signatures are `Rule:File.kt$signature`).
3. **Run greenlight** (`cmp.py`) with `[detekt] rule-sources = ["<module>"]`, the same config,
   `--only <the admitted ids>`, `--no-baseline`, over the same files.
4. **Compare** `(file, line, column, rule, message)` multisets: *both*, *missed* (detekt only) and
   *EXTRA* (greenlight only). Every miss is attributed (the file's 1.x view is not modelled; a
   `/build/` path, which greenlight excludes by default; a compiler error, where detekt still
   reports and greenlight skips the file; or unexplained: a rule that stopped at run time). Detekt's
   XML is parsed as text: an XML parser turns a newline inside a message attribute into a space.
5. **Baselines**: detekt's baseline is imported by `greenlight baseline --import`; every finding
   greenlight reports must be matched by an entry (`holding` is the number of findings the matched
   entries hold).

Inputs:

- (a) `trees/`: Element X (6,113 files), plus the other Kotlin trees available locally (the corpus
  itself, this repository's `tests/`, the detekt 1.x fixtures, several Android apps; 39,376 files
  in all), built by `mktrees.sh`.
- (b) `snips/`: each module's own test snippets, extracted with `tools/types/mkfixture.py`
  (`snips.py`), 1,014 files.

One tree needed an exclusion on both sides: the ~70 files of `anthropic-sdk-java` with a
`companion { }` block, which is a compiler error in 1.23.8 and crashes detekt's run for that module
("Error building function signature").

## Results

`both / missed / EXTRA` per module and input (the full table; every EXTRA column is 0):

| module | input | detekt | greenlight | both | missed | EXTRA | baseline matched/read |
|---|---|---:|---:|---:|---:|---:|---:|
| PrimalHQ primal-android-app | trees | 7545 | 7515 | 7515 | 30 | 0 | 4401/4419 |
| ProtonMail android-mail | trees | 432 | 432 | 432 | 0 | 0 | 425/425 |
| ProtonMail android-mail | snips | 1 | 1 | 1 | 0 | 0 | 1/1 |
| RevenueCat purchases-android | trees | 4893 | 4516 | 4516 | 377 | 0 | 3490/3557 |
| RevenueCat purchases-android | snips | 9 | 9 | 9 | 0 | 0 | 9/9 |
| bitwarden android | trees | 0 | 0 | 0 | 0 | 0 | - |
| bitwarden android | snips | 3 | 3 | 3 | 0 | 0 | 3/3 |
| detekt custom-rule-template | trees | 725 | 634 | 634 | 91 | 0 | 393/418 |
| detekt custom-rule-template | snips | 1 | 1 | 1 | 0 | 0 | 1/1 |
| hbmartin hbmartin-detekt-rules | trees | 5799 | 4895 | 4895 | 904 | 0 | 1751/2000 |
| hbmartin hbmartin-detekt-rules | snips | 20 | 20 | 20 | 0 | 0 | 16/16 |
| anthropics anthropic-sdk-java | trees | 11544 | 6550 | 6550 | 4994 | 0 | 6060/10878 |
| anthropics anthropic-sdk-java | snips | 12 | 9 | 9 | 3 | 0 | 9/12 |
| livekit client-sdk-android | trees | 45 | 43 | 43 | 2 | 0 | 43/45 |
| livekit client-sdk-android | snips | 6 | 6 | 6 | 0 | 0 | 6/6 |
| mapbox mapbox-search-android | trees | 267 | 267 | 267 | 0 | 0 | 255/255 |
| mozilla-firefox (detekt) | trees | 36931 | 33642 | 33642 | 3289 | 0 | 24265/26229 |
| mozilla-firefox (detekt) | snips | 114 | 108 | 108 | 6 | 0 | 75/77 |
| mozilla-firefox (mozilla-detekt-rules) | trees | 245 | 243 | 243 | 2 | 0 | 241/243 |
| mozilla-firefox (mozilla-detekt-rules) | snips | 0 | 0 | 0 | 0 | 0 | - |
| santimattius structured-coroutines | snips | 190 | 184 | 184 | 6 | 0 | 161/166 |
| santimattius structured-coroutines | trees (subsets) | 852 | 846 | 846 | 6 | 0 | 729/- |
| tangem tangem-app-android | trees | 7399 | 7340 | 7340 | 59 | 0 | 6857/6874 |
| torlando-tech columba | trees | 8402 | 8372 | 8372 | 30 | 0 | 8088/8118 |
| torlando-tech columba | snips | 13 | 8 | 8 | 5 | 0 | 8/13 |
| typesafegithub github-workflows-kt | trees | 2940 | 2570 | 2570 | 370 | 0 | 1636/1695 |
| typesafegithub github-workflows-kt | snips | 1 | 1 | 1 | 0 | 0 | 1/1 |
| woocommerce woocommerce-android | trees | 0 | 0 | 0 | 0 | 0 | - |
| woocommerce woocommerce-android | snips | 5 | 5 | 5 | 0 | 0 | 5/5 |

Santimattius (29 rules) is slow in the interpreter over the whole 39,000-file tree (it had not
finished after half an hour of CPU on a loaded machine), so its tree row is the sum of four
subsets compared separately (`SUB=corpus`, `happyapp`, `alkaa`, `homesafe`: 4,579 files, detekt's
findings filtered to the same files; the miss is five files with a `$$` string and one
`RedundantLaunchInCoroutineScope` stop); its snippets run is complete. Per-file cost of that module
is worth a look (`rules --sources` timing), but it is not a fidelity matter.

The baseline column is greenlight's side of the import: every finding greenlight holds was matched
by a detekt baseline entry; the unmatched entries are the missed findings.

### Why findings are missed (never reported extra)

- **`/build/` directories** (mozilla 1,792, hbmartin 814): greenlight skips them by default even with
  `exclude = []`; the copied trees contain generated sources.
- **Files with compiler errors** (1.x's compiler rejects them and the view marks them `errors`, so
  source rules skip them; detekt still reports on the PSI it has): mozilla 1,077, github-workflows-kt
  309, RevenueCat 313, and a few in the others. Under-reporting only.
- **Unmodelled 1.x constructs** (the view skips the file): `[text](url)` in a doc comment (65 files
  of the 39,376; modelled since this run), a `$$` string with a `$` in it (55), a fence on a doc
  comment's last line (a handful), `companion { }`-like compiler errors (63 "other").
- **Rules that stop at run time** (all of that rule's findings are dropped and a warning printed;
  nothing is over-reported):
  - `anthropics` `TestClassMustBeInternal` and `BuilderNullablePrimitiveSetterMissingUnboxedOverload`
    stop with `NullPointerException (.orEmpty() on null)` on `body?.declarations.orEmpty()`: the
    interpreter cannot tell, for a null receiver, which `orEmpty` (list, string, ...) the compiler
    chose, so it refuses to guess. Most of the 4,994 missed findings are these two rules.
  - `mozilla` `ClassAcronymCasing` stops on `String.getOrNull(Int)` (no row; 225 missed).
  - `columba` `StateFlowPollingLoop` stops on `KtWhileExpression.condition` (no property).
  - `santimattius` `RedundantLaunchInCoroutineScope` stops on `TextRange.contains(Int)`.

None of this is a blocker; the first two stops are worth a row each (`docs/KNOWN-GAPS.md`).
The last three rows are proven since (`docs/RULESRC.md` section 16): `CharSequence.getOrNull`,
`TextRange.contains` (both forms) and `KtWhileExpressionBase.condition`.

## EXTRA findings

None. No fix to the rule interpreter was needed. The release blockers this gate looked for would have
been constructs where the 1.x view is inexact; the walk and KDoc work below closes the ones that
the corpus reached.

## The 1.x PSI skips, and the KDoc port

Before this change the 1.x view refused a file whenever one of its doc comments had a backtick, a
`~~~` fence or `](` (2.x's lexer treats a backtick as a code span; 1.x's does not), or a literal
`$$`. `kotlin::kdoc::tokens_v1` now lexes comments as Kotlin 2.0.21's `KDocLexer` does:

- a backtick or tilde is text, there are no code spans; `\` escapes only `[` and `]`; no backtick
  identifiers in links; a link or qualified name is `{ALPHA}({ALPHA}|{DIGIT}|".")*`; parentheses are
  text;
- an indent (four or more spaces, or tabs only) starts an indented code block at the start of the
  contents with no paragraph condition, and is absorbed into the `*/`, `[link]` or `\[` that follows;
  white space before a line break is `WHITE_SPACE`;
- a fence (three backticks or tildes) anywhere in the contents starts a code block and the rest of
  its line (up to a line terminator, `.*`) is one text token; three backticks or tildes alone on a
  code line close any block (the closing fence is not matched to the opening one); a fence not at
  the start of a line is still a fence.

- `[text](url)` is one `KDOC_MARKDOWN_INLINE_LINK` token, `"[" [^\[]* "](" [^)]* ")"` with the longest
  match: it runs to the first `)` after the last `](` before the next `[`, over line breaks and
  their asterisks too, and takes an indent before it as a `[link]` does. Right after a tag's name
  there is none: `@see [text](url)` is a link `[text]` and text.

`kdoc::v1_lexable` still refuses a fence whose line ends at anything but a line feed or carriage
return (a `\f`, `\v`, NEL, LS or PS ends the `.*` and the following state was not modelled), or at
the comment's end.

The PSI shape facts found by the real-file walk comparison (also `build.rs`): a setter's
`VALUE_PARAMETER_LIST` holds only the parameter, with the parentheses and the trivia siblings in the
accessor; `context(...)` is a direct child of the declaration, followed by a `MODIFIER_LIST` of the
other modifiers; a `$$` literal template entry is cut differently and stays unmodelled.

### Evidence

- **Token equality** (`kdoc_v1_tokens_equal_the_compilers`, `kdoc/dumpall.py` + `KDocDump.java`
  = the real `KDocLexer`): 34,655 of 34,967 distinct comments of the 39,376 files are lexable and
  equal (312 refused); plus about 1.9M fuzzed comments (`kdoc/fuzz.py`: mutated real comments, synthetic
  ones from fragments with fences, backticks, tabs, indents, `\f`, and character soup; seeds 11-13
  and 21-25), 0 differences each. Inline links came later: about 81,000 distinct comments of three
  trees and 823,000 fuzzed ones, 671 and some 50,000 such links in them, 0 different.
- **PSI equality on real files** (`v1_walk_of_real_files_equals_the_compiler`, 4,682 files chosen
  from the corpus and Element X with the constructs concerned): 4,392 equal, 114 unmodelled, 176
  with compiler errors, **0 different** (before the fence port: 4,184 / 322 / 176 / 0). The same on
  451 files with a `](` in a doc comment, once links were lexed: 445 equal, 3 unmodelled, 3 with
  compiler errors, 0 different.
- Fixtures `tests/fixtures/rulesrc/walk/v1_kdoc_accessors`, `v1_kdoc_links` and `v1_kdoc_fences`,
  with goldens made by `psi-walk.sh` and `members-dump.sh` on 1.23.8. (`v1_kdoc_fences` had 1.x
  goldens only: greenlight's 2.x view did not model a line of a code span without a leading
  asterisk, which the 2.x lexer makes `BAD_CHARACTER` leaves of the section and the 2.x compiler
  accepts. v0.3.0 models them (`psi/doc.rs`), proven by the case's 2.x walk golden
  `v1_kdoc_fences.walk`.)

### Files the 1.x view skips (`v1_skips_in_a_tree`, files skipped by 1.x only)

| tree | files | before | after |
|---|---:|---:|---:|
| Element X | 6,113 | 225 (3.7%) | 18 (0.3%) |
| all trees | 39,376 | 2,333 (5.9%) | 205 (0.5%) |

(Remaining: 65 `](`, 55 `$$`, 63 other, 22 combinations; 1,069 files have compiler errors in both
generations.) The 18 Element X files are 8 `$$`, 8 `](`, one of each combined.

## Corpus partition

Re-run after these changes (`CORPUS-PARTITION.md`): unchanged, **93 of 325 rules admitted (28.6%)**,
179 language-only. The 1.x view's fidelity does not change what admission accepts.

## How to re-run

```sh
export GL_DIFF_WORK=/some/scratch/dir      # default target/differential-1x
export GL_CORPUS=~/scratch/detekt-custom-corpus
cargo build --release
D=tools/rulesrc/differential-1x
python3 -I $D/common.py --refresh          # the module list (rules --sources --json, all rules on)
$D/mktrees.sh ex=~/scratch/element-x-android corpus=$GL_CORPUS gltests=tests ...
python3 -I $D/snips.py                     # each module's test snippets
python3 -I $D/h.py all                     # compile, config, real detekt (trees, snips)
# lists of files the 1.x view skips, for the attribution of misses:
GL_TREE=$GL_DIFF_WORK/trees GL_LIST=$GL_DIFF_WORK/all-v1-skips.txt \
  cargo test --release --test rulesrc_psi v1_skips_in_a_tree -- --ignored --nocapture
GL_TREE=$GL_DIFF_WORK/snips GL_LIST=$GL_DIFF_WORK/snips-v1-skips.txt \
  cargo test --release --test rulesrc_psi v1_skips_in_a_tree -- --ignored --nocapture
python3 -I $D/cmp.py                       # EXTRA must be 0 everywhere; SUB=ex restricts to trees/ex
```

The KDoc lexer check:

```sh
GL_TREE=<dir> GL_OUT=records.txt cargo test --release --test rulesrc_psi kdoc_comments_of_a_tree -- --ignored
python3 -I $D/kdoc/dumpall.py 1.23.8 records.txt records.oracle
GL_RECORDS=records.txt GL_ORACLE=records.oracle GL_DIFF_OUT=records.diff \
  cargo test --release --test rulesrc_psi kdoc_v1_tokens -- --ignored --nocapture
GL_KDOC_RECORDS=records.txt python3 -I $D/kdoc/fuzz.py SEED COUNT fz.txt   # then the same with fz.txt
```

The PSI walk of real files: `psi-walk.sh --version 1.23.8 --out DIR FILES...` for a directory of
`NNNNN.kt` copies, then `GL_WALKSET=<dir> GL_WALKOUT=DIR GL_UNMODELLED_OUT=file cargo test --release
--test rulesrc_psi v1_walk_of_real_files -- --ignored --nocapture`.

## Caveats

- The comparison is only as good as its inputs: findings need code that triggers the rules. Rules
  whose triggers are absent from these trees (bitwarden, woocommerce: 0 findings over the trees) are
  checked on their own snippets only.
- Greenlight's findings are a subset of detekt's by design where it refuses; the missed ones are
  listed above. In particular a rule stopped at run time reports nothing for the whole run.
- `airbnb/viaduct` has one admitted 1.x rule in the corpus partition but its provider is registered
  nowhere (no services file), so neither detekt nor greenlight loads it; it is outside the gate
  (the gate has 64 rules; the partition's 93 admitted include it).
- Inline links (`](`) were refused in this run (65 files of 39,376). They are modelled since.
