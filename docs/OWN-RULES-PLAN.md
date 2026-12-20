# Plan: greenlight's own rules (leaks, collections, algorithms, Compose performance)

Status: **first batch implemented on branch `feat/own-rules`** (2026-12-20), not pushed, not
released. Written against `origin/main` at v0.5.4 (`7747e744`). How the family works and how to
write a rule is in [OWN-RULES.md](OWN-RULES.md); this file is the research behind it, what was
decided, what was measured and what comes next.

Words used below: **measured** means it was run for this plan; **read** means it was taken from the
code or a source; **judged** means a person or model read the finding and decided.

## 1. What was asked, and what exists now

Asked: a new family of checks that no upstream tool has (leaky fields and memory leaks, lighter
data structures, faster algorithmic choices, Compose performance), in the baseline, toggleable
like the detekt and lint rules, each offering a fix or an instruction an AI agent can act on.

Exists on the branch:

- `Origin::Greenlight`, four sets (`leaks`, `collections`, `algorithms`, `compose-performance`),
  configured in `[greenlight.<set>]` and `[greenlight.<set>.<Rule>]` tables. Off unless a table
  turns a set or a rule on. Heuristic rules are info severity and run only when named.
- 21 rules (the table in OWN-RULES.md): 13 on with their set, 8 heuristic; 7 with a safe fix
  (`greenlight fix --greenlight`), 8 with a suggested edit in the JSON and SARIF reports, 6 with
  an instruction only.
- Every own finding carries `fix` and `remediation` in `--format json` and SARIF `help`/`fixes`;
  `greenlight explain RULE` gives the rationale and a before/after example.
- One baseline, `@Suppress("Rule")` (also `"greenlight:Rule"`, the set name, `"all"`).

## 2. How it was done

| Step | Who | Result |
|---|---|---|
| Surveys of the four areas | 4 Astra agents | 152 candidate rules (35 leaks, 40 collections, 32 algorithms, 45 Compose), each with trigger, non-triggers, prior art |
| Engine design; what a rule can ask the type layer | 2 Opus agents | the design implemented here; a capability map |
| Adversarial review of a 20-rule shortlist | 2 Opus agents | 22 specifications (two rules split off, `EmptyOnDispose` dropped: its 4 Element X hits were all correct code) |
| Engine and rules | 6 Opus agents | the branch |
| Adversarial review of the implementation | 1 Astra agent | 49 confirmed defects, each with a reproduction (section 5) |
| Fixes, then a second review by the same agent | 4 Opus agents, 1 Astra agent | 45 fixed, 4 kept as the documented contract; 6 new, smaller defects found and fixed |

The raw research (candidate lists, specifications, design, capability map, review) is kept outside
the repository in `/Users/aglose/greenlight-wt/own-rules-research/`.

## 3. Decisions taken

1. **Off by default; heuristic rules only when named.** As agreed before the work started.
2. **The bar.** Deterministic; silent when a type or a callee is unknown; no finding an
   on-by-default upstream rule already reports; no known false positive on HomeSafe and Element X.
3. **Set name `compose-performance`,** not `compose`: detekt's compose-rules set is `Compose`,
   and `--only-set` and `@Suppress` would confuse the two.
4. **Non-heuristic rules are warnings,** so turning a set on does not fail a gate by itself.
5. **Own rules are lint-style checks** (`LintCheck`), because only that context resolves callees,
   arguments and "in composition". Three engine gates that were tied to lint were made
   origin-aware, so own rules run with `[lint] enabled = false`.
6. **No id prefix.** Ids are unique across every origin; a test fails if a future port collides.
7. **What a safe fix promises** (section 5): same result for ordinary collections and for
   getters, `equals`, `hashCode`, `compareTo` and `size` without side effects.
8. **No version bump.** `Origin` gained a variant (and `#[non_exhaustive]`) and `Run` a field,
   which breaks rule crates that match on `Origin` exhaustively: the release that ships this
   should be 0.6.0.

## 4. What was measured

Corpora: Element X (`~/scratch/element-x-android`, 4,462 Kotlin files) and a clone of HomeSafe
(`~/scratch/homesafe-corpus`, 1,273 Kotlin files), each with a fresh `.greenlight/model`.

- **Family off:** `check` output of the branch and of v0.5.4 is byte-identical on both corpora in
  text, JSON and SARIF, and on 1,107 fixture directories.
