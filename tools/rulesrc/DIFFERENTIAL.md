# Differential gate: admitted source rules against the real detekt, at scale

Branch `v030/e3-diff2`, on top of `v0.3.0` (`7c7658c0`). The gate for v0.3.0's source-rule
execution: for every corpus module with an admitted rule, the real detekt (compiled rule module,
real compiler, real baseline writer) and greenlight (`rule-sources`, the interpreter) run only that
module's admitted rules over the same files, and every finding and every baseline signature is
compared. The absolute rule: **greenlight never reports what the real detekt does not**. An
`extra` is a release blocker; a miss is allowed (greenlight skips or stops where it is not sure).

Scope: this run was made on the table that admitted 93 of 325 corpus rules. The release admits 170
(`CORPUS-PARTITION.md`); the 77 added after this run are covered by the end-to-end cases and the
probes, and the corpus-scale comparison below has not been repeated for them.

Result: **0 extra findings, 0 severity differences, 0 unexplained baseline entries** over 2.x
modules (the gate) and over the 1.x modules (a bonus), after fixing five differences the run found
(section 4).

## 1. What was compared

### Modules

Every corpus module with at least one admitted rule (`tools/rulesrc/CORPUS-PARTITION.md`: 93 of
325 rules). Real detekt is `detekt-cli` 2.0.0-alpha.7 (alpha.5 for Faire, whose rules use an API
alpha.7 removed) for 2.x modules and 1.23.8 for 1.x ones, with `--disable-default-rulesets` and a
`detekt.yml` that switches on only the module's admitted rules (default options).

| 2.x module | admitted rules | built |
|---|---|---|
| AChep keyguard `detektRules` | NativeIdentifierName | alpha.7 |
| Faire `src` | DoNotNameCompanionObject, NoDuplicateKeysInMapOf, NoExtensionFunctionOnNullableReceiver, NoNullableLambdaWithDefaultNull | alpha.5 |
| MartinStyk apk-analyzer `build-logic/detekt-rules` | NoKtlintSuppression, ViewModelContract, MutableFlowExposure, NoChainedCombine, ApiModuleContents, ImplVisibility, ImplModuleVisibility, SingletonRepositoryBinding, PreviewShape, PreviewPresence, NoRawColor | alpha.7 |
| SkyHanni `detekt` | AvoidBritishSpelling | alpha.7, pruned |
| element-x-android `tests/detekt-rules` | RunCatchingNotAllowed, ByPreferencesDataStoreNotAllowed | alpha.7 |
| jonapoul aktual `detekt-rules` | SetMainDispatcher, StringPropName | alpha.7, pruned |
| kakao prevue `tools/lint/rules` | FileLength | alpha.7 |
| proto-at-block bitkey `app/gradle/detekt-rules` | MissingFeatureFlagInList, NoFocusedKotestTests, NoKotlinResult, NoServiceImportInDao, NoUnrememberedCollectAsState, RedundantStartupWithForegroundEvent | alpha.7 |

8 modules, 28 rules. All 28 rules reported at least one real finding somewhere, so each was
exercised. "Pruned": the module does not compile whole against the detekt jar (a missing
`AutoService`, an Analysis API newer than the jar); the files with errors and every provider were
dropped, an `AutoService` stub was added and a generated provider registers exactly the admitted
rules (same ids, same set). The rule classes are the module's own.

1.x bonus: 16 modules (woocommerce does not compile), 64 admitted rules, `detekt-cli` 1.23.8
(section 6).

### Inputs

