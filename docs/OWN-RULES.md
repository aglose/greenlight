# greenlight's own rules

Besides the rules it ports from detekt, Android lint, compose-rules and ktlint, greenlight has a
family of rules of its own: checks no upstream tool has, about leaks, collections, algorithms and
Compose performance. They are `Origin::Greenlight` (`"origin":"greenlight"` in every report and in
`rules`/`explain`), and **off unless `greenlight.toml` turns them on**: a project that does not
mention them gets exactly the output it got before.

The four sets (Rust modules under `src/rules/own/`: `leaks`, `collections`, `algorithms`,
`compose_performance`), and their rules:

| Rule | Set | State | Fix | What it finds |
|---|---|---|---|---|
| `CountForExistence` | algorithms | on with its set | suggested | `count { … } > 0` / `== 0` scans every element instead of `any` / `none` |
| `DistinctBeforeSort` | algorithms | on with its set | none | `distinct().sorted()` and related eager sorts copy a set into an intermediate list |
| `DuplicateMapProbe` | algorithms | heuristic | none | `if (m.containsKey(k)) … m[k]` hashes the same key twice on non-null value maps |
| `FilterThenAnyNone` | algorithms | on with its set | safe | `filter { … }.isNotEmpty()` / `.isEmpty()` allocates a list instead of `any { … }` / `none { … }` |
| `FilterThenCount` | algorithms | on with its set | safe | `filter { … }.size` / `.count()` allocates a list instead of `count { … }` |
| `FilterThenFirst` | algorithms | on with its set | safe | `filter { … }.firstOrNull()` / `.first()` allocates a list instead of `firstOrNull { … }` / `first { … }` |
| `FirstSuccessfulProjection` | algorithms | on with its set | suggested | `mapNotNull { … }.firstOrNull()` maps every element instead of `firstNotNullOfOrNull` |
| `FlatProjectionFusion` | algorithms | on with its set | safe | `map { … }.flatten()` is one `flatMap { … }` |
| `MapKeyIterationLookup` | algorithms | heuristic | none | `for (k in m.keys) … m[k]` hashes every key again instead of iterating entries |
| `MappedNullFiltering` | algorithms | on with its set | safe | `map { … }.filterNotNull()` is one `mapNotNull { … }` |
| `MappedNumericReduction` | algorithms | on with its set | safe | `map { }` then `sum()`/`max()`/`min()`: fold with `sumOf`/`maxOf`/`minOf` |
| `ProjectedJoin` | algorithms | on with its set | safe | `map { }` before `joinToString()`: give the projection to `joinToString` |
| `RegexInLoop` | algorithms | heuristic | none | a constant regular expression compiled on every iteration |
| `RepeatedListAppend` | algorithms | heuristic | none | a `List` or `String` rebuilt from itself plus one piece on every iteration |
| `SortedCardinality` | algorithms | on with its set | safe | `sorted().size` / `.count()` / `.isEmpty()` sorts only to check cardinality |
| `SortedEndpointSelection` | algorithms | on with its set | safe | sorting to take one element: `minBy`/`maxBy`/`min`/`max` |
| `SplitForOnePart` | algorithms | on with its set | none | `split(':').first()` or `.last()` builds a list to get one part of a string |
| `BuilderSnapshotForLength` | collections | on with its set | safe | `StringBuilder.toString().length` / `.isEmpty()` allocates a throwaway `String` |
| `DiscardedEagerMap` | collections | on with its set | safe | a `map` whose result is never used: `forEach` |
| `DistinctCountWithoutList` | collections | on with its set | safe | `distinct().size`: `toSet().size` |
| `DistinctThenToSet` | collections | on with its set | safe | `distinct().toSet()` deduplicates twice: call `toSet()` directly |
| `EnumValuesAllocation` | collections | on with its set | suggested | `MyEnum.values()` allocates a new array on every call: use `MyEnum.entries` |
| `MapNotNullIdentity` | collections | on with its set | safe | `mapNotNull { it }` maps each element to itself instead of `filterNotNull()` |
| `MappedToSet` | collections | heuristic | suggested | `map { … }.toSet()` allocates an intermediate list before building the set |
| `RedundantCollectionCopy` | collections | on with its set | safe | chained copies like `toList().toSet()` or `toList().toMutableList()` copy twice |
| `ReversedThenFirst` | collections | on with its set | safe | `reversed().firstOrNull { }`: `lastOrNull { }` |
| `ReversedTraversalCopy` | collections | heuristic | suggested | `reversed()` only to iterate backwards: `asReversed()` |
| `AnimatedValueReadInComposition` | compose-performance | heuristic | suggested | an animated value read by a value-form modifier (`alpha(x)`, `rotate(x)`, `background(c)`) |
| `BackwardsStateIncrement` | compose-performance | on with its set | none | a state written in composition after it was read |
| `CollectAsStateWithoutLifecycle` | compose-performance | heuristic | suggested | `collectAsState()` in Android UI where `collectAsStateWithLifecycle()` is available |
| `DerivedStateInputAsRememberKey` | compose-performance | on with its set | none | keying `remember` around `derivedStateOf` on a snapshot `State` read |
| `FreshObjectEffectKey` | compose-performance | on with its set | none | an effect or `remember` key that is a new object on every recomposition |
| `FreshUnstableComposableArg` | compose-performance | on with its set | none | passing a fresh `listOf(…)` or unstable model constructor to a `@Composable`, defeating Strong Skipping |
| `LazyItemsWithoutKey` | compose-performance | heuristic | suggested | lazy `items` without a `key` whose content holds state |
| `MisleadingComposeStabilityAnnotation` | compose-performance | on with its set | none | `@Immutable` class declaring a mutable `var` or `MutableList`/`HashMap`/`StringBuilder` field |
| `RandomLazyItemKey` | compose-performance | on with its set | none | `UUID.randomUUID()` / `Random` / `System.nanoTime()` inside a lazy item `key` |
| `RedundantRememberUnitKey` | compose-performance | on with its set | safe | `remember(Unit) { … }` passes a constant key that never invalidates instead of `remember { … }` |
| `SnapshotFlowConstantCapture` | compose-performance | on with its set | none | `snapshotFlow { … }` block that reads no Compose `State` and never re-emits |
| `UnboundedNestedLazyLayout` | compose-performance | on with its set | none | lazy layout inside a same-axis scrollable parent without a size bound (measure-time crash) |
| `UnstableComposableParameter` | compose-performance | heuristic | none | restartable `@Composable` parameter whose 12-phase Compose stability is unstable |
| `UnstableComposeLambdaCapture` | compose-performance | heuristic | none | lambda passed to a `@Composable` capturing a freshly allocated unstable local |
| `UpdatedStateValueAsEffectKey` | compose-performance | on with its set | none | `rememberUpdatedState` value passed as a `LaunchedEffect`/`DisposableEffect`/`produceState` key |
| `AwaitCloseWithoutCleanup` | leaks | on with its set | suggested | a `callbackFlow` that registers a callback and does not undo it in `awaitClose { }` |
| `CallbackFlowWithoutAwaitClose` | leaks | on with its set | suggested | a `callbackFlow` block that can end without `awaitClose` |
| `DisposableEffectWithoutUnregister` | leaks | on with its set | suggested | a `DisposableEffect` that registers a callback and does not undo it in `onDispose` |
| `FragmentViewFieldNotCleared` | leaks | heuristic | none | `Fragment` `View`/`ViewBinding` field assigned in view creation and never cleared in `onDestroyView` |
| `LifecycleScopeNeverCancelled` | leaks | heuristic | none | a coroutine scope created by a lifecycle component and never cancelled |
| `MediaResourceNotReleased` | leaks | on with its set | suggested | a local media codec, player, recorder or handler thread never released |
| `RegisteredNeverUnregistered` | leaks | heuristic | none | a component that registers a system callback and never unregisters it |
| `TryFinallyCloseToUse` | leaks | on with its set | safe | `try { … } finally { x.close() }` can lose the primary exception instead of `x.use { … }` |
| `UnclosedFilesStream` | leaks | on with its set | none | `Files.list`/`lines`/`walk`/`find` stream consumed without `.use { … }` |
| `UnclosedOwnedRead` | leaks | on with its set | none | a newly opened stream or reader discarded after `readBytes()` or `readText()` without closing it |