- **Full suite:** `tools/ci/test.sh` with the Android SDK, on the final commit: 1,058 passed, 0
  failed, 7 ignored.
- **All 21 rules on** (heuristic ones included), judged one by one by the implementers and again
  by the reviewer: 48 findings, 0 false positives.

| Rule | Element X | HomeSafe |
|---|---|---|
| `CollectAsStateWithoutLifecycle` (heuristic) | 27 | 0 |
| `AnimatedValueReadInComposition` (heuristic) | 5 | 5 |
| `DistinctCountWithoutList` | 0 | 5 |
| `ReversedTraversalCopy` (heuristic) | 1 | 2 |
| `ReversedThenFirst` | 2 | 0 |
| `RegexInLoop` (heuristic) | 0 | 1 |
| the other 15 rules | 0 | 0 |

Both projects are well kept, so most rules find nothing in them. For the leak rules the
implementers counted the sites each rule examined and why it stayed silent (20 `callbackFlow`
blocks, all with `awaitClose`; every register site paired with its unregister), so silence there
is the code being right, not a type being unknown.

- **Cost:** the 21 rules alone take 0.34 s on Element X and 0.16 s on HomeSafe (best of 5, while
  other builds were running; treat as an upper bound). They need the libraries, as every typed
  rule does.

## 5. The implementation review, and what a safe fix promises

The reviewer was asked to break the rules. It confirmed 49 defects in 19 rules: 20 unsafe
automatic edits, 5 suggested edits that did not compile, 20 false positives, 3 wrong messages and
1 double report. None was in the 48 corpus findings. The main causes, and what was done:

- **Renames that change what a label means** (`return@map` inside a `map` renamed to `mapNotNull`;
  a nested lambda already labelled with the new name). Fixed: no edit when a label names the old
  or the new function.
- **The new name bound to something else** (an import alias, a project extension of that name).
  Fixed: the rule says nothing unless the new name means the standard library's function there.
- **Edits that lost a comment or a type argument, or did not compile.** Fixed: the edit is
  withheld.
- **Definite rules that were not definite** (`CallbackFlowWithoutAwaitClose` with a block that
  never returns, `BackwardsStateIncrement` with a guard or a Float, cleanup handed to a helper in
  the pairing rules). Fixed: silent in those cases.
- **Side effects in user code that a rewrite reorders** (a property getter that counts its reads,
  a list that fails lazily, a `hashCode` that throws, a `size` getter that logs). Not fixed by
  narrowing: these define the contract. **A safe fix gives the same result when collections are
  ordinary implementations and getters, `equals`, `hashCode`, `compareTo` and `size` have no side
  effects.** Where a rewrite would reorder the lambda's own effects or change which of two equal
  objects is returned, the edit is withheld.

**Second review.** The same reviewer replayed all 49 reproductions against the fixed branch: 45
no longer reproduce, none still does, and 4 are the contract above or the overlap below (a list whose
`get` throws, a `hashCode` that throws, a `size` getter read one time fewer, the
`IgnoredReturnValue` overlap). The 48 corpus findings were unchanged. It then attacked the fixes
and confirmed 6 new defects, all fixed since:

- `sorted().lastOrNull()` on `List<Int>` rewritten to `maxOrNull()` returns another boxed object
  among equal values. The natural-order "last" rows are now reported without an edit.
- `BackwardsStateIncrement` trusted an exit condition built on an overloaded `!` of a project
  type. Operators now count only on primitives and `Boolean`, or `==`/`!=` with `null`.
- Three pairing rules compared names as written, so a backticked reference (`` `cb` ``) to a
  callback handed to a helper was missed and the rule reported. Every name comparison in the own
  rules now ignores backticks.
- `CallbackFlowWithoutAwaitClose` said "collecting it throws", which is not true when the collector
  cancels first. The message now says collection fails when the block returns with the channel
  open.

These six fixes were checked with the own-rule tests, both corpora and the full suite, but have
not had a third adversarial pass. The full suite also showed one race in a test helper of the
configuration tests (two parallel tests sharing a temp directory), fixed.

Known and left: with detekt's `IgnoredReturnValue` configured `restrictToConfig: false`, it and
`DiscardedEagerMap` report the same call. A fix can expose a new finding (`mapNotNull` whose
result is unused becomes a `DiscardedEagerMap`), so `fix --greenlight` may need a second run.

