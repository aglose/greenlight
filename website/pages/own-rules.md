---
title: greenlight's Own Rules
---

<div class="page-hero" markdown>

# greenlight's Own Rules

<p class="lead">52 high-signal rules no upstream tool ships — targeting memory &amp; resource leaks, unnecessary collection allocations, algorithmic traps, and Jetpack Compose recomposition bugs — with <strong>18 safe autofixes</strong> and a native <strong>12-phase Compose stability inference</strong> engine.</p>

<div class="pills">
<span class="pill">52 rules across 4 sets</span>
<span class="pill">18 safe autofixes</span>
<span class="pill">Opt-in by default</span>
<span class="pill">12-phase Compose stability</span>
</div>

</div>

All `Origin::Greenlight` rules are **off by default** until turned on in `greenlight.toml` (so migrating a repository never introduces unexpected findings). They use resolved types and require `.greenlight/model` or `--classpath`; without one they stay silent.

## Enabling own rules

```toml
# greenlight.toml
[greenlight]
# enabled = false                    # global kill switch
exclude = ["**/generated/**"]

[greenlight.algorithms]
enabled = true                       # enables all non-heuristic rules in the set

[greenlight.collections]
enabled = true

[greenlight.compose-performance]
enabled = true

[greenlight.leaks]
enabled = true

# Heuristic rules are off even when their set is on; opt in individually:
[greenlight.algorithms.RegexInLoop]
enabled = true
severity = "warning"
```

Apply all safe fixes across enabled sets:

```bash
greenlight fix --greenlight
# or together with Android lint and ktlint formatting:
greenlight fix --all
```

Inspect any rule's explanation, before/after examples, and autofix tier:

```bash
greenlight explain FilterThenAnyNone
```

Suppress with `@Suppress("RuleId")`, `@Suppress("greenlight:RuleId")`, the set name (`"algorithms"`), `"algorithms:RuleId"`, or `"all"`.

---

## `compose-performance` (15 rules)

Backed by `rules::own::stability`, greenlight's native port of Jetpack Compose's **12-phase stability inference algorithm**, including automatic discovery and parsing of `composeCompiler { stabilityConfigurationFile(s) }` (`*`, `**`, package and class patterns).

| Rule | State | Fix | What it finds |
|---|---|---|---|
| `AnimatedValueReadInComposition` | heuristic | suggested | Animated value read by a value-form modifier (`alpha(x)`, `rotate(x)`, `background(c)`) instead of a lambda modifier |
| `BackwardsStateIncrement` | on with set | none | Compose state written during composition after being read |
| `CollectAsStateWithoutLifecycle` | heuristic | suggested | `collectAsState()` in Android UI where `collectAsStateWithLifecycle()` is available |
| `DerivedStateInputAsRememberKey` | on with set | none | Keying `remember` around `derivedStateOf` on a snapshot `State` read |
| `FreshObjectEffectKey` | on with set | none | Effect or `remember` key that allocates a new object on every recomposition |
| `FreshUnstableComposableArg` | on with set | none | Passing a fresh `listOf(…)` or unstable constructor to a `@Composable`, defeating Strong Skipping |
| `LazyItemsWithoutKey` | heuristic | suggested | Lazy `items` without a `key` whose content holds state |
| `MisleadingComposeStabilityAnnotation` | on with set | none | `@Immutable` class declaring a mutable `var` or mutable collection field |
| `RandomLazyItemKey` | on with set | none | `UUID.randomUUID()` / `Random` / `System.nanoTime()` inside a lazy item `key` |
| `RedundantRememberUnitKey` | on with set | **safe** | `remember(Unit) { … }` passes a constant key instead of `remember { … }` |
| `SnapshotFlowConstantCapture` | on with set | none | `snapshotFlow { … }` block that reads no Compose `State` and never re-emits |
| `UnboundedNestedLazyLayout` | on with set | none | Lazy layout inside a same-axis scrollable parent without a size bound (runtime crash) |
| `UnstableComposableParameter` | heuristic | none | Restartable `@Composable` parameter inferred unstable by 12-phase stability |
| `UnstableComposeLambdaCapture` | heuristic | none | Lambda passed to a `@Composable` capturing a freshly allocated unstable local |
| `UpdatedStateValueAsEffectKey` | on with set | none | `rememberUpdatedState` value passed as a `LaunchedEffect`/`DisposableEffect`/`produceState` key |

---

## `algorithms` (17 rules)