All of them need resolved types: without a classpath or `.greenlight/model` they say nothing.

`greenlight rules` lists them (last column `on with its set` or `heuristic`), `greenlight explain
RULE` says what each finds, why it matters, how to fix it, with an example before and after.

## Checks for direct call chains

These three warnings leave edits to the caller. They require the original calls and the suggested
replacements to resolve to the expected libraries.

### Extracting and sorting without temporary lists

- `SplitForOnePart` suggests `substringBefore` for `first()` and `substringAfterLast` for `last()`.
  It requires a `String`, default split options and one `Char` literal or one plain ASCII character
  in a string literal. Longer delimiters can overlap. For example, `"aaa".split("aa").last()`
  returns `"a"`, while `"aaa".substringAfterLast("aa")` returns `""`.
- `DistinctBeforeSort` suggests `toMutableSet()` before `sorted`, `sortedDescending`, `sortedBy`
  or `sortedByDescending` on an eager `Iterable`. Keep the same sort so unequal elements tied
  on a key stay in their original order. A sorted set can discard one of them. Chains that
  only check size, emptiness or an endpoint are left to `SortedCardinality` and `SortedEndpointSelection`.

### Closing resources after a read

`UnclosedOwnedRead` checks a direct chain from `File.inputStream()`, `Resources.openRawResource(…)`
or `AssetManager.open(…)` to `readBytes()`. It also checks `readText()` after `reader()` or
`bufferedReader()` on a file or one of those streams. Wrap the read in `use` on the resource
that was opened, as in `resources.openRawResource(id).use { it.readBytes() }`.

