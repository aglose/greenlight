# Probe findings: how detekt runs a plugin's rules (1.23.8, 2.0.0-alpha.5, 2.0.0-alpha.7)

Every answer below is **measured**: read from the outputs real detekt wrote for the probe rule sets
in `tools/rulesrc/probe/`, committed under `tests/fixtures/rulesrc/_probe/<version>/`. Regenerate
with `tools/rulesrc/run-probes.sh` (JDK 17 or 21, `kotlinc`; the jars are fetched by checksum).
Where something was not measured, it says so.

Toolchain of the committed run: `kotlinc-jvm 2.2.0`, Java 17.0.11, the three `detekt-cli-*-all.jar`
of `jars.sha256`. Inputs: `probe/src/FileA.kt`, `probe/src/FileB.kt` (main probe) and
`probe/config-src/` (configuration probe, section 8).

| Output | Run |
| --- | --- |
| `expected.xml`, `baseline.xml` | project config (`detekt1.yml` / `detekt2.yml`), no `--build-upon-default-config` |
| `expected-build-upon-default.xml` | the same, with `--build-upon-default-config` |
| `expected-empty.xml` | an empty project config (`empty.yml`) |
| `expected-empty-build-upon-default.xml` | the empty config, with `--build-upon-default-config` |
| `expected-no-config.xml` | no `--config` at all |
| `config/expected.xml`, `config/baseline.xml` | configuration probe (`config1.yml` / `config2.yml`) |
| `config/expected-all-rules.xml` | the same, with `--all-rules` |

All runs pass `--disable-default-rulesets` and `--base-path` (the probe directory).

## 1. Compiling a rule module against the CLI jar

`kotlinc -jvm-target 17 -Xskip-metadata-version-check -cp detekt-cli-<ver>-all.jar` compiles both
probe modules of each generation (1.x API against 1.23.8; 2.x API against alpha.5 and alpha.7), and
the CLI loads the jar with `--plugins`. No other dependency is needed.

## 2. Visit order (`ProbeVisitOrder`)

Identical in all three versions, on `FileB.kt` (`class SecondFileClass { fun secondFun() = 0 }`):

```
preVisit; visit:before; visitKtFile:before;
visitClass:before(SecondFileClass); visitClassOrObject:before(SecondFileClass); visitNamedDeclaration:before(SecondFileClass);
visitNamedFunction:before(secondFun); visitNamedDeclaration:before(secondFun);
visitNamedDeclaration:after(secondFun); visitNamedFunction:after(secondFun);
visitNamedDeclaration:after(SecondFileClass); visitClassOrObject:after(SecondFileClass); visitClass:after(SecondFileClass);
visitKtFile:after; visit:after; postVisit
```

- `preVisit`, then `visit` (whose `super.visit` calls `visitKtFile` through `accept`), then
  `postVisit`; a report made after `super.visit` returns is kept (`afterVisit=visit:after`).
- Each element goes to the most specific `visit*` method; its default body delegates up the
  `KtVisitor` chain (`visitClass` → `visitClassOrObject` → `visitNamedDeclaration` → …), and the
  children are visited from the bottom of that chain, inside every `before`/`after` pair.
- KDoc: on `FileA.kt`, `visitKtElement` sees `KDocLink([helperCall])` and `KDocName(helperCall)`
  and no other KDoc element (`KDoc`, `KDocSection` and `KDocTag` are not `KtElement`s): the walk
  enters KDoc comments.

## 3. Pruning (`ProbePrune`)

All three versions: `visitClass` without `super.visitClass(klass)` on `class Pruned` visits nothing
inside it (`visited:shouldNotVisit` is never reported). On `class Kept`, reports made before and
after `super.visitClass` come in the order made: `before-super:Kept`, `visited:shouldVisit`,
`after-super:Kept` (1.23.8 and alpha.5 write the report in that order; alpha.7's checkstyle report
is sorted, section 9).

## 4. `Entity` locations and baseline signatures (`ProbeEntities`)

Locations are the same in all three versions (`FileA.kt`):

| Element | `Entity.from(element)` | `Entity.atName(element)` | `Entity.from(element.nameIdentifier)` |
| --- | --- | --- | --- |
| `class Outer`, KDoc on lines 5-7, name on line 8 | 5:1 (the KDoc) | 8:7 | 8:7 |
| `val prop`, `//` comment on line 9, name on line 10 | 9:5 (the comment) | 10:9 | 10:9 |
| `fun method`, KDoc on lines 12-14, name on line 15 | 12:5 (the KDoc) | 15:9, twice (a duplicate report is kept) | 15:9 |
| `helperCall(x) { it + 1 }` (a call) | 16:9 | | |
| unnamed `companion object`, KDoc on line 20 | 20:5 (the KDoc) | 20:5 (no name: the element) | (none) |
| `companion object NamedComp` on line 39 | 39:5 | 39:22 | 39:22 |
| the file (`Entity.from(file)`) | 1:1 | | |

So `Entity.from` starts at the element's PSI text range, which takes in a KDoc or a leading `//`
comment bound to the declaration.

Baseline IDs (`baseline.xml`; detekt keeps one entry per distinct ID):

| | 1.23.8 | 2.0.0-alpha.5 and alpha.7 |
| --- | --- | --- |
| Form | `Rule:File.kt$signature` | `Rule:File.kt:signature` |
| a file entity | `ProbeStateful:FileA.kt$com.example.probe.FileA.kt` | `ProbeStateful:FileA.kt:com.example.probe.FileA.kt` |
| a function | `ProbeEntities:FileA.kt$Outer$fun method(x: Int): Int` | `ProbeEntities:FileA.kt:Outer$fun method: Int` |
| a function without parameters | `ProbePrune:FileA.kt$Kept$fun shouldVisit(): Int` | `ProbePrune:FileA.kt:Kept$fun shouldVisit: Int` |

The other signatures are the same in both generations: `Outer`, `Outer$Outer`, `Outer$prop`,
`Outer$method`, `Outer$Companion`, `Outer$// Leading line comment on prop val prop: String =
"hello"`, `Outer$helperCall(x) { it + 1 }`, `WithNamedCompanion$NamedComp`,
`WithNamedCompanion.NamedComp$NamedComp`, `Kept`. (Which entity form produced which signature is
inferred from the element, since the baseline is deduplicated.)

## 5. One rule instance per file; `KtFile.name` (`ProbeStateful`)

- A fresh rule instance per file in all three versions: a field counting `visitKtFile` calls is 1
  on `FileA.kt` and 1 on `FileB.kt`, and the list of files seen holds only the current one.