| Rule | State | Fix | What it finds |
|---|---|---|---|
| `CountForExistence` | on with set | suggested | `count { … } > 0` / `== 0` scans every element instead of `any` / `none` |
| `DistinctBeforeSort` | on with set | none | Sort the insertion-ordered result of `toMutableSet()` directly to skip the list made by `distinct()` |
| `DuplicateMapProbe` | heuristic | none | `if (m.containsKey(k)) … m[k]` hashes the same key twice on non-null value maps |
| `FilterThenAnyNone` | on with set | **safe** | `filter { … }.isNotEmpty()` / `.isEmpty()` allocates a list instead of `any` / `none` |
| `FilterThenCount` | on with set | **safe** | `filter { … }.size` / `.count()` allocates a list instead of `count { … }` |
| `FilterThenFirst` | on with set | **safe** | `filter { … }.firstOrNull()` / `.first()` allocates a list instead of `firstOrNull { … }` / `first { … }` |
| `FirstSuccessfulProjection` | on with set | suggested | `mapNotNull { … }.firstOrNull()` maps every element instead of `firstNotNullOfOrNull` |
| `FlatProjectionFusion` | on with set | **safe** | `map { … }.flatten()` → `flatMap { … }` |
| `MapKeyIterationLookup` | heuristic | none | `for (k in m.keys) … m[k]` re-hashes every key instead of iterating entries |
| `MappedNullFiltering` | on with set | **safe** | `map { … }.filterNotNull()` → `mapNotNull { … }` |
| `MappedNumericReduction` | on with set | **safe** | `map { }.sum()`/`max()`/`min()` → `sumOf`/`maxOf`/`minOf` |
| `ProjectedJoin` | on with set | **safe** | `map { }.joinToString()` → `joinToString { … }` |
| `RegexInLoop` | heuristic | none | Constant `Regex` compiled on every loop iteration |
| `RepeatedListAppend` | heuristic | none | `List` or `String` rebuilt from itself plus one element in a loop |
| `SortedCardinality` | on with set | **safe** | `sorted().size` / `.count()` / `.isEmpty()` sorts only to check cardinality |
| `SortedEndpointSelection` | on with set | **safe** | Sorting to take one element → `minBy`/`maxBy`/`min`/`max` |
| `SplitForOnePart` | on with set | none | Use `substringBefore` or `substringAfterLast` when splitting on one literal character to take the first or last part |

---

## `collections` (10 rules)

| Rule | State | Fix | What it finds |
|---|---|---|---|
| `BuilderSnapshotForLength` | on with set | **safe** | `StringBuilder.toString().length` / `.isEmpty()` allocates a throwaway `String` |
| `DiscardedEagerMap` | on with set | **safe** | `map { … }` whose result is discarded → `forEach { … }` |
| `DistinctCountWithoutList` | on with set | **safe** | `distinct().size` → `toSet().size` |
| `DistinctThenToSet` | on with set | **safe** | `distinct().toSet()` deduplicates twice → `toSet()` |
| `EnumValuesAllocation` | on with set | suggested | `MyEnum.values()` allocates a fresh array every call → `MyEnum.entries` |
| `MapNotNullIdentity` | on with set | **safe** | `mapNotNull { it }` → `filterNotNull()` |
| `MappedToSet` | heuristic | suggested | `map { … }.toSet()` allocates an intermediate list |
| `RedundantCollectionCopy` | on with set | **safe** | Chained copies like `toList().toSet()` or `toList().toMutableList()` |
| `ReversedThenFirst` | on with set | **safe** | `reversed().firstOrNull { }` → `lastOrNull { }` |
| `ReversedTraversalCopy` | heuristic | suggested | `reversed()` only to iterate backwards → `asReversed()` |

---

## `leaks` (10 rules)

| Rule | State | Fix | What it finds |
|---|---|---|---|
| `AwaitCloseWithoutCleanup` | on with set | suggested | `callbackFlow` registers a callback without unregistering it in `awaitClose { }` |
| `CallbackFlowWithoutAwaitClose` | on with set | suggested | `callbackFlow` block that can end without `awaitClose` |
| `DisposableEffectWithoutUnregister` | on with set | suggested | `DisposableEffect` registers a callback without undoing it in `onDispose` |
| `FragmentViewFieldNotCleared` | heuristic | none | `Fragment` `View`/`ViewBinding` field assigned in view creation and not cleared in `onDestroyView` |
| `LifecycleScopeNeverCancelled` | heuristic | none | Coroutine scope created by a lifecycle component and never cancelled |
| `MediaResourceNotReleased` | on with set | suggested | Local media codec, player, recorder, or `HandlerThread` never released |
| `RegisteredNeverUnregistered` | heuristic | none | Component registers a system callback and never unregisters it |
| `TryFinallyCloseToUse` | on with set | **safe** | `try { … } finally { x.close() }` can suppress the primary exception → `x.use { … }` |
| `UnclosedFilesStream` | on with set | none | `Files.list`/`lines`/`walk`/`find` stream consumed without `.use { … }` |
| `UnclosedOwnedRead` | on with set | none | A file, Android resource or asset stream opened and discarded after `readBytes()` or `readText()` without closing it |