The check skips borrowed streams, intervening helpers and `File.readBytes()` or `File.readText()`,
which handle closing internally. It excludes `ContentResolver` streams and direct `FileInputStream`
constructors to avoid overlap with Android lint's `Recycle` and detekt's optional `MissingUseCall`.

## Configuration

```toml
[greenlight]                 # the whole family
# enabled = false            # the kill switch: every own rule off (--only still names one)
exclude = ["**/generated/**"]  # include / exclude: the files no own rule looks at

[greenlight.algorithms]      # a set: its rules that are not heuristic run
enabled = true
# severity = "error"         # info | warning | error, for each rule of the set
# include = ["app/**"]       # include / exclude, for each rule of the set
# exclude = ["**/test/**"]

[greenlight.algorithms.RegexInLoop]   # one rule
enabled = true               # a heuristic rule runs only when its own table (or --only) names it
# severity = "warning"
# include / exclude, and the options the rule declares (`explain RULE`)
```

- **Most specific wins.** A rule's `enabled` over its set's; `[greenlight] enabled = false` over
  both. A rule's `severity` over its set's over the rule's own. A rule's `include` replaces its
  set's; the `exclude`s of the family, the set and the rule all apply.
- **Heuristic rules** report a likely problem rather than a certain one (`RegexInLoop`: the loop may
  be short). They are `info`, and off even with their set on: name them in their own table, or
  with `--only`.
- **`--only RULE`** runs a rule whatever the tables say (as for any rule); `--only-set SET` runs a
  set's rules that are not heuristic.
- **Errors.** An unknown key, set or rule, or a rule under another set than its own, fails the run
  (exit 2) with the file and line: `greenlight.toml:6: [greenlight.algorithms.Nope]: set
  `algorithms` has no rule `Nope` (its rules: MappedNullFiltering, …)`.