## 6. Limits

- **No libraries, no findings.** Every rule resolves types. A project without
  `.greenlight/model` or `--classpath` gets nothing from the family, silently. `explain` says
  "needs types".
- Own rules are silent in files that `[[detekt.sets]]` take, and do not look at `*.kts`.
- `fix --greenlight` skips files with `\r` line ends.
- Turning a set off drops its baseline entries on the next `greenlight baseline`, as for any rule.
- The triggers are narrow on purpose. Recall is low: the rules find the exact shapes they name.

## 7. Backlog, in order

1. **More exact call-chain rules** (cheap; same helpers): `map { }.flatten()` to `flatMap`
   (about 3 sites in Element X); `map { }.toSet()` to `mapTo(…)` (43 sites in the corpora, needs a
   specification first); `MapKeyIterationLookup` and `DuplicateMapProbe` (specified, deferred:
   both need a new "nothing with an effect between A and B" helper).
2. **Definite Compose and leak rules from the surveys:** `UnboundedNestedLazyLayout` (a lazy list
   in a same-axis scrollable crashes at measure time), `RandomLazyItemKey`
   (`key = { UUID.randomUUID() }`), `SnapshotFlowConstantCapture`, `UnclosedFilesStream`.
3. **Gradle and R8 checks** (`ComposePackageWideKeep`, release minification off, compiler metrics
   left on): the Gradle model records no build types or `proguardFiles` yet.
4. **Data-structure heuristics** (`Map<Int, …>` to sparse or primitive maps: 66 declarations in
   the corpora; boxed `List<Int>`: 190): need a rule for "small and cold is fine" that is not
   noise. Not specified.
5. **Compose stability** (unstable parameters, lambdas capturing unstable values; 8 survey
   candidates): needs the Compose compiler's stability inference re-implemented and the compiler
   options (strong skipping, stability configuration file) in the model. The largest item.
6. **Lossless toggling:** keep a set's baseline entries when the set is turned off (about 40
   lines, a new baseline semantic).

Of the 25 skydoves Compose performance skills, 6 are measurement or tooling only; the others
yielded static candidates, of which 5 rules are built. The rest are in items 2, 3 and 5.

## 8. For the owner to decide

- Whether the safe-fix contract in section 5 is acceptable, or whether fixes that rely on it
  should be `suggested` (shown to an agent, never applied by `fix`).
- Whether any set should be on by default in a later release, once an adopter has run it.
- Whether to keep `CollectAsStateWithoutLifecycle` heuristic: all 27 Element X findings are UI
  code where the lifecycle-aware collector applies, but changing them is a product decision.

## 9. Batch 2 & Compose Stability Inference (2026-12-20)

Added shared deterministic engine helpers and expanded the family from **21 to 42 rules** (27
non-heuristic warnings + 15 opt-in heuristics; 11 safe autofixes, 12 suggested fixes, 19
instruction-only):

- **Deterministic effect/purity engine (`src/rules/own/pure.rs`):** `stable_target`,
  `no_effect_before` (evaluation-order proof that no side-effecting call or write runs before a
  target read), `is_effect_free_expr`, and `is_fresh_collection`.
- **12-phase Compose stability inference engine (`src/rules/own/stability.rs`):** primitives/String/
  functions, type-parameter substitution, nullable unwrap, `value` class unwrap, `@Stable`/
  `@Immutable`/`@StableMarker` meta-annotations, cycle detection, `KnownStableConstructs` bitmask
  registry, automatic discovery/parsing of `stability_config.conf` / `compose_stability_config.conf`
  from `*.gradle.kts` (`*`, `**`, `<*,_>` bitmasks) plus `StrongSkipping.disabled()` detection,
  `@StabilityInferred(parameters = …)` (`RuntimeStable`), Java classes, collection interfaces, and
  linearized superclass field-by-field analysis. Memoized per worker on `Cache` and parsed once per
  run on `Shared`.
- **Batch 2 rules (17):** `FlatProjectionFusion`, `FirstSuccessfulProjection`, `CountForExistence`,
  `SortedCardinality`, `MapKeyIterationLookup`, `DuplicateMapProbe`, `MappedToSet`,
  `BuilderSnapshotForLength`, `EnumValuesAllocation`, `RedundantCollectionCopy`,
  `UnboundedNestedLazyLayout`, `RandomLazyItemKey`, `SnapshotFlowConstantCapture`,
  `DerivedStateInputAsRememberKey`, `UpdatedStateValueAsEffectKey`, `UnclosedFilesStream`,
  `FragmentViewFieldNotCleared`.