| input | files | what |
|---|---:|---|
| `elementx` | 4760 | a scratch copy of the Element X Android sources (`.kt`, `.kts`) |
| `fixtures` | 8610 at first, 8607 in the final comparisons | greenlight's own `tests/fixtures`: detekt's, ktlint's and lint's adversarial cases, the parser corpus |
| `local` | 2929 | other Kotlin trees on this machine (HomeSafe, alkaa, HappyApp, workoutApp, GoogleSignIn, the corpus's own `.kt`) |
| `snippets` | 1 to 371 per module | the module's own test snippets (`"""..."""` bodies) extracted to files, as `tools/types/mkfixture.py` does: keyguard 88, Faire 371, apk-analyzer 94, aktual 45, bitkey 54, element-x 1; SkyHanni and prevue have none |
| `snippets-all` | 650 | every module's snippets together |

Real detekt fails the whole run on some files (`IllegalStateException: Analyzing X led to an
exception`, from `buildFunctionSignature`; `--excludes` does not skip them). The harness moves
such a file out of the shared input (34 files by the end: 9 of Element X, 22 of the fixtures, 3
snippets; 24 of them during the 2.x runs) and runs again, so both tools see the same files. A cached report that names a file moved since
is filtered to the files still there.

### Compared

Per run: the multiset of (file, line, column, rule, message) of the checkstyle report against
greenlight's JSON, and the severities. The real report is read through an XML parser, which turns a
raw newline or tab in a message into a space, so greenlight's messages get the same treatment.
Then the baseline: real detekt makes `--create-baseline` over the same input, and `greenlight
baseline --import` of it must match every entry whose finding greenlight reports; each entry it
does not match must be explained by a missed finding of the same rule in a file of that name
(`baseline_check.py`).

## 2. Result: 2.x modules (the gate)

Final binary (release build of this branch), real detekt results from the full run.

| input | files | real | greenlight | extra | missed | baseline entries | matched |
|---|---:|---:|---:|---:|---:|---:|---:|
| elementx | 4760 | 16188 | 16186 | 0 | 2 | 15950 | 15948 |
| fixtures | 8607 | 89463 | 80368 | 0 | 9095 | 47899 | 42526 |
| local | 2929 | 17134 | 16499 | 0 | 635 | 16460 | 15826 |
| snippets (6 modules) | | 307 | 295 | 0 | 12 | 298 | 286 |
| snippets-all | 650 | 1696 | 1611 | 0 | 85 | 1304 | 1241 |
| **total (38 runs)** | | **124788** | **114959** | **0** | **9829** | **81911** | **75827** |

Per module (all inputs):

| module | real | greenlight | extra | missed | detekt time | greenlight time |
|---|---:|---:|---:|---:|---:|---:|
| keyguard | 1018 | 1007 | 0 | 11 | 32.1 s | 1.35 s |
| Faire | 507 | 471 | 0 | 36 | 43.2 s | 1.21 s |
| apk-analyzer | 122376 | 112610 | 0 | 9766 | 44.1 s | 11.97 s |
| SkyHanni | 20 | 20 | 0 | 0 | 29.4 s | 0.78 s |
| element-x | 318 | 317 | 0 | 1 | 31.9 s | 0.75 s |
| aktual | 48 | 48 | 0 | 0 | 31.5 s | 0.89 s |
| prevue | 425 | 410 | 0 | 15 | 30.8 s | 2.38 s |
| bitkey | 76 | 76 | 0 | 0 | 36.7 s | 1.48 s |

17 of the 28 rules match exactly in total; the others have only the misses below.
Baseline: 81911 entries of the real baselines, 75827 matched, 6084 not, **0 unexplained**: every
one belongs to a (file name, rule) with a missed finding.

### Misses, with causes (all 9829 classified)

No miss is unexplained. Each one is a file greenlight does not run source rules on, or a rule it
stops (all of that rule's findings dropped, one warning), by design: unsure means silent.

| cause | misses | where |
|---|---:|---|
| the file has a syntax error in greenlight's tree (source rules skip it): detekt's adversarial fixtures | 6741 | apk-analyzer: fixtures 6600, snippets-all 77, elementx 2, snippets 3; Faire 36; keyguard 11; prevue 12 |
| the view is not modelled, or the compiler rejects the file (a KDoc link `[pkg.]name` that ktlint's compiler refuses, `companion {}` blocks, a `.kts` with an unmodelled form) | 2431 | apk-analyzer: fixtures 2425, local 2; element-x local 1 (Columba `ResResolver.kt`); prevue 3 |
| run-time stop of `ViewModelContract` (apk-analyzer): `klass.body?.declarations.orEmpty()` at `ViewModelContract.kt:31`: `orEmpty()` on a null of unknown static type (List or String?) | 657 | fixtures 9, local 632, snippets 8, snippets-all 8 (all of the rule's real findings, 657) |

The stop is a documented design decision (`docs/KNOWN-GAPS.md`): admission does not type
receivers, so `null.orEmpty()` cannot choose between `""` and an empty list. It would be exact for
`x?.declarations.orEmpty()` (a PSI member typed `List`), but a rule's own class could hold a
`String` `declarations`; the value is not typed, so greenlight stops. Two other nulls are typed: a PSI
element's `name` (item 5 below), and a safe standard-library `let` whose body is a single string
literal or template (`x?.let { "…" }.orEmpty()` is `""`). Where the module declares a `let` of its
own (a function, a property, a local, a parameter or an import alias) the call is that one, and
greenlight refuses the rule instead. Case `string-let`. Since v0.3.4 the same holds for every
extension call `x.f(…)` that a local, a parameter or a property of an extension function type
named `f`, or an import aliased to `f`, shadows (#171).

### Timings

`detekt` is a JVM start plus the compiler and the rules: 279.6 s over the 38 runs (mean 10.1 s on
Element X, 9.9 s on the fixtures, 11.0 s on the local trees, 1.8 s on snippets). Greenlight: 20.8 s
over the same runs (0.93 s, 0.39 s, 1.23 s, 0.02 s). The machine was loaded by other work while
these ran, so read the ratio, not the seconds. A rerun against the cached detekt reports took
13.7 s of greenlight time in total.

## 3. Reproduce

```sh
cargo build --release
export GL_REPO=$PWD GL_DIFF_DIR=/path/to/scratch/diff2 GL_DETEKT_JARS=/path/to/detekt-cli/jars
cd tools/rulesrc/differential
python3 enumerate_mods.py              # admitted.json: the admitted rules of the corpus
python3 build_modules.py 2.x           # work/<module>/plugin-<ver>.jar (real compiler); 1.x likewise
sh mkinputs.sh && python3 mksnippets.py
python3 run_diff.py --api 2.x          # results/<module>/<input>.json ; --cached reuses detekt's reports
python3 analyze2.py                    # classifies every miss
python3 baseline_check.py              # every unmatched baseline entry explained by a miss
```

Needs the jars (`tools/rulesrc/fetch.sh`), a JDK 21, `kotlinc`, and the corpus at
`~/scratch/detekt-custom-corpus` (read-only). The scripts keep their state under `GL_DIFF_DIR`;
nothing of the corpus or of Element X is committed.

## 4. Differences found and fixed

Every one was found as an extra (a finding or a baseline signature real detekt does not make) or
as a run-time stop that turned a match into a miss; each has a regression case from a minimal
reproduction of our own (`tests/fixtures/rulesrc/diff2-*`, goldens from the real detekt with
`tools/rulesrc/oracle.sh`, 2.0.0-alpha.7 and alpha.5) or a unit test.

1. **Unnamed companion object names** (`psi/members.rs`): an unnamed `companion object` has the
   name `Companion` only in a class body; at top level or in a block its name is null. Greenlight
   said `Companion` everywhere. Case `diff2-psi-names`.
2. **Script names** (`psi/members.rs`): `KtScript.name` is `NameUtils.getScriptNameForFile`
   (`1st.kts` is `_1st`, `my-script.kts` is `My_script`, `ß` gives `SS`), checked against the
   compiler on 19 file names. Case `diff2-psi-names`.
3. **Script signatures** (`run.rs`): a finding on a `KtScript` is signed with the script's whole
   text, as detekt does; greenlight signed it empty, so a real baseline would not have held it.
4. **`report(element, message)`** (`detekt/rows.rs`): 2.x's `Rule.report` takes a `Finding` only;
   a project's extension `fun Rule.report(element, message)` was shadowed by the row and stopped
   the rule (apk-analyzer, hundreds of findings). The 2-argument row is 1.x's only. Case
   `diff2-ext-report`.
5. **Scope functions on a null receiver, `name.orEmpty()` of a PSI element** (`eval.rs`):
   `x?.y.let { }`, `also`, `apply`, `run`, `takeIf`, `takeUnless` are valid Kotlin on a null, and
   an unnamed element's `name.orEmpty()` is `""`; both stopped the rule. Case `diff2-null-let`.

Found by the 1.x bonus runs (baseline signatures that detekt 1.23.8 makes differently):

6. **A 1.x file that starts with a byte order mark** (`psi/build.rs`): the 1.23.8 CLI hands the
   compiler the text with the mark in it, so the file has no package (baseline signature
   `.Bom.kt`) where 2.x strips it. The 1.x view is not modelled for such a file (skipped). The 2.x
   behaviour is pinned by case `diff2-bom`; the 1.x skip by `psi_view_of_a_1x_file_with_a_bom_is_skipped`.
7. **A 1.x file with `context(name: Type)`** (`psi/build.rs`): Kotlin 2.2 syntax that 1.23.8's
   compiler (2.0) parses with an error and signs without the context list; skipped for 1.x
   (`psi_view_of_a_1x_file_with_context_parameters_is_skipped`).
8. **`greenlight baseline --import` and a `$` in a file name** (`baseline_import.rs`): a 1.x ID
   `rule:my-script$3.kts$s3.my-script$3.kts` was split at its first `$`; now at the first `$`
   after a `.kt`/`.kts` name (unit test).

Harness artifacts that looked like extras and are not greenlight's: real detekt crashing on 34
files (moved out of the inputs, above); multi-line messages (the XML parser's newline to space);
stale cached reports naming files moved since.

## 5. Not fixed (recorded)

- The three miss causes of section 2: syntax-error and unmodelled-view files, and the
  `orEmpty()` stop. Skips and stops are the safe side; each costs findings, never adds one.
- `santimattius/structured-coroutines` (1.x, 29 rules): its rules walk the whole file per call and
  take as long in greenlight (114 s on Element X, before load) as in detekt (109 s). Not a
  correctness question.

## 6. Bonus: 1.x modules (detekt 1.23.8)

16 modules, 64 admitted rules, same inputs. **0 extra**, 0 severity differences, 0 unexplained
baseline entries after the three fixes above (the entries that remain unmatched belong to files
set aside as crashes after the baseline was made, and to missed findings).

| input | real | greenlight | extra | missed | baseline entries | matched |
|---|---:|---:|---:|---:|---:|---:|
| elementx | 12896 | 11232 | 0 | 1664 | 10485 | 8973 |
| fixtures | 13631 | 12173 | 0 | 1458 | 5756 | 5132 |
| local | 11548 | 7899 | 0 | 3649 | 10158 | 6944 |
| snippets-all | 705 | 668 | 0 | 37 | 127 | 123 |
| **total (64 runs)** | **38780** | **31972** | **0** | **6808** | **26526** | **21172** |

Misses (6808): 4557 view not modelled (every 1.x file with a backtick in a doc comment, a `$$`
string with a `$`, the BOM and context-parameter files above, files ktlint's compiler rejects),
1001 syntax error in greenlight's tree, 1250 run-time stops. The stops: `orEmpty()` on null in
anthropic-sdk-java's `TestClassMustBeInternal` (1215, the same design stop as above), `String.getOrNull`
in mozilla's `ClassAcronymCasing` (32), `TextRange.contains` in structured-coroutines'
`RedundantLaunchInCoroutineScope` (2), `KtWhileExpression.condition` in columba's
`StateFlowPollingLoop` (1): rows not proven yet, so the rule stops. (Proven since, with oracle
evidence: `docs/RULESRC.md` section 16.)

## 7. Caveats

- Script names for non-ASCII file names use Rust's `is_alphabetic() && !is_numeric()` as
  `Character.isLetter`; checked on 19 names, not on every code point.
- SkyHanni and aktual were tested through a pruned module (a generated provider for the same
  rules), not through their own providers.
- Only the module's admitted rules at their default options: options, `excludes`, `@Suppress`
  and severity configuration are covered by `tests/fixtures/rulesrc` cases, not by this gate.
- Real detekt's own sources, ktlint's and lint's fixtures are inputs, so most misses are files
  designed to be malformed; on real projects (Element X, local trees) the 2.x misses are 637 of
  33322 real findings (1.9 percent), all explained above.