- **Types.** Rules that resolve calls (all of today's) need the libraries, as detekt's type rules
  do: `.greenlight/model` or `--classpath`. Without them, with `--no-types` or `[types] enabled =
  false`, they are silent; never wrong. While `[[detekt.sets]]` take Kotlin files the second pass
  is off for lint checks, and for own rules with them (a known limitation). They do not look at
  `*.kts` build scripts.
- **`[lint] enabled = false`** and `[detekt] enabled = false` do not turn them off: they are their
  own family.

## Suppressing, baselines

`@Suppress` (and `@SuppressWarnings`, `@file:Suppress`) takes, for `RegexInLoop` in `algorithms`:
`"RegexInLoop"`, `"greenlight:RegexInLoop"`, the set `"algorithms"`, `"algorithms:RegexInLoop"`,
or `"all"`. Nothing looser: `"detekt:RegexInLoop"` and another case do not suppress it.

The baseline holds own findings as any other (`greenlight baseline`, no format change), and
`check`, `fix --greenlight` leave what it holds.

## Fixes

A rule may offer an edit with a finding (`Sink::fix`). Its `Remedy::autofix` says what is done
with it:

- `safe`: `greenlight fix --greenlight` applies it. The code means the same after it, wherever the
  rule reports, under the contract below. `MappedNullFiltering` is one.
- `suggested`: shown in the JSON and SARIF reports, never applied.
- `none`: the finding carries `how_to_fix` only.

`greenlight fix --greenlight [ROOT|PATH...]` runs the own rules with a safe fix as greenlight.toml
has them (a rule left off fixes nothing; with none on it says so and exits 0), keeps the findings
`check` would report (not suppressed, not in the baseline) and applies their edits. A finding's
edits go in together or not at all; one that overlaps another's waits for the next run (`fixed:
FILE (n edits, k overlapping fixes left: run again)`); a second run changes nothing more. Files
with `\r\n` line ends are left alone, with a note. `--dry-run`, `--only`, `--threads`, `--stats`,
`--quiet` and the targeted-run options work as with `fix --lint`; `--lint` and `--greenlight`
together are a usage error. Edits replace tokens and never re-indent: run `greenlight fix` (ktlint)
afterwards if the project formats with it. Plain `fix` never applies own fixes.

**What a safe fix promises.** The same result, the same exceptions, and the project's own
lambdas called on the same elements in the same order, provided that:

- collections are ordinary implementations: reading `size` or an element has no side effect and
  does not fail (a list that computes or throws lazily is not);
- library property getters, `equals`, `hashCode` and `compareTo` have no side effects.

Where a rewrite would go beyond that, the edit is withheld and the finding stays: when it would
reorder the effects of the lambdas themselves (a `sortedBy` selector with a custom getter, a
`joinToString` projection that is not a `String`), change which of two equal objects comes back
(`sorted().lastOrNull()`: the sort ends on the last of equal elements, `maxOrNull()` keeps the
first), rebind a label (`return@map`), lose a comment or a type argument,
or when the new name would mean something other than the standard library's function there (then
the rule says nothing at all).

A fix can leave code another own rule reports: `xs.map { … }.filterNotNull()` as a statement
becomes `xs.mapNotNull { … }`, whose unused result `DiscardedEagerMap` then turns into `forEach`.
Run `fix --greenlight` again until it changes nothing.

## For agents: JSON and SARIF

`check --format json` gives an own rule's finding two more keys after `message` (other findings are
unchanged). `"fix"` is always there: `null`, or the edits, with 1-based lines and UTF-16 columns
(`end` exclusive) and the text replaced (`old`), so it can be applied as a string replacement:

```json
{"rule":"MappedNullFiltering","origin":"greenlight","file":"src/Positive.kt","line":3,"col":45,"severity":"warning","message":"`map { … }.filterNotNull()` can be one `mapNotNull { … }` call","fix":{"autofix":"safe","edits":[{"start":{"line":3,"col":45},"end":{"line":3,"col":48},"old":"map","new":"mapNotNull"},{"start":{"line":3,"col":69},"end":{"line":3,"col":85},"old":".filterNotNull()","new":""}]},"remediation":{"how_to_fix":"Rename `map` to `mapNotNull` and delete the `.filterNotNull()` after it.","explain":"greenlight explain MappedNullFiltering --json","suppress":"@Suppress(\"MappedNullFiltering\")"}}
```

The long texts (rationale, example) are one `explain RULE --json` away, where an own rule's object
has `"default_active":false` (true only under a configuration that turns it on),
`"active_with_set"`, `"heuristic"` and `"remediation":{"summary","rationale","how_to_fix","before",
"after","autofix","options":[{"key","default","doc"}]}`.

In SARIF an own rule's descriptor has `shortDescription` (the summary), `fullDescription` (the
rationale), `help` (how to fix it; the Markdown has the example) and `properties` (`tags`:
`["greenlight", SET]`, `heuristic`); a result with an edit has SARIF 2.1.0 `fixes`. The text and
GitHub reports are as for any rule.

## The quality bar

There is no upstream tool to match, so the fixtures are the specification. A rule:

- **Never reports on a guess.** Every question it asks is three-valued (yes, no, not known), and it
  reports only on a certain yes. A call whose declarations disagree, a type the resolver does not
  know, a library missing from the classpath: silent.
- **Is right about what it names.** A rule about the standard library's `map` checks that every
  declaration the call can mean is the standard library's, on the receivers it means: a project's
  own `map`, a `Flow`'s, one the project shadows, are not it.
- **Has a safe fix only when the fix keeps the meaning everywhere it reports.** Otherwise it reports
  without the edit (a comment in the way, a label the rename would break), or the fix is
  `suggested`.
- **Is heuristic when a finding can be right and still not worth changing** (a regex in a loop of
  three): `info`, off unless named.
- **Does not repeat an upstream rule that is on by default.** One known overlap is left: detekt's
  `IgnoredReturnValue` with `restrictToConfig: false` (not its default) reports the same call as
  `DiscardedEagerMap`.
- **Has an id no other origin has** (a test checks every id of detekt, lint, ktlint and their
  aliases, ported or not), UpperCamelCase, and no aliases at first.

## Writing a rule

Copy `src/rules/own/algorithms/mapped_null_filtering.rs` (typed, with a safe fix) or
`regex_in_loop.rs` (heuristic, no fix). A rule is one file under `src/rules/own/<set>/`, its
`pub mod your_rule;` line in `src/rules/own/mod.rs`, and one line in the list at the end of that file:

```rust
own_rules! {
    algorithms {
        mapped_null_filtering,
        regex_in_loop,
        your_rule,          // src/rules/own/algorithms/your_rule.rs
    }
    ...
}
```

The file has three items. `use crate::rules::own::prelude::*;` brings what they need.

```rust
pub static META: RuleMeta = RuleMeta {
    id: "YourRule", origin: Origin::Greenlight, set: "algorithms",
    default_active: true,          // false, and Severity::Info, for a heuristic rule
    severity: Severity::Warning,
    default_excludes: &[], aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "…", rationale: "…", how_to_fix: "…",
    before: "…\n",                  // minimal Kotlin it reports (tests run it)
    after: "…\n",                   // the same fixed: not reported; for Safe, what fixing `before` gives
    autofix: Autofix::Safe,         // or Suggested, or None
    heuristic: false,
    options: &[],                   // OptionDoc { key, default, doc } for each [greenlight.<set>.<Id>] key
};

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] { &[&META] }
    fn sem_kinds(&self) -> &'static [K] { &[K::Call] }
    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        // syntax first (cheap), then the types; report on a certain yes only
        out.report(&META, n, cx.f.span(n).0, "message");
        // out.fix(Edit { start, end, text }) after report: an edit of the finding just reported
    }
}
```

An own rule is a `LintCheck` with one issue, because only lint's `Typed` context resolves calls,
arguments and composition. It is registered after every other rule, so adding one moves no
existing rule. A rule that needs no types implements `kinds`/`node` (syntax only) instead.
Options: implement `configure(&mut self, cfg: &RuleConfig)` and read them from `cfg` as any lint
check does; they come from the rule's own table.

### What a rule can ask (`rules::own::ask`, `rules::own::pure`, `rules::own::stability`)

Every answer is `Option<…>` (or `Stability::Unknown`): `None` / `Unknown` is "not known", and a
rule reports only on a certain yes.

- **`rules::own::pure`** includes `dot_call` and `chained_call` for direct calls without safe
  navigation or explicit type arguments. Its effect-freedom helpers include `stable_target` (resolves a
  variable/property/literal to a stable reference), `no_effect_before` (proves no side-effecting
  call, assignment, or control-flow step runs before a read in evaluation order),
  `is_effect_free_expr`, and `is_fresh_collection`.
- **`rules::own::stability`** implements Jetpack Compose's 12-phase stability inference algorithm
  (`stability_of(cx, &ty) -> Stability`), memoized per worker thread on `Cache`, with automatic
  discovery and parsing of `composeCompiler { stabilityConfigurationFile(s) }` (`*`, `**`,
  `<*,_>` bitmasks) and Strong Skipping disable flags from the project's `*.gradle.kts` scripts.

```rust
fn callees<X: PartialEq>(cx: &mut Typed, call: u32, ask: impl FnMut(&mut Typed, &Callee) -> Option<X>) -> Option<X>
    // what every declaration the call can mean answers; None if one is unknown or they differ