- **Compose stability rules (4):** `UnstableComposableParameter`, `FreshUnstableComposableArg`,
  `MisleadingComposeStabilityAnnotation`, `UnstableComposeLambdaCapture`.

### Measured performance & corpus audit (release binary, median of 5 warm runs)

| Corpus | Command | Own rules OFF | 27 definite own rules ON | All 42 own rules ON (incl. stability) |
|---|---|---:|---:|---:|
| HomeSafe (1,301 `.kt`, 259K LOC) | Full PR `check` (warm) | 526 ms | 502 ms (-23 ms / noise) | 539 ms (+13 ms / +2.5%) |
| HomeSafe | Full PR `check` (cold `--no-cache`) | 1,545 ms | 1,818 ms (+273 ms) | 1,634 ms (+88 ms) |
| HomeSafe | Full `baseline` (warm) | 539 ms | 589 ms (+50 ms) | 520 ms (-19 ms / noise) |
| Element X (4,488 `.kt`, 502K LOC) | Full PR `check` (warm) | 1,193 ms | 1,132 ms (-61 ms / noise) | 1,260 ms (+67 ms / +5.6%) |
| Element X | Full PR `check` (cold `--no-cache`) | 2,036 ms | 2,104 ms (+68 ms) | 2,888 ms (+852 ms) |
| Element X | Full `baseline` (warm) | 1,309 ms | 1,396 ms (+87 ms) | 1,300 ms (-9 ms / noise) |

- All 42 own rules alone (warm library cache): **126 ms** on HomeSafe (second pass 85 ms) and
  **414 ms** on Element X (second pass 90 ms).
- Findings (post-audit & adversarial review, zero confirmed false positives remaining):
  - **HomeSafe:** 47 findings with 27 definite rules (`42 FreshUnstableComposableArg`,
    `5 DistinctCountWithoutList`); 237 findings with all 42 rules (`+142 UnstableComposableParameter`,
    `+30 MappedToSet`, `+10 UnstableComposeLambdaCapture`, `+5 AnimatedValueReadInComposition`,
    `+2 ReversedTraversalCopy`, `+1 RegexInLoop`). `compose_stability_config.conf` was
    auto-discovered from `build.gradle.kts`, giving zero false positives on `kotlinx.datetime.*`
    and `kotlin.time.Instant`/`Duration`.
  - **Element X:** 12 findings with 27 definite rules (`6 DerivedStateInputAsRememberKey`,
    `2 FlatProjectionFusion`, `2 ReversedThenFirst`, `2 UpdatedStateValueAsEffectKey`); 107
    findings with all 42 rules (`+56 UnstableComposableParameter` — tracing e.g.
    `SnackbarMessage.isDisplayed: AtomicBoolean` transitively poisoning `RoomDetailsState`,
    `PreferencesRootState`, `PreferencesAccountState`, and `BlockedUsersState` —
    `+27 CollectAsStateWithoutLifecycle`, `+6 MappedToSet`, `+5 AnimatedValueReadInComposition`,
    `+1 ReversedTraversalCopy`).
- **Adversarial review of Batch 2 & stability inference:** an independent Astra (`gpt-6.3-astra`)
  review verified 34 defects across the 21 new rules and both helpers (unsafe edge cases in all 5
  new safe autofixes, 16 test-setup allocations in `UnstableComposeLambdaCapture`, 3 inherited
  `@Immutable` superinterface markers in `stability.rs`, 1 indirect `derivedStateOf` capture in
  HomeSafe `AllScreen.kt`, and 14 synthetic edge cases). All 34 were fixed and covered by
  negative regression tests (`EnumValuesAllocation` downgraded to `suggested` for Kotlin 1.8 API
  compatibility; `stability.rs` now propagates `@Stable`/`@Immutable` from supertypes, strips
  comments in Gradle scripts, and tracks instantiated generic arguments in cycle detection;
  `pure.rs` rejects delegated locals; all safe autofixes tightened).
- **Full CI suite:** `tools/ci/test.sh` with the Android SDK and `RUSTFLAGS="-D warnings"`:
  **1,061 passed, 0 failed, 7 ignored** (32 test binaries, exit 0).