- `KtFile.name`: the **absolute path** in 1.23.8, the **base name** (`FileB.kt`) in alpha.5 and
  alpha.7. `KtFile.virtualFilePath`: the absolute path in all three, in 1.23.8 with one more
  leading `/` (the light virtual file's path, `"/" + name`): a one-rule module reporting
  `name=[${file.name}] vf=[${file.virtualFilePath}]` over `/private/tmp/…/src/A.kt` printed
  `name=[/private/tmp/…/src/A.kt] vf=[//private/tmp/…/src/A.kt]` on 1.23.8 and
  `name=[A.kt] vf=[/private/tmp/…/src/A.kt]` on alpha.5 and alpha.7. The path is the input made
  absolute and normalized (`toAbsolutePath().normalize()`), symbolic links not resolved.

## 6. Activation, the module's `config/config.yml`, options and severity

The module ships `config/config.yml` (`ProbeRuleSet: active: true`, every probe rule
`active: false` except `ProbeDefaultInactive: active: true`; `ProbeBundledOption` has
`bundledOpt: 'from-bundled-config'`). The project config turns the probe rules on, but names
neither `ProbeDefaultInactive` nor `ProbeNoBundledEntry`, and gives `ProbeBundledOption` no
`bundledOpt`. All three versions behave alike:

| Run | `ProbeDefaultInactive` (on only in `config.yml`) | `ProbeBundledOption`'s option | `ProbeNoBundledEntry` (in neither) |
| --- | --- | --- | --- |
| project config | does not run | `from-code-default` | does not run |
| project config + `--build-upon-default-config` | runs | `from-bundled-config` | does not run |
| empty config | does not run (nothing runs) | | does not run |
| empty config + `--build-upon-default-config` | runs (and nothing else) | | does not run |
| no `--config` | runs (and nothing else) | | does not run |

- A plugin's rule is **off unless a configuration in effect says `active: true`**.
- The module's `config/config.yml` is in effect with `--build-upon-default-config` or with no
  `--config` at all, never otherwise; the project's file wins over it, key by key.
- Options: with `strOpt`, `intOpt`, `boolOpt`, `listOpt` (`by config(…)`) and `rawKey`
  (`config.valueOrDefault(…)`) in the project config, the rule sees the project's values
  (`str=project-str int=99 bool=true list=p1|p2 raw=project-raw`); with none anywhere, the code's
  default.
- Severity in the checkstyle report: default `warning` in 1.23.8, `error` in alpha.5 and alpha.7;
  `severity: warning` under the rule gives `warning` (section 8 has the rule-set level).

## 7. Empty 1.x message (`ProbeEmptyMessage`, 1.23.8 only)

`report(CodeSmell(issue, Entity.from(file), ""))` is written with the issue's description as the
message (`Issue description fallback text`).

## 8. Configuration keys detekt reads for a plugin's rule (configuration probe)

`probe/config1` (1.x) and `probe/config2` (2.x): rule set `CfgSet` (`active: true`,
`severity: info`) with eight rules that each report every class of `config-src/` at its name, and
rule set `CfgSet2` with no `active` key. alpha.5 and alpha.7 report the same findings.

| Key / form | 1.23.8 | alpha.5 and alpha.7 |
| --- | --- | --- |
| `severity:` under the rule set only | the rule's findings are `info` | `info` |
| `severity: warning` under the rule, `info` under the set | `warning` (the rule's wins) | `warning` |
| no `severity:` anywhere (`CfgSet2`) | `warning` | `error` |
| `aliases: ['CfgAliasName']`, `@Suppress("CfgAliasName")` | **the run fails**: `Rule.getAliases` casts the list to `Set` (`ClassCastException`); so `config1.yml` leaves the key out | suppressed |
| `override val defaultRuleIdAliases = setOf("CfgDefaultAliasName")`, `@Suppress("CfgDefaultAliasName")` | suppressed | (no such member in 2.x) |
| `ignoreAnnotated: ['CfgSkip']`, `@CfgSkip class Annotated` | not reported | not reported |
| `excludes: ['**/Excluded.kt']` | no finding in `Excluded.kt` | no finding in `Excluded.kt` |
| `@Suppress("CfgSet:CfgClassReporter")` | that rule suppressed, others not | the same |
| `@Suppress("CfgSet")` | every rule of `CfgSet` suppressed, `CfgSet2`'s not | the same |
| rule set without `active`, rule `active: true` (`CfgSet2`) | runs | runs |
| `--all-rules`, a rule the configuration does not name (`CfgNotConfigured`) | **runs** | **does not run** |

Not measured: `--all-rules` on a rule the configuration names with `active: false` or without
`active`; `--all-rules` together with `--build-upon-default-config`; `includes`.

## 9. Report order

1.23.8 and alpha.5 write the checkstyle report's errors file by file, not sorted by position
(within a file, in the order the rules ran and reported). alpha.7 sorts them by file, then line,
column, rule id and message (inferred: every line of the three alpha.7 reports fits that key).

## 10. A provider listed in the other generation's services file

A copy of `probe/config2` (2.x API) whose services file is renamed to
`META-INF/services/io.gitlab.arturbosch.detekt.api.RuleSetProvider`, run by alpha.7 with
`config2.yml`: detekt does not load the provider, and the run fails on configuration validation
(`Property 'CfgSet' is misspelled or does not exist`). Not kept as a probe output; to repeat it,
copy `probe/config2`, rename the file and run `oracle.sh --version 2.0.0-alpha.7 --rules COPY
--src probe/config-src --config probe/config2.yml --out-xml OUT --no-baseline probe`. The other
direction (a 1.x provider in `dev.detekt.api.RuleSetProvider`, run by 1.23.8) was not measured.

## 11. Type resolution: `RequiresAnalysisApi` rules in `--analysis-mode full` (typed probe)

Measured with `detekt-cli-2.0.0-alpha.5-all.jar` and `detekt-cli-2.0.0-alpha.7-all.jar`; both
**report the same findings, line for line** in every run below (alpha.7 only writes them in a
different order, section 9). 1.23.8 has no Analysis API and is not part of this probe.

Toolchain: JDK 21.0.6 Adoptium (`JAVA_HOME`, also detekt's `--jdk-home`), `kotlinc-jvm 2.2.0`
(compiles the rule modules), classpath = the list `tools/ci/classpath.sh` prints (kotlin-stdlib
2.4.21, kotlinx-coroutines 1.9.0; `java.base.jmod` is dropped by `oracle.sh`, as
`tools/types/oracle.sh` does). alpha.5 accepts that stdlib (metadata 2.4) with no complaint, so
no other pin was needed. Flags: `--analysis-mode full --classpath ... --jdk-home ...`, no
`--jvm-target`; the oracle fails when the log reports compiler errors unless
`--allow-compiler-errors`.

Regenerate (maintainers; `PROBES=typed` is part of the default `all` too):

```sh
export JAVA_HOME=<a JDK 21>
PROBES=typed     tools/rulesrc/run-probes.sh 2.0.0-alpha.5 2.0.0-alpha.7
PROBES=transform tools/rulesrc/run-probes.sh 2.0.0-alpha.5 2.0.0-alpha.7
PROBES=symbol    tools/rulesrc/run-probes.sh 2.0.0-alpha.5 2.0.0-alpha.7   # section 11.9 only
PROBES=call      tools/rulesrc/run-probes.sh 2.0.0-alpha.5 2.0.0-alpha.7   # sections 11.10 and 11.11
PROBES=mapping   tools/rulesrc/run-probes.sh 2.0.0-alpha.5 2.0.0-alpha.7   # section 11.11 only
```

| Output (`_probe/<version>/typed/`) | Run |
| --- | --- |
| `explore.xml` | detekt only (`probe/typed2-explore`): every field through `runCatching`; full mode, classpath |
| `explore-no-classpath.xml` | the same with no `--classpath` (JDK only; 40 compiler errors accepted) |
| `explore-broken.xml` | the same over `probe/typed-broken-src` (unresolved names; compiler errors accepted) |
| `expected.xml`, `baseline.xml` | the parity rules (`probe/typed2`: `ProbeReturnType`, `ProbeNotBoolean`, `ProbeNullable`, `ProbeClassIdForms`, `ProbeBooleanNaming`, `ProbeDeclarationHelper`, `ProbeDeclarationHelperExpr`) over `probe/typed-src`, full mode |
| `expected-light.xml` | the same in light mode (detekt's default): **empty**, rules that `RequiresAnalysisApi` do not run |
| `expected-no-classpath.xml` | the parity rules with no `--classpath` |
| `expected-broken.xml` | the parity rules over `probe/typed-broken-src` |
| `expected-state.xml` | `probe/typed2-state` over `probe/typed-state-src` (section 11.6) |
| `expected-platform.xml` | the parity rules over `probe/typed-platform-src`, full mode, classpath (section 11.7) |
| `symbol-explore.xml`, `symbol-explore-no-classpath.xml`, `symbol-explore-broken.xml`, `symbol-explore-function-type.xml` | detekt only (`probe/typed2-symbol-explore`): `KtParameter.symbol` and `mainReference.resolveToSymbol()` through `runCatching`, over `probe/typed-symbol-src` (with and without `--classpath`), `probe/typed-symbol-broken-src` and `probe/typed-symbol-fntype-src` (section 11.9) |
| `expected-symbol.xml`, `expected-symbol-no-classpath.xml`, `expected-symbol-broken.xml` | the symbol parity rules (`probe/typed2-symbol`) over `probe/typed-symbol-src` (with and without `--classpath`) and `probe/typed-symbol-broken-src` (section 11.9) |
| `call-explore.xml`, `call-explore-positions.xml` (each also `-no-classpath`), `call-explore-broken.xml` | detekt only (`probe/typed2-call-explore`): `resolveToCall()` of every simple name, `successfulVariableAccessCall()` and its `symbol` through `runCatching`, over `probe/typed-symbol-src` and `probe/typed-call-src` (with and without `--classpath`) and `probe/typed-symbol-broken-src` (section 11.10) |
| `expected-call.xml`, `expected-call-positions.xml` (each also `-no-classpath`), `expected-call-broken.xml` | the call parity rules (`probe/typed2-call`, issue 183's rule among them) over the same (section 11.10) |
| `mapping-explore.xml`, `mapping-explore-no-classpath.xml`, `mapping-explore-broken.xml` | detekt only (`probe/typed2-mapping-explore`): `resolveToCall()` of every call, its candidates, `singleFunctionCallOrNull()`, `successfulFunctionCallOrNull()`, the call's `symbol` and `valueParameters`, `argumentMapping` entry by entry, through `runCatching`, over `probe/typed-mapping-src` (with and without `--classpath`) and `probe/typed-mapping-broken-src` (section 11.11) |
| `expected-mapping.xml`, `expected-mapping-no-classpath.xml`, `expected-mapping-broken.xml` | the function call parity rules (`probe/typed2-mapping`, issue 183's forwarding rule among them) over the same (section 11.11) |

`_probe/<version>/transform/{expected.xml, baseline.xml, expected-defaults.xml}` is the
`by config(default) { transform }` probe (`probe/transform2`, light mode, section 11.4).

Rule sets and rules: the CLI reports a rule as `source="detekt.<RuleName>"` as before; a rule set
id needs at least two characters (`RuleSetId("S")` fails validation).

### 11.1 Gating

- Light mode runs no rule that implements `dev.detekt.api.RequiresAnalysisApi`: the whole
  parity probe gives an empty report (`expected-light.xml`). Full mode runs them.
- `.kts` files are analysed in full mode too: `Script.kts` has findings from four of the five rules
  (`ProbeNullable` has nothing to report there; the owner chain is `KtBlockExpression>KtScript`).
- `ProbeExplore` never threw: no field of any of the 257 declarations is `ERR:` in any run
  (classpath or not, broken source or not), so the parity probe has no input to hide.

### 11.2 What `returnType` answers, by probe case

`bool` = `isBooleanType`, `kb` / `jb` = `isClassType(kotlin/Boolean)` / `isClassType(java/lang/Boolean)`,
`null` = `isMarkedNullable`, `class` = the `classId` of the `KaClassType`. alpha.5 = alpha.7 in
every row.

| Probe case (file in `typed-src/`) | Declaration | alpha.5 and alpha.7 report |
| --- | --- | --- |
| written `Boolean`, `Boolean?`, `Int`, `String`, `Unit` (`Known.kt`) | `val` / `var` / plain constructor parameters, members, top-level, object, companion | the written class; `bool` iff Boolean; `null` iff `?`; `kb` = `bool` |
| `const val X = true`, `const val X: Boolean = false` | companion / object / top level | Boolean (`bool`, `kb` true) |
| inferred `const val` / literal: `= 3`, `= -1`, `= 7L`, `= 'c'`, `= "s"`, `= 1.5` | `Known.kt` | `Int`, `Int`, `Long`, `Char`, `String`, `Double` |
| `= 3_000_000_000` (const or plain `val`) | `Known.kt` | **`kotlin/Long`**, not Int |
| literal `= true` / `= false` (no written type) | `topLiteralTrue`, `topLiteralFalse` | Boolean, not nullable |
| `typealias Flag = Boolean`, `NFlag = Boolean?`, `Text = String` | properties, parameters, `fun f(): Flag` | the expanded class (`classId` is `kotlin/Boolean`), nullability of the alias kept (`NFlag` is nullable); `bool`, `kb` true |
| `typealias JavaFlag = java.lang.Boolean`, `val x: JavaFlag?` | `JavaBoolean.kt` | `java/lang/Boolean`, nullable; `bool` false, `jb` true |
| `val jb: java.lang.Boolean?` / non-null / as a parameter | `JavaBoolean.kt` | `java/lang/Boolean` stays `java/lang/Boolean`: **`bool` false, `kb` false, `jb` true**, `null` follows `?` |
| `val jbString: java.lang.String?` | `JavaBoolean.kt` | `java/lang/String` (not `kotlin/String`): `isStringType` false |
| generic `<T> f(t: T, u: T?)`, `<T : Boolean>` | `Known.kt` | a type parameter type (`classId` null): every predicate false, `null` true for `T?` |
| `fun h(): Boolean`, `fun u() {}`, block body without a type, `fun e() = true` | `Known.kt` | `Boolean`, `Unit`, `Unit`, `Boolean` (expression body inferred) |
| `fun compute() = true`, `val a = compute()` (call initialiser) | `Inferred.kt` | Boolean (`bool` true), also through `if (x) true else null` -> `Boolean?` |
| `val b = listOf(1).isEmpty()`, `val c = !flag`, `1 < 2`, `"x" is String`, `x ?: false` | `Inferred.kt` | Boolean (stdlib on the classpath) |
| `val n = null` | `Inferred.kt` | `kotlin/Nothing`, nullable; `bool` false |
| `val g get() = true`, `by lazy { true }` | `Inferred.kt` | `Boolean`; the getter (accessor) and the `lazy` lambda also report `Boolean` |
| `val local = true` and call initialisers in a function body | `Inferred.kt` | Boolean (local properties are visited) |
| `catch (e: Exception)` parameter | `Known.kt` | `java/lang/Exception` |
| typed lambda parameters `{ flag: Boolean -> }`, typed `for (flag: Boolean in ..)` | `Known.kt` | `Boolean` |
| `(Boolean) -> Unit`, `suspend () -> Unit`, `((Boolean) -> Unit)?`, `Boolean.() -> Boolean` properties | `Known.kt` | a function type: `kotlin/Function1`, `kotlin/coroutines/SuspendFunction0`, `kotlin/Function1` (nullable), `kotlin/Function1`; every predicate false |
| parameters of a function type, named or not: `(flag: Boolean, count: Int) -> Unit` | `Odd.kt`, `Known.kt` | each a `KtParameter` (owner `KtFunctionType`), typed as written; unnamed ones have no name |
| `vararg flags: Boolean`, `vararg names: String`, `vararg maybe: Boolean?` | `Odd.kt` | **`kotlin/BooleanArray`, `kotlin/Array`, `kotlin/Array`**: `bool` false |
| setter parameter `set(value) { .. }` | `Odd.kt` | `Boolean` (written type of the property); the setter accessor itself is `Unit`, a getter is the property's type |
| context parameters `context(flag: Boolean) fun f()` | `Context.kt` | compile with no compiler error; owner `KtContextReceiverList`; the written type (`flag`: Boolean) |
| anonymous function `fun(flag: Boolean): Boolean`, `fun(flag) = flag` | `Odd.kt` | the function declaration is `Boolean` (unnamed); its parameter as written / inferred |
| primary and secondary constructor parameters, enum / data / value class, annotation | `Odd.kt`, `Known.kt` | the written type |
| untyped lambda parameter `{ flag -> }` (from `listOf(true).forEach`) | `Untyped.kt` | `Boolean`, from the call (**inferred**): the answer needs the stdlib |
| untyped `for (item in listOf(true))`, `for (i in 1..3)`, destructuring `(key, value)` | `Untyped.kt` | `Boolean`, `Int`, entries `Boolean` / `Int`: the loop parameter of a map entry is `kotlin/collections/Map.Entry` |
| `System.getProperty(..)`, `java.lang.Boolean.valueOf(..)`, `java.lang.Boolean.TRUE` (Java declared, platform type) | `Platform.kt` | a **flexible type** (no `classId`): `bool` false, `kb` false, `jb` false, `null` false. detekt does not call a platform `Boolean!` a Boolean |
| `Optional.of(true).get()` (a type parameter of Java substituted by Kotlin's `Boolean`) | `Platform.kt` | `Boolean` (not flexible) |
| `val x: Boolean = Optional.of(true).get()` | `Platform.kt` | `Boolean` (written) |
| `Script.kts`: written and inferred | `Script.kts` | reported; same answers as in a `.kt` file |
| `override val isFlag: Boolean`, abstract and open members | `Known.kt` | the declared type, no difference for `override` |

### 11.3 `isClassType` and `ClassId`

- `ClassId(FqName("kotlin"), Name.identifier("Boolean"))`, `ClassId.topLevel(FqName("kotlin.Boolean"))` and
  `ClassId.fromString("kotlin/Boolean")` are `==` (`ProbeClassIdForms`: `equal=true`) and
  `isClassType` answers the same for all three.
- `ClassId(FqName("kotlin.collections"), Name.identifier("Map.Entry"))` matches a `Map.Entry`
  (the `classId` is `kotlin/collections/Map.Entry`): a dot in the `Name` is not validated.
- `isClassType` ignores nullability (`Boolean?` is `kb` true) and is false for flexible, type
  parameter and error types.
- `ClassId.fromString("java/lang/Boolean")` is true exactly for a written `java.lang.Boolean`.
- `isBooleanType` is the same as `isClassType(kotlin/Boolean)` in every row of `expected.xml`.

### 11.4 `by config(default) { transform }` (`probe/transform2`, light mode)

`ProbeOptionsTransform` (`allowed: Regex by config("^(is|has)", String::toRegex)`,
`names: List<String> by config("a,b") { it.split(",") }`,
`unique: Set<String> by config("x,y,x") { it.split(",").toSet() }`,
`count: Int by config("3") { it.toInt() }`, `upper: String by config("up") { it.uppercase() }`).

| Run | Reported (alpha.5 = alpha.7) |
| --- | --- |
| project config `allowed: '^(has\|Xt)'`, `names: 'other,x'`, `unique: 'a,b'`, `count: '9'`, `upper: 'down'` | `allowed=^(has\|Xt) names=other\|x unique=a\|b count=10 upper=DOWN`; `hasThing`, `Xtra` match the regex; `other`, `x` are in `names`; `a` is in `unique` |
| `active: true` only | `allowed=^(is\|has) names=a\|b unique=x\|y count=4 upper=UP`: the transform runs on the default too; the `Set` drops the duplicate `x` |

`$allowed` prints the pattern (`Regex.toString`), as `BooleanPropertyNaming`'s message does.

### 11.5 No classpath, broken source

- **No `--classpath` (JDK only, `expected-no-classpath.xml`)**: the written built-in types
  (`Boolean`, `Int`, `String`, `Unit`), `java.lang.*` types, aliases and literals are answered
  exactly as with the classpath (no row differs). What needs the stdlib becomes an **error type**
  with `bool` false and `null` false: `listOf(1).isEmpty()`, `by lazy { true }`, `.first()`, untyped
  lambda / loop parameters from stdlib calls. So a **negated** rule (`!isBooleanType`) reports there
  (`not Boolean: inferredStdlib`, `not Boolean: flag`, ...) where it does not report with the stdlib:
  detekt over-reports on a missing classpath, greenlight must not follow it. The log says
  `There were 40 compiler errors found during analysis`; detekt still exits normally.
- **Unresolved names (`expected-broken.xml`)**: `val x: Missing = true`, `val y = missingCall()`, a
  parameter of an unresolved type and an unresolved return type are error types
  (`ClassErrorType`): `bool` false, `kb` false, `null` false, `isClassType` false, no throw;
  `val z: Boolean = missingBoolean` is still `Boolean`. A negated rule reports them.
- A run with compiler errors still writes its report and exits normally; `oracle.sh` stops on
  them unless `--allow-compiler-errors`, so a golden made over clean source is never made over
  an unresolved one by accident.

### 11.6 Rules with state between visits (`probe/typed2-state`, `expected-state.xml`)

- detekt makes one rule instance per file: a `var` field starts fresh on every file (alpha.5 and
  alpha.7 agree). `ProbeFirstBoolean` (a `done` flag set after `isBooleanType`) reports only the
  first Boolean property of each file; `ProbeAllBoolean` (a counter of non-Boolean properties
  read by `visitKtFile` after `super`) and `ProbeNoBoolean` (a flag read the same way) report on
  the file at 1:1.
- Over `typed-state-src`, the property greenlight cannot type is inferred from a JDK call
  (`System.getenv("X").isEmpty()`, `.length`): detekt types it (`Boolean`, `Int`), so it reports
  `first boolean: first` (not `second`), no `all booleans` on `Count.kt` and no `no Boolean
  property` on `Inferred.kt`. Withholding that one node and walking on would report all three
  wrongly; greenlight withholds those files whole for these rules.

### 11.7 Inferred types through Java members (`probe/typed-platform-src`, `expected-platform.xml`)

- A Java method whose result is a type parameter of its class gives a **platform type** once
  inference binds it: `AtomicReference(true).get()` and `Optional.of(true).orElse(false)` are
  `Boolean!`, and `isBooleanType` is **false** for them (a flexible type is no class type), as for
  `java.lang.Boolean.valueOf("true")` and `java.lang.Boolean.TRUE`. So is anything that passes such
  a value on unchanged: `if (c) ref.get() else false`, `run { ref.get() }`, `(ref.get())`, a getter
  `get() = ref.get()`, `listOf(ref.get()).first()`, a property or function that returns it.
- What makes it a plain `Boolean` again: `!!`, `?: false`, `== true`, `&&` / `||`, `!x`, `.not()`,
  `.and(true)`, `as Boolean`. A Java `boolean` result (`AtomicBoolean().get()`,
  `Boolean.getBoolean`, `Objects.equals`) is `Boolean`, and so are the members Kotlin maps
  (`ArrayList.get`, `HashMap.getOrDefault`, `Optional.get`, whose signature the compiler enhances).
- alpha.5 and alpha.7 report the same 147 findings (199 with the helper rules of section 11.8).
- greenlight's resolver binds `V := kotlin.Boolean` and loses the platform flag (`sem::ty::subst`):
  `types.rs` answers an inferred `Boolean` only where its value expression can be no platform type
  (`not_flexible`), and withholds the rest (the Java `boolean` results and mapped members too).
  The test runs greenlight with the classpath detekt had, over `typed-src` and this source: no
  finding more than detekt.

### 11.8 `returnType` on a `KtDeclaration` (issue 167)

`KaExpressionTypeProvider` (`javap -c`, alpha.5 and alpha.7) has two `getReturnType` overloads:
the abstract `getReturnType(KtDeclarationWithReturnType)` and a deprecated default
`getReturnType(KtDeclaration)` whose body is `checkcast KtDeclarationWithReturnType` and a call to
the first. A `KaSession` helper whose parameter is a `KtDeclaration` (`p.returnType`) compiles to
the second.

- Parity rules `ProbeDeclarationHelper` (block-body helper, reports `integer via helper`) and
  `ProbeDeclarationHelperExpr` (expression-body helper, reports `integer` / `not integer` for every
  declaration), called for parameters, properties and named functions over `typed-src`: the
  answers are those of `ProbeReturnType`'s `int=` for the same declaration in every run
  (`expected.xml`, `-no-classpath`, `-broken`, `-platform`); alpha.5 = alpha.7.
- Explorer `ProbeExploreDeclaration` (through `runCatching`): on a named class, interface or
  object the helper throws **`ClassCastException`** (`declarationInt=ERR:ClassCastException`,
  18 in `explore.xml`); uncaught, that fails detekt's run. An enum entry (`Black`, `White`) does
  not throw: `KtEnumEntry` is a `KtDeclarationWithReturnType` (`kt-hierarchy.txt`), and answers
  `false`.
- greenlight: the `KtDeclaration` row casts as the bytecode does and stops with
  `ClassCastException` where the element is not a `KtDeclarationWithReturnType` (nothing
  reported for the rule); otherwise it answers as the `KtDeclarationWithReturnType` row, so an
  enum entry, an accessor or any declaration the resolver does not type is withheld.

### 11.9 `KtParameter.symbol` and `mainReference.resolveToSymbol()` (issue 172)

Declarations (javap, alpha.5 and alpha.7 alike): `symbol` is a member extension property of
`KaSymbolProvider`, a component of `KaSession`, overloaded per declaration class (`KtDeclaration`
-> `KaDeclarationSymbol`, `KtParameter` -> `KaVariableSymbol`, `KtNamedFunction`, `KtProperty`,
`KtConstructor`, `KtClassOrObject` (`classSymbol`), `KtObjectDeclaration`, `KtFunctionLiteral`,
`KtDestructuringDeclarationEntry`, `KtPropertyAccessor`, `KtTypeParameter`, `KtTypeAlias`,
`KtEnumEntry`, `KtFile`, `KtScript`, ...): a receiver statically a `KtParameter` binds the
`KtParameter` one. `resolveToSymbol(KtReference): KaSymbol?` is a member of `KaResolver`.
`mainReference` is a top-level extension of `org.jetbrains.kotlin.idea.references`
(`ReferenceUtilsKt`) with four overloads, `KtSimpleNameExpression` -> `KtSimpleNameReference`,
`KtReferenceExpression` -> `KtReference`, `KDocName`, `KtElement` -> `KtReference?`; the
`KtElement` and `KtReferenceExpression` bodies check `instanceof KtSimpleNameExpression` and call
the first, so a name expression gets its `KtSimpleNameReference` whatever the static receiver.
`name` is `KaNamedSymbol`'s (`org.jetbrains.kotlin.analysis.api.symbols.markers`).

Probe sources: `typed-symbol-src/` (`Issue.kt`, the issue's input; `Kinds.kt`, every kind of
parameter; `References.kt`, names in every position, same-named declarations in nested scopes),
`typed-symbol-broken-src/` (an unresolved type and names), `typed-symbol-fntype-src/` (parameters
of function types). alpha.5 and alpha.7 report the same findings in every run.

Explorer (`ProbeExploreParameterSymbol`, `ProbeExploreReference`, `ProbeExploreSymbolLifetime`):

| Parameter (`Kinds.kt`, `References.kt`) | `symbol` | `name.asString()` |
| --- | --- | --- |
| named function, anonymous function, primary constructor (plain, `val`, `var`; enum, data), secondary constructor, explicit lambda parameter, setter, `vararg` | `KaFirValueParameterSymbol` | as written; a backticked name without its backticks (`in put`) |
| lambda `_` | `KaFirValueParameterSymbol` | `<unused var>` |
| destructuring lambda parameter `{ (key, value) -> }` | `KaFirValueParameterSymbol` | `<destruct>` |
| `for (loop in ..)`, `catch (error: ..)` | `KaFirLocalVariableSymbol` | as written |
| `for ((first, second) in ..)` | `KaFirLocalVariableSymbol` | `<destruct>` |
| context parameter `context(ctx: String)` | `KaFirContextParameterSymbol` | `ctx` |
| a function type's, named or not: `(fnParam: Int) -> Unit`, `(Int) -> Int` | **throws `KotlinIllegalArgumentExceptionWithAttachments`** (uncaught, it fails detekt's run) | - |

For every parameter that does not throw, two `symbol`s of it are `==` (also from two sessions),
and `symbol.psi` is the parameter. A symbol kept past its session still answers `name`, `==`
(to one of a new session), `toString` and `hashCode` without throwing.

`mainReference.resolveToSymbol()` of a name expression (`References.kt`, `Kinds.kt`), and which
parameter `symbol`s of the file are `==` to it:

| The name resolves to | Symbol | `==` to |
| --- | --- | --- |
| a parameter of the function, lambda, anonymous function, setter, secondary constructor (as an argument, an operand, a receiver, an initializer, a condition, `is`, a returned value, a default value) | `KaFirValueParameterSymbol` | exactly that parameter's `symbol` |
| a `for` variable, a `catch` parameter | `KaFirLocalVariableSymbol` | exactly that parameter's `symbol` |
| a context parameter | `KaFirContextParameterSymbol` | exactly its `symbol` |
| a primary constructor's plain parameter, from a property initializer or `init` | `KaFirValueParameterSymbol` | exactly its `symbol` |
| a primary constructor's **`val` / `var` parameter**, from an initializer, `init` or a member | `KaFirKotlinPropertyKtParameterBasedSymbol` (the property) | none |
| a local `val` / `var`, a `when` subject `val`, a destructuring entry (also of a lambda or `for`) | `KaFirLocalVariableSymbol` | none |
| `it` | `KaFirValueParameterSymbol` (`psi` the function literal) with the stdlib; **`null` with no classpath** | none |
| a top-level or member property, a library property, `field`, a class (`Unit`), a function (a callee) | property, backing field, class, function symbols | none |
| the callee of `fn()` where `fn` is a parameter | `KaFirValueParameterSymbol` | `fn`'s `symbol` |
| a named argument's label (`use(value = text)`) | the **callee's** parameter (`value` of `use`) | that parameter's `symbol` |
| an unresolved name (`missingName`, `unresolvedCall`) | `null` | - |
| a parameter of an unresolved type (`input: Missing`) | `KaFirValueParameterSymbol` | its `symbol` |

Same-named declarations in nested scopes resolve to the innermost one, by identity: `use(name)`
before `val name = 1` is the parameter, after it the local; in a lambda `{ name -> use(name) }` the
lambda's parameter, after the lambda the function's; in `fun inner(name: String)` nested in
`fun outer(name: String)` the inner one's (and `==` to the outer's `symbol` is false); in a
`for (name in ..)` body the loop variable; in `catch (error: ..)` the catch parameter.

With no classpath, every parameter and local resolves as with it; only library calls, `it` and
library types become `null` (`symbol-explore-no-classpath.xml`).

Parity rules (`probe/typed2-symbol`): `ParameterCheck` (the issue's rule, verbatim),
`ProbeParameterName` (every parameter's `symbol.name`), `ProbeArgumentIsParameter` (a call
argument's `resolveToSymbol()` `==` a parameter `symbol` of the nearest enclosing function),
`ProbeArgumentOwner` (each enclosing function, nearest first), `ProbeArgumentDeclaration` (the
parameter of the file whose `symbol` is `==`, by offset). 122 findings over `typed-symbol-src`, the
same with and without the classpath; 14 over the broken source (`missingName`: "no parameter").
The issue's case: `Avoid input` at `Issue.kt:3:10`, nothing on line 4.

greenlight (`types.rs`, `detekt/analysis.rs`): `KtParameter.symbol` answers for every kind above
(names as measured; another unnamed or `_` one's `name` is unknown) and stops with
`KotlinIllegalArgumentExceptionWithAttachments` on a function type's parameter.
`resolveToSymbol()` answers, by `Sem::resolve_value`, a name in a value position (not a callee,
a selector, a label, a type, a callable reference; the positions are 11.10's) that resolves to a parameter, a local
`val` / `var` or `when` subject, a destructuring entry, or a constructor's plain parameter from the
class body; everything else (a constructor's `val` / `var` parameter, `it`, properties, functions,
classes, library declarations, unresolved names) is unknown at the call, withheld. Symbols are
`==` exactly when they stand for the same node. A symbol used after its session stops (detekt
answers there: greenlight reports less, never more).

### 11.10 `resolveToCall()`, `successfulVariableAccessCall()` and the call's `symbol` (issue 183)

Declarations (javap, alpha.5 and alpha.7 alike, bodies included): `resolveToCall(KtElement):
KaCallInfo?` is a member of `KaResolver` (a `KaSession` component; no other overload).
`successfulVariableAccessCall(KaCallInfo): KaVariableAccessCall?` is a top-level extension of
`org.jetbrains.kotlin.analysis.api.resolution` (`KaCallInfoKt`), whose body is `(this as?
KaSuccessCallInfo)?.call as? KaVariableAccessCall`; the same class has `successfulCallOrNull`,
`successfulFunctionCallOrNull`, `singleCallOrNull`, `singleFunctionCallOrNull`,
`singleVariableAccessCall`, `singleConstructorCallOrNull`, `successfulConstructorCallOrNull`,
`calls`. `symbol` of a call is a top-level extension of the same package on
`KaCallableMemberCall<S, C>` (`KaCallKt`: `partiallyAppliedSymbol.symbol`, which is
`signature.symbol`, `KaPartiallyAppliedSymbolKt`); a `KaVariableAccessCall` is a
`KaCallableMemberCall<KaVariableSymbol, …>`, so its `symbol` is a `KaVariableSymbol`. In a session
`x.symbol` of a variable access binds there: no `KaSymbolProvider.symbol` overload takes a call.
`KaSimpleVariableAccessCall` and its `simpleAccess` are deprecated (use `kind`).

Probe sources: `typed-symbol-src/` (section 11.9: the issue's input verbatim, every kind of
parameter, same-named declarations in nested scopes) and `typed-call-src/Positions.kt` (names in
the positions 11.9 did not have: imports, string templates, `!!`, `?.`, `?:`, prefix and `as`
operands, an index (also of an indexed assignment, `a[n] = n` / `a[n] += n`), `when` subjects and conditions, a `for` range, `throw`, a callee of a
function-typed value, a local `var` assigned and compound-assigned, `field`, enum entries, objects,
companions, extension and delegated properties, callable references, `it` in nested lambdas, a
constructor parameter shadowed by a property of its name, object and local class bodies), and
`typed-symbol-broken-src/`. alpha.5 and alpha.7 report the same findings in every run.

Explorer (`ProbeExploreCall`, every `KtSimpleNameExpression`):

| The name | `resolveToCall()` | `successfulVariableAccessCall()` | its `symbol` |
| --- | --- | --- | --- |
| a read of a parameter (function, lambda, anonymous function, setter, secondary constructor, `for`, `catch`, context parameter), of a local `val` / `var`, a `when` subject `val`, a destructuring entry (also of a lambda or `for`), a primary constructor's plain parameter from an initializer, an object or local class body, in every value position above (also the indexed value and the index of `a[n] = n` / `a[n] += n`) | `KaBaseSuccessCallInfo` | `KaBaseSimpleVariableAccessCall`, kind `VariableReadAccess` | the declaration's (`KaFirValueParameterSymbol`, `KaFirLocalVariableSymbol`, `KaFirContextParameterSymbol`): `==` to `mainReference.resolveToSymbol()` of the name and, for a parameter, to its `KtParameter.symbol`, by identity in every shadowing case of 11.9 |
| a local `var` assigned (`y = x`) | the same | kind `VariableWriteAccess` | the local's |
| a local `var` compound-assigned (`v += 1`) or incremented (`v++`) | the same | kind `VariableReadAccess` | the local's (the operator's own reference has a `KaCompoundVariableAccessCall`) |
| the callee of `fn(n)` (`fn` a parameter of a function type) | the same | a read | `fn`'s |
| a property (top-level, member, a constructor `val` / `var` from the class, extension, delegated, `const`, of a library: `length`, `MAX_VALUE`), an enum entry, `field` (read or written) | the same | a read or a write | the property's, enum entry's or backing field's (`==` to no parameter's) |
| `it` | the same with the stdlib; **`KaErrorCallInfo` with no classpath** | a read with the stdlib, else `null` | `KaFirValueParameterSymbol` named `it`, `psi` the function literal |
| the callee of a call (a function, a constructor, `lazy`, a local function), an infix or operator reference | `KaBaseSuccessCallInfo` of a `KaBaseSimpleFunctionCall` (`KaErrorCallInfo` for a library function with no classpath) | `null` | - |
| a package directive's name, an import's segments, `this`'s name, a class or object used as a value or qualifier (`Single`, `Unit`, `Shade.`, `Int.`), a callable reference (`::f`, `String::length`), a named argument's label, a label, `is`, `as`, `!!`, `?:`, `&&` | `null` | - | - |
| a type's name (`String` in `input: String`, an annotation's) | `null` where the type resolves; **`KaErrorCallInfo` where it does not** (`Missing`, and `Pair` with no classpath) | `null` | - |
| an unresolved name or call (`missingName`, `unresolvedCall`) | `KaErrorCallInfo`, no candidates | `null` | - |

With no classpath, every parameter and local is answered as with it; library calls, `it` and
library types become `KaErrorCallInfo`. Over broken source, a parameter of an unresolved type
(`input: Missing`) is still a successful read. A call info kept past its session still answers
`successfulVariableAccessCall()` in another session, and a symbol from it still answers `name` and
`==` (`ProbeExploreCallLifetime`).

Parity rules (`probe/typed2-call`): `ParameterCheck` (issue 183's rule, verbatim), `ProbeAccessName`
(every name's access symbol's name, or "no variable access"), `ProbeAccessIsParameter` (`==` a
parameter `symbol` of the nearest named function), `ProbeAccessDeclaration` (the parameter of the
file whose `symbol` is `==`, by offset), `ProbeAccessSameAsReference` (`==` to
`mainReference.resolveToSymbol()`), `ProbeNoCallInfo` (`resolveToCall() == null`). 616 findings over
`typed-symbol-src` (612 with no classpath), 672 over `typed-call-src` (668), 39 over the broken
source. The issue's case: `Read of input` at `Issue.kt:3:27`, nothing on line 4.

greenlight (`detekt/analysis.rs`, `types.rs`): `resolveToCall()` of a name expression answers
where `resolveToSymbol()` of it does (the same resolver question, `Sem::resolve_value`): a call
info whose `successfulVariableAccessCall()` is the access of that declaration, whose `symbol` is
that symbol. The value positions are those above (widened from 11.9's for both calls: a string
template's entry, `!!`, a prefix `-` / `+` / `!`, `as` / `as?`, an index and the indexed value (also in an indexed assignment), a
`when` subject and condition, a `for` range, `throw`); an assignment's target only for a local
`var`, the one measured. Everything else is unknown at `resolveToCall()`, so the rule reports
nothing for the node: a callee (a function call, or a variable access for `fn()`), `++` / `--`, a
type (`null` or an error, depending on resolution), a package or import segment, a class used as a
value, a callable reference, a label, a property, `it`, a context parameter (the resolver does not
resolve it), an unresolved name, and any element but a name expression. No `null` is answered.
Over the probe that is 225 of 612 (`typed-symbol-src`), 334 of 668 (`typed-call-src`) and 18 of 39
(broken) findings, 0 extra; the same with the classpath. A call info, a variable access or a
symbol used after its session, and `==` / `hashCode` / templates of a call info or an access, stop
(detekt answers there: greenlight reports less, never more).

### 11.11 `singleFunctionCallOrNull()`, `argumentMapping` and the call's `symbol` (issue 183)

Declarations (javap, alpha.5 and alpha.7 alike, bodies included): in `KaCallInfoKt`
(`org.jetbrains.kotlin.analysis.api.resolution`, so imported), `calls` is an error info's
`candidateCalls` or a success's `listOf(call)`; `singleFunctionCallOrNull()` is
`calls.singleOrNull { it is KaFunctionCall }` (so it is **non-null for a `KaErrorCallInfo` with one
function candidate**); `successfulFunctionCallOrNull()` is `(this as? KaSuccessCallInfo)?.call as?
KaFunctionCall`. `KaFunctionCall` has the members `valueArgumentMapping: Map<KtExpression,
KaVariableSignature<KaValueParameterSymbol>>`, `argumentMapping` (a default method returning
`valueArgumentMapping`, `@Deprecated` at `WARNING`: "Use 'valueArgumentMapping' or
'combinedArgumentMapping' instead"), `combinedArgumentMapping`, `contextArgumentMapping`
(`@KaExperimentalApi`), `partiallyAppliedSymbol` (deprecated) and `typeArgumentsMapping`; its
`symbol` is 11.10's `KaCallKt.getSymbol` extension (imported), a `KaFunctionSymbol`.
`KaVariableSignature` has `name: Name` and (from `KaCallableSignature`) `symbol`, members.
`KaFunctionSymbol` has `valueParameters` and `hasStableParameterNames`, and is no `KaNamedSymbol`
(no `name`); `KaValueParameterSymbol` has its own `name`.

Probe sources: `typed-mapping-src/Mapping.kt` (overloads `target(String)` / `target(String, Int)` /
`target(Int)`, named and swapped named arguments, a default, varargs (several, spread, named
spread, mixed with a default after them), a generic function with and without a type argument, an
extension, members (overloaded), a safe call, a primary and a secondary constructor, an `operator
invoke`, a function-typed value, trailing / parenthesized / named / labeled lambdas, lambdas into a
trailing vararg, a parenthesized argument, a literal, no arguments, library functions (`padStart`,
`maxOf`, `listOf`, `println`), Java (`Integer.parseInt`, `StringBuilder.append`), a function of
another file (`Other.kt`), nested calls, a local function, recursion, a call in `run { }`) and
`typed-mapping-broken-src/Broken.kt` (no overload fits, one candidate with a type mismatch, an
unresolved callee, too many arguments, a wrong argument name, a missing argument, an unresolved
argument, a trailing lambda into a vararg). alpha.5 and alpha.7 report the same findings in every
run (only the report order differs).

Explorer (`ProbeExploreFunctionCall` of every `KtCallExpression`, `ProbeExploreCallElements`,
`ProbeExploreMappingLifetime`):

| The call | `resolveToCall()` | `singleFunctionCallOrNull()` | `successfulFunctionCallOrNull()` | `argumentMapping` |
| --- | --- | --- | --- | --- |
| a project function, overload, generic, extension, member, safe call, constructor (primary, secondary), local function, function of another file | `KaBaseSuccessCallInfo` | `KaBaseSimpleFunctionCall` | the same | each argument's `getArgumentExpression()` (a parenthesized or labeled expression kept, a lambda as its `KtLambdaExpression`, a spread as the name after `*`, a named argument's value) to the parameter it fills, **in written order** (swapped named arguments: written order); every vararg argument to the vararg parameter; a default to nothing |
| `box(arg)` (`operator invoke`), `fn(input)` (a function-typed value) | the same | `KaBaseImplicitInvokeCall` | the same | to `invoke`'s parameter (`arg`; `p1` for a function type) |
| a library function (`padStart`, `maxOf`, `listOf`, `println`) | the same with the classpath; **`KaErrorCallInfo` with no candidates without it** | the call, or `null` without the classpath | the same | to the library's parameter names (`length`, `a` / `b`, `elements`, `message`) |
| Java (`Integer.parseInt`, `StringBuilder.append`) | `KaBaseSuccessCallInfo` (also without the classpath: the JDK) | the call | the same | `s`, `str` (the explorer's read of the callee symbol's location threw `NullPointerException`) |
| two candidates, none fits; an unresolved callee | `KaErrorCallInfo` | `null` | `null` | - |
| one candidate: a type mismatch / too many arguments / a trailing lambda into a vararg | `KaErrorCallInfo` | **the call** | `null` | `input → value` / the first argument only / the lambda unmapped |
| one candidate: a wrong argument name, a missing argument | `KaErrorCallInfo` | the call | `null` | empty |
| an unresolved name as an argument | **`KaBaseSuccessCallInfo`** | the call | the call | mapped |

`argumentMapping == valueArgumentMapping` in every case. Identity: a mapped signature's `symbol` is
`==` to the `KtParameter.symbol` of the callee's parameter where the callee is in the file
(functions, generics, members, extensions, constructors, a primary constructor's `val` parameter,
local functions), and to the matching item of the call's `symbol.valueParameters`; a library's,
Java's or another file's parameter is `==` to no parameter of the file. A signature's `name` is its
symbol's. Nested calls of one function have `==` symbols and parameter symbols. The callee name
expression and the qualified expression (`box.put(item)`) give the same call (same symbol, same
mapping); a `KtValueArgument` and a `KtValueArgumentList` give `null`. A call, a signature or a
symbol kept past its session still answers in another session.

Parity rules (`probe/typed2-mapping`): `ForwardCheck` (issue 183's use case, verbatim:
`singleFunctionCallOrNull()?.argumentMapping?.get(expression)` of each parameter passed on, "the
same-named parameter" or "parameter <name>"), `ProbeSingleFunctionCall`,
`ProbeSuccessfulFunctionCall`, `ProbeMappingEntries` (the mapping in order), `ProbeMappedParameter`
(the file's parameter whose `symbol` is `==`, by offset), `ProbeSignatureNames` (`name` and
`symbol.name`), `ProbeFunctionParameters` (`symbol.valueParameters`' names),
`ProbeMappedIsCalleeParameter` (`==` to an item of `symbol.valueParameters`), `ProbeCalleeCall`
(the callee name's call's mapping size). 497 findings over `typed-mapping-src` (462 without the
classpath), 56 over the broken source. The use case: `Forwards input to the same-named parameter`
at `Mapping.kt:24:37`, `Forwards input to parameter other` (the `Int` overload) at 26:41,
`Forwards first to parameter second` / `second to parameter first` at 29:68 / 29:83.

greenlight (`detekt/analysis.rs`, `types.rs`): `resolveToCall()` of a `KtCallExpression`, of a
qualified expression whose selector is one, and of the callee name of a call that is no variable
access, answers a function call where `call_args::resolve` resolves the call to one function or
constructor, stably, not through Java, not an implicit `invoke`, with every argument mapped
(`map_args`, a trailing lambda to the last, non-vararg parameter) and the candidates agreeing on
every argument's parameter name. `singleFunctionCallOrNull()` is that call (`null` for 11.10's
variable access); `argumentMapping` / `valueArgumentMapping` its mapping, in written order, keyed by
the argument expressions (`get` of any other key is `null`); a signature's `name` the parameter's.
Identity: a callee declared in the file gives its `KtParameter`s' symbols (11.9's, `==` by node);
a callee in another file or a library gives symbols `==` only to the same call's same parameter
and to no parameter of the file (the probe's "no parameter of the file"); anything else (a local
function's parameters, candidates of mixed origin) withholds `==` (`TypeUnknown`). The call's
`symbol.valueParameters` answers where every candidate has the same parameter names. Everything
else is unknown at `resolveToCall()`, so the rule reports nothing for the node: an implicit invoke,
Java, an overload the resolver cannot pick (with no classpath: one over `String` / `Int`; also
`maxOf`), an annotated or labeled trailing lambda, a callee that is no name, and every call that
does not compile (greenlight's resolver does not tell a fitting candidate from a mismatching one,
so no `null` and no error call is answered). Over the probe that is 392 of 446 (`typed-mapping-src`,
the classpath), 275 of 411 (no classpath) and 15 of 48 (broken) findings of the rules greenlight
runs, 0 extra. `successfulFunctionCallOrNull()` is refused by name (`KaCallInfo.successfulFunctionCallOrNull(…)`):
it differs from `singleFunctionCallOrNull()` only on a call that does not compile with one
candidate, which greenlight does not see. Also refused by name: `combinedArgumentMapping`,
`contextArgumentMapping`, `partiallyAppliedSymbol`, `typeArgumentsMapping`, `KaFunctionSymbol.name`
and every other member of a function call, a function symbol or a signature. A function call, a
signature or a function symbol used after its session, and `==` / `hashCode` / templates of a call
or a signature, stop (detekt answers there: greenlight reports less, never more).