fn is_fun_in(c: &Callee, name: &str, packages: &[&str]) -> bool      // top-level/extension fun of those packages
fn calls_fun_in(cx: &mut Typed, call: u32, name: &str, packages: &[&str]) -> Option<bool>
fn calls_library_extension(cx: &mut Typed, call: u32, package: &str, name: &str, receiver: &str) -> Option<bool>
fn constructs(cx: &mut Typed, call: u32, fq: &str) -> Option<bool>   // a constructor of class fq
fn receiver_class(c: &Callee) -> Option<&str>                         // kotlin.collections.Iterable for Iterable<T>.map
fn type_of(cx: &mut Typed, e: u32) -> Option<Ty>
fn is_subtype(cx: &mut Typed, t: &Ty, fq: &str) -> Option<bool>
fn expr_is_subtype(cx: &mut Typed, e: u32, fq: &str) -> Option<bool>
fn supertypes(cx: &mut Typed, fq: &str) -> Option<Vec<String>>       // only when all are known
fn in_composition(cx: &mut Typed, n: u32) -> Option<bool>             // Some(false) inside remember { }
fn argument(cx: &Typed, call: u32, callee: &Callee, name: &str) -> Option<Option<u32>>  // by parameter name
fn argument_for(cx: &mut Typed, call: u32, name: &str) -> Option<Option<u32>>           // the same for every callee
fn in_loop(cx: &mut Typed, n: u32) -> Option<bool>
    // once per iteration: a for/while/do-while body, a while's condition, a lambda a stdlib
    // function calls per element (forEach, map, filter, repeat, …); let/run/apply/use… run in
    // place; Some(false) outside loops of its function (a for's range runs once); None in a
    // lambda passed elsewhere or kept, and in local functions and classes
```

`STDLIB_COLLECTIONS` is `["kotlin.collections", "kotlin.sequences"]`. `Callee::sig` has the
declaration (`name`, `kind`, `owner` = the class, or the package of a top-level function,
`member`, `recv`, `params`, `ret`).

### Edits (`rules::own::edit`)

```rust
fn rename_call(f: &KtFile, call: u32, new: &str) -> Option<Edit>   // the callee's name
fn delete_chained_call(f: &KtFile, call: u32) -> Option<Edit>      // `recv.call(…)` / `recv?.call(…)` → `recv`
```

Each answers `None` where the edit would lose a comment; report without the fix then. Edits are
byte ranges of the file as the engine read it; several edits of one fix must not overlap.

### Worked example 1: `MappedNullFiltering`

`xs.map { … }.filterNotNull()` → `xs.mapNotNull { … }`.

1. Syntax: the node is a `Call` named `filterNotNull` with no argument, the selector of a
   `DotQualified`/`SafeQualified` whose receiver is a call `map(…)` of one argument (qualified or
   on an implicit receiver). `.` then `.`, or `?.` then `?.`: a mixed chain would change the
   expression's type.
2. Types: every callee of `map` is the standard library's (`is_fun_in(c, "map",
   STDLIB_COLLECTIONS)`) on `Iterable`, `Sequence`, `Array` or `Map` (`receiver_class`), the
   receivers with a `mapNotNull` of the same parameter (not `IntArray`, not `CharSequence`); every
   callee of `filterNotNull` is the standard library's. A `Flow`, the project's own `map`, a
   shadowing extension, an unresolved receiver: silent.
3. Report at `map`'s name; then the edits: `rename_call(map, "mapNotNull")` and
   `delete_chained_call(filterNotNull)`, unless the lambda names its label (`return@map`), `map` has
   type arguments (`mapNotNull`'s `R : Any` would refuse `Int?`), or a comment is in the way.

### Worked example 2: `RegexInLoop`

1. Syntax: a call `Regex(…)` whose arguments are all string literals without templates, or
   `"…".toRegex()` on such a literal with no argument (an option argument is silent).
2. Types: `constructs(cx, n, "kotlin.text.Regex")` or `calls_fun_in(cx, n, "toRegex",
   &["kotlin.text"])`: the project's own `Regex` class is not it.
3. Place: `in_loop(cx, n) == Some(true)`. Report at the call (or the qualified `"…".toRegex()`); no
   fix, the remediation says to hoist it into a `private val`.

## Tests

- `src/rules/own/tests.rs`: ids unique across every origin (and every alias), set names no other
  tool's, each rule in its set's module, heuristic ⇒ info and off by default, the lookups.
- `src/rules/own/ask.rs`, `edit.rs`, `src/ownfix.rs`, `src/config.rs` (`own_*`),
  `src/engine.rs` (`own_rules_are_suppressed_*`): the helpers, the tables, suppression.
- `tests/own_rules.rs` over `tests/fixtures/own/<Rule>/`:

  ```
  tests/fixtures/own/<Rule>/
    greenlight.toml      # [detekt] and [lint] enabled = false; the rule on
    src/Positive.kt      # what it reports (and fixes)
    src/Negative.kt      # what it must not report
    src/Suppressed.kt    # the @Suppress forms
    src/*.kt             # any other case (Unfixable.kt, Shadowed.kt)
    expected.txt         # the text report's lines
    fixed/src/*.kt       # rules with a safe fix: the files fix --greenlight changes, as it leaves them
  ```

  The test checks `expected.txt`, `fixed/` and that a second `fix --greenlight` changes nothing,
  silence without libraries and with `--no-types`, the family off without tables and with the
  kill switch, the baseline, the JSON and SARIF shapes, `rules`/`explain`, and that each rule's
  `Remedy::before` is reported, `after` is not and, for a safe fix, fixing `before` gives `after`.
  The typed runs read `GREENLIGHT_TEST_CLASSPATH` (`tools/ci/classpath.sh`), required under CI.
  A fixture of a rule about Android or Compose holds an empty file `lint-classpath`: its runs read
  `GREENLIGHT_TEST_LINT_CLASSPATH` (`tools/ci/lint-classpath.sh`: android.jar, AndroidX, Compose) and
  are skipped where that is not set (no Android SDK).

To make `expected.txt`: `greenlight check tests/fixtures/own/<Rule> --classpath
"$(tools/ci/classpath.sh)" --no-cache | grep -v '^greenlight:'`, and read every line.
