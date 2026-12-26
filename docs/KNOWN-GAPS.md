# Known gaps

What greenlight does not yet do as detekt 2.0.0-alpha.7 and lint 9.6 do, kept current as work lands.
`greenlight rules --unported` lists the issues that are not ported at all (they need types or the
compiled classes) with the reason for each; this file is about the ones that are.

The risks come first. An over-report (greenlight reports something the real tool does not) breaks
a pull request for no reason; a miss only lets something through that the deep tier (the real
tools, run off the pull request path) still catches.

## Over-report risks

- **Java sources.** greenlight does not parse `.java` source files, so findings inside Java files are
  missed (not over-reported). Project checks whose answer can live in Java
  (`DefaultUncaughtExceptionDelegation`, `CredentialManagerMisuse`, `MissingClass`,
  `ScheduleExactAlarm`, `SetAndClearCommunicationDevice`, `ReportShortcutUsage`,
  `BadConfigurationProvider`, `FirebaseMessaging`) already record `.java` file facts (`p.has_java()`
  / `p.has_java_in_module()` / `p.java_may_declare()`) and stay silent where Java could decide.
  The resolver does not ask that: a Kotlin file that names a library's class through a star import
  while a `.java` file of its own package declares a class of the same name gets the library's
  class, and so an extra finding of every check that looks for it (seen with Glance Wear's
  `GlanceWearWidgetService` and `RemoteTextStyle`).
- **Command-line layout manifests.** Outside Gradle, greenlight checks manifests below the root with
  the root's SDK levels; lint checks only the root project, or each top-level subproject with
  its own levels (12 extra findings in one probe). Gradle builds are not affected.
- **Gradle settings greenlight cannot evaluate.** lint checks see only the projects
  `settings.gradle(.kts)` includes. When the includes are not string literals (a loop, a list
  variable, a settings plugin) or a `projectDir` line is not `project("…").projectDir =
  file("…")` (or `File("…")`) with double quotes, every directory with a build script counts as a
  project, so a left-over module the settings leave out is still checked. A `src/` folder of a
  directory that is no project is left out either way.
- **`com.android.test` modules.** The Android Gradle plugin (measured with 9.6.0-alpha02) gives such
  a module no lint task, so lint reports nothing in it; greenlight's lint checks do run there
  (`MipmapIcons` does not).
- **Densities a published plugin sets.** Without a model, `IconDensities` and
  `IconMissingDensityFolder` ask a module for every usual density folder, though a plugin the build
  takes from a repository, or from a build included from outside the project, may keep only some
  ("The densities a build keeps", below).
- **A library whose resources are off** (`androidResources { enable = false }`, `buildFeatures {
  androidResources = false }`, or `android.library.defaults.buildfeatures.androidresources=false`): lint
  has none of its `res` directories. The icon checks and `MipmapIcons` know that where a build
  script or `gradle.properties` says so; the other resource checks still read a `res` directory left
  there, and the icon checks one a convention plugin turned off.
- **Resources of a source set lint's variant does not have.** `gradle lint` takes one variant (the
  debug one unless the build says otherwise) and reads none of `src/release/res`; the icon checks
  look at every `res` directory outside the test source sets.
  The same goes for Kotlin code: `src/release/kotlin` is checked, and only `lintRelease` reports it.
- **`build.gradle` beside `build.gradle.kts`.** Gradle takes the Groovy script; greenlight takes what
  the Kotlin one says (SDK levels, plugins, dependencies), but for `MipmapIcons` and the densities.
- **`<uses-sdk>` values with spaces.** `" 34"` is trimmed by greenlight and not by lint.
- **`SimilarGradleDependency` and the module that reads the catalogs.** lint reads
  `gradle/*.versions.toml` in one project's run (`isDesignatedGradleRootHolder`: the first
  `include(":x")` of the settings script, else the first direct subdirectory with a build script,
  else every application project), under that project's options. greenlight reports only when that
  project is an Android application, library or dynamic-feature module it recognises (by its
  plugin or the model), and silently otherwise: a JVM module with the `com.android.lint` plugin,
  a module behind a convention plugin with no model, a project directory set in a way greenlight
  cannot evaluate, a build with both `settings.gradle` and `settings.gradle.kts`, and, when every
  application project reads them, any but the root.
- **Library lint checks without a per-module model.** lint runs a check a library ships only where
  a `lint.jar` on the module's classpath has its issue (`NonObservableLocale` is in Compose UI's
  from 1.11). greenlight drops such a finding only when the model says which `lint.jar`s the module
  has (models from 0.2.4 on); with an older model, or none, every library check runs on every
  module, so a project on an older library release can get findings of an issue its release does
  not have. With `checkDependencies`, the covering app's `lint.jar`s judge a dependency's files in
  lint; greenlight goes by the dependency module's own (a miss, not an over-report, where the two
  resolve different releases). Whether a jar has an issue is whether its classes hold the id as a
  string; the ids `model --lint-jars` lists are read from `Issue.create` calls in the bytecode and
  can miss an issue created through a helper (listed then as nothing, not as a wrong id; a jar of
  the build's own in which no id is found is listed with its issues as unknown).
- **app_links_valid.rs** could report a split that lint drops when lint's manifest merger
  crashes (not modelled). A `@string/x` in a manifest is looked up in the modules on the
  manifest's module's compile classpath (`resource_scope.rs`): from the model where it says them,
  else from what the build scripts declare (direct dependencies, then `api` ones, those of the
  debug variant: not `release*` or the tests'); a dependency a convention plugin adds is then not
  seen, and a library defining the name ahead of the project modules in lint's order is not
  modelled. Where a script names a flavor's or another build type's configuration
  (`paidImplementation`), the value is taken only from a definition in the manifest's own module,
  and must agree with every module it depends on in any way.
- **ExifInterface** (lint-kt-08): shadowed local/same-file `ExifInterface` declarations and
  non-expression qualified names are guarded; remaining gaps are syntactic-only misses (cross-file
  type aliases, Java sources, and legacy `android.support.media.ExifInterface` classpath detection).
- **lint-kt-05 audit** (`hardware_id`, `service_cast`, `firebase_analytics`): audited for
  over-reports — fixed `ServiceCast` on `is`/`!is` checks, same-file `typealias` casts, and
  `getApplication()` `WifiManagerLeak`; fixed `HardwareIds` on shadowed `Build`/`SERIAL`,
  `catch (GooglePlayServicesNotAvailableException)` around direct reflection, and `is`/`!is`;
  fixed `InvalidAnalyticsName` on non-2-arg `logEvent`/`put*` and shadowed local `Bundle`
  variables. Remaining limitations are syntactic misses (cross-file type aliases, inferred
  receivers without type resolution).
- **UnusedAttribute in gradients.** lint 9.6 leaves alone, in a module that depends on AppCompat,
  every attribute of a `<gradient>` (or of an `<item>` in one) and `android:fillType`
  (`ApiDetector.isAttributeOfGradientOrGradientItem`); greenlight does too, measured with AGP
  9.3.2 in `lint-model/unused_attribute_appcompat`. Whether a module depends on AppCompat comes
  from the model (`Model::depends_on`), or from the classpath in lint's command-line layout. Where
  greenlight cannot tell, it leaves them alone: a miss, never an over-report. That is a module the
  model has no classpaths for, and a Gradle build with no model whose classpath has AppCompat
  (there it cannot tell which modules depend on it; with no model the hand-off keeps
  `UnusedAttribute` with lint unless the minSdk is known without one, from `[lint] min-sdk`, say).
  Its other exemptions are greenlight's too (`is_unused_attr_exempt`, by name, and
  `isAlreadyWarnedDrawableFile`, measured in `lint-types/api/unused_attribute_benign` and
  `unused_attribute_reported`).
- **Gradle script checks** (`gradle_dsl.rs`): a script that declares its own `String.invoke`
  makes lint read `"name"("group:artifact:1.+")` differently; greenlight still reads it as
  Gradle's.
- **LintImpl checks** (`lint_detector.rs`): a bad URL written twice in one detector is reported
  where it is first written, which assumes lint visits the class in that order.
- **UElementAsPsi** (`u_element_as_psi.rs`, fixtures `lint-types/u_element_as_psi/*`, made with
  `tools/lint/oracle-jdk.sh`): on by default, and like the LintImpl checks run only in a JVM
  module applying `com.android.lint`, on main sources. Every finding is at lint's place; what it
  leaves to lint (each case's `missed.txt`):
  - a value whose type is a type parameter (`member as PsiElement` with `member: T`), and a
    parameter typed by one (`fun <T : PsiElement> f(e: T)`, `fun <T : PsiElement> T.ext()`);
  - `if`, `when`, `try` and `?:` expressions as the value (lint takes the type the compiler
    infers from what is expected, which greenlight does not work out);
  - `return@label`, `this@Outer.u`, an array or map element assigned (`a[i] = u`), the
    arguments of a superclass constructor call (`: Base(u)`), of an object's `operator fun
    invoke`, of a data class's `copy`, of a generic Java method with overloads
    (`PsiTreeUtil.getParentOfType(u, …)`), and the defaults of a primary constructor's
    parameters;
  - what follows a call the resolver cannot settle in the same body (it may not return, so the
    flow knows no type after it);
  - `checkReceiver` on an implicit receiver (`containingFile` in a `UClass` extension or in
    `with(c) { }`), extension properties, library extension functions, and methods a `UElement`
    class of the receiver also declares: lint reports `UParameter.name` but not
    `UVariable.name`, which comes down to how the compiler resolves an intersection override and
    what `findMethodsBySignature` finds on a compiled class, so greenlight reports neither;
  - test sources when the module sets `checkTestSources = true` (lint then runs
    `JAVA_FILE_SCOPE` issues on them; greenlight never does);
  - main sources outside `src/main/java` and `src/main/kotlin` where greenlight has no
    `.greenlight/model` to name the module's source directories (a `sourceSets { main {
    kotlin.srcDir(…) } }` of the build script): greenlight reports only in those two, so that a
    stray `.kt` (in `src/main/resources`, or in no source set) that Gradle lint never analyses
    is not reported either.
- **Swarm Waves 1–4 fixtures made with lint 8.9** (the w7 audit). Every `expected.xml` those
  waves added was written by lint 8.9.0 (K1 UAST), not lint 9.6. Re-run with lint 9.6, 67 of 87
  matched; the fixtures that differed and could run under lint 9.6's command line were
  re-recorded with it and the checks fixed (DiffUtilEquals, NullSafeMutableLiveData,
  WrongStartDestinationType, UnsafeOptInUsageError, WrongThreadInterprocedural) or their new
  misses recorded below. The five remaining reports have now been re-recorded with
  9.6.0-alpha08. `tools/lint/gradle-typed.sh` reproduced 16 AppCompatMethod and 15
  NioDesugaring findings. AGP supplies the Android model the standalone CLI lacks.
  `tools/lint/oracle-jdk.sh` reproduced 40 more findings in `lint_detector/basic` and
  `lint_impl/basic` using JVM project descriptors.

## Dependency declarations handed to rules (`check_dsl_property_assignment`, #192)

Measured against the real lint 9.6 on `tests/fixtures/ported-gradle-lint` and
`tests/fixtures/ported-gradle-lint-conventions` (docs/CUSTOM-RULES.md, section 5); every one is a miss (a port of a `GradleScanner` reports less than its original,
never more), and Android Lint's own run still has them.

- **Declarations lint hands over that greenlight does not** (it cannot tell them without evaluating
  the script): a string template in the group or artifact (`"$group:a:1.0"`, `"${g}:a"`), a
  `"""…"""` string or an escape other than `\$ \" \\ \'`, `libs.x.get()`, `kotlin("stdlib")`,
  `platform(…)`, `enforcedPlatform(…)`, `testFixtures(…)`, `project(…)`, `files(…)`,
  `fileTree(…)`, a variable or `group + ":a:1.0"`, `api(…)` or another configuration than
  `implementation` in a block inside `dependencies { }` (`constraints { }`, `add { }`), and a string callee (`"implementation"(…)`). A port
  that needs one stays with lint.
- **Groovy `build.gradle`** has no declaration events: lint visits the script, greenlight never
  parses Groovy.
- **Modules greenlight cannot tell lint analyses** (`tests/fixtures/ported-gradle-lint-conventions`):
  without a model, a module that is an Android one only through a convention plugin
  (`id("example.android.library")`, no `android { }` in its script) or only through a catalog
  alias (`alias(libs.plugins.android.library)`, no `android { }`); with a model, a JVM module
  applying `com.android.lint` (lint runs a `GradleScanner` on its script; the model gives it no
  kind). And, as for every lint finding, a module whose script names no Android plugin while
  another module's does (`styled/` there, a convention plugin and `android { }`) is left out by
  the engine's module filter. Declarations are handed over only where greenlight can tell (the
  model's kind, or the script itself: docs/CUSTOM-RULES.md, "Which scripts"), so these are misses.
- **Named arguments are not a gap.** The brief for #192 assumed lint hands
  `implementation(dependencyNotation = …)` to `checkDslPropertyAssignment` and greenlight does
  not. The real lint does not: it routes a call with named arguments, one or several, to
  `GradleScanner.checkMethodCall`, so a port of `checkDslPropertyAssignment` has the same events
  (`undelivered/` in the reference fixture, lines 30 to 32). A check ported from
  `checkMethodCall` has its own callback since #211 (next section).
- **A named argument whose expression is annotated**: `implementation(dependencyNotation =
  @Suppress("X") libs.example.images)`. lint reads an argument's name from its expression's PSI
  parent, here the annotated expression, so it takes the argument as unnamed and hands the call to
  `checkDslPropertyAssignment` too (`calls/`, `mySet(dependencyNotation = @Suppress("X") …)`).
  greenlight does not hand it to the declarations callback: a miss. The method-call callback
  hands it over as lint does, unnamed and without the annotation.
- **Not a gap, for the record:** a `//noinspection Id` comment before the *first* statement of a
  `dependencies { }` block silences `Id` for the whole block in lint (the block starts at that
  statement), so the later statements of `suppress/` are quiet too; greenlight agrees (the same
  report, line by line).

## Calls of the dependency blocks handed to rules (`check_method_call`, #211)

Measured against the real lint 9.6 on the same fixtures (`calls/` holds the call forms;
docs/CUSTOM-RULES.md, "Method calls of the dependency blocks"). The scripts are those of the
declarations, with the same misses (Groovy, modules greenlight cannot tell lint analyses). Every one
below is a miss, and Android Lint's own run still has them.

- **Calls outside the dependency blocks.** lint hands *every* named call of a build script to
  `checkMethodCall` (`android { }`, `plugins { id(…) }`, `apply(plugin = …)`, `compileSdk {
  release(…) }`, top-level calls); greenlight hands over only those whose `parent` is
  `dependencies` or `declarativeDependencies`, or whose `parentParent` is `dependencies`.
- **Qualified calls and string callees in those blocks**: `project.dependencies.add(…)` (lint takes
  `parent` and `parentParent` from the receiver, and puts the location at its start) and
  `"implementation"(…)` (lint's `statement` is then `(`). A name in backticks, and a call whose
  trailing lambda has an annotation, are not handed over either (no real-lint reference for them).
- **Not gaps, for the record:** lint names no block for a call inside parentheses, a string
  template, `?:`, `as`, `is`, `!`, `!!`, `[…]`, `if`, or in a labelled lambda, so neither tool hands
  those over; and a string literal passed by name is in lint's `namedArguments`, as any other
  expression is (`calls/`, line 42), although `UastGradleVisitor` reads the name through the
  argument's PSI parent, which a string's UAST element could in principle not have. That PSI
  parent is why an argument whose expression carries an annotation (`group = @Suppress("X") "g"`)
  is unnamed in lint, its text without the annotation; greenlight hands it over the same way.
  `parentParent` is found by the same walk as `parent`, from the block's call: over a `return`
  (`run { return@run dependencies { … } }` has `run`), not over `?:` (`null ?: constraints { … }`
  inside `dependencies { }` has none), in both tools (`calls/`, the last blocks).

## A module that other modules check as a dependency (v0.2.4)

lint run by the Android Gradle plugin on a module with `checkDependencies = true` (the "main
project") judges the files of the modules it depends on as its own. greenlight follows it for the
checks measured against AGP 9.3.2 (`tests/fixtures/lint-model/check_dependencies`,
`private_resource`):

- **NewApi / InlinedApi** (and `UnusedAttribute` the same way, not measured): the module's own minSdkVersion and version checks
  decide whether a use is found at all; the main project's minSdkVersion and core library
  desugaring then decide whether it is reported, and its minSdkVersion is the message's "current
  min" when higher (`filterIncident`). A module several apps check is reported if one of them would
  report it. A module that also runs its own lint task is not judged a second time by its own
  options. Core library desugaring comes from the model's `desugar` record (so a convention
  plugin's setting counts), else from the module's build script text.
- **D8 backports** are lint's bundled list (`DesugaredMethodLookup.defaultDesugaredMethods`,
  `src/rules/lint/d8_backports.txt`). The Android Gradle plugin gives lint the build's own D8 list,
  which may hold methods this one does not: a call of such a method could be reported where lint
  is silent. Which classes core library desugaring covers is still greenlight's own list
  (`is_core_lib_desugared_api`), not the build's `desugar_jdk_libs` configuration.
- **PrivateResource**: what a dependency module defines is public in the modules that depend on it
  (all of its resources; a module declaring `<public>` resources is not modelled), and a Kotlin
  reference the main project's dependency closure defines is not reported. Kotlin references are
  located at the whole `R.type.name` expression.
- **UseKtx** (`require-present`): a suggestion is reported only where the extension's class is on
  the module's compile classpath in the model, or on `--classpath`; without either nothing is
  reported (a miss).
- **SpUsage / NegativeMargin** with `@dimen/x` defined in another module
  (`tests/fixtures/lint-model/cross_module_resources`, AGP 9.3.2 and 9.6.0-alpha02): lint looks in
  the use's own module first, then in the project modules on its compile classpath in the order
  they are declared (one reached through a dependency's `implementation` is not seen). greenlight
  decides a dependency's definition only with a model that says those modules for every debug
  variant alike, and stays silent (a miss) where the declaration order would decide: two
  dependencies with different values or files; a definition in a source set other than `main`
  (`src/debug/res`, `src/release/res`, a flavor's), in the module itself too (with or without a
  model); a `resValue` for the name in the module or a dependency; and, for
  SpUsage, `tools:ignore` on a dependency's definition (which lint under Gradle does not honour,
  measured). Without a model only the module's own definitions are looked at. A library (AAR)
  definition is never looked up (lint's SpUsage does not either; NegativeMargin's does, after
  every project module).

## Misses recorded by the w7 audit

- **Wakelock flow messages.** lint's `ControlFlowGraph` visits an `if` before its condition,
  names binary operators (`→ == →`), constructor calls (`<init>()`), thrown and declared
  exception types (`→ java.lang.InterruptedException exit`), desugars `?:`/`?.`, and walks into
  lambdas and loops in its own order. greenlight reports the "`release()` call is not always
  reached" finding only where the method has none of those (no loop, `throw`, lambda, `?.`, `?:`
  or object literal; plain branch conditions; exception edges only out of project functions
  without `@Throws` or Kotlin standard-library calls); elsewhere it leaves the finding to lint
  (`wakelock/adversarial_flow`: 13 missed). A project function with `@Throws` but an empty body
  lint also treats as throwing.
- **EnqueueWork** in a lambda whose value is unused (`val g = { wm.beginWith(w) }`,
  `xs.map { wm.beginWith(w) }`): lint reports, greenlight does not (`work_manager/adversarial`).
- **WrongThreadInterprocedural** wherever lint's breadth-first search has a choice: two
  thread-annotated entry points reaching the same call site, or one method with several
  violating calls (`l.a(); l.b()`). lint reports one path, picked by hash-map order, which
  differs between lint versions and between two runs of the same lint 9.6; greenlight reports
  none of them, nor any path that could meet one (`wrong_thread_interprocedural/basic` and
  `merged_paths`: 1 missed each; `adversarial`: 25, `contexts`: 10, these with the nodes the
  graph does not model: getters, constructors and `init` blocks, anonymous objects, callable
  references, Java sources).
- **WrongThread** on operator, index and infix calls (`l + 1`, `l[0]`, `l inf 1`), `super.f()`,
  a receiver of a type parameter or a nullable extension receiver, Java sources, a method that
  overrides two (lint takes the first supertype's), and a method of an enum entry
  (`thread/adversarial`: 9 missed, `thread/contexts`: 3).
- **UnusedAttribute** on `android:fontFamily` below API level 16: lint 9.6 reports it, adding
  "Did you mean `app:fontFamily` ?" in a project that depends on AppCompat, which greenlight does
  not tell; it leaves the attribute to lint (`api/unused_attribute_reported`: 1 missed).
- **Instantiatable** on a `sealed` Activity subclass (protected constructor): lint 9.6 reports
  "The default constructor must be public", greenlight does not (`missing_class/basic`).
- **UseSupportActionBar** after a smart cast or `as` cast to `AppCompatActivity`, and inside an
  anonymous or local `AppCompatActivity` subclass (`androidx_appcompat/use_support_action_bar`:
  5 missed, new in lint 9.6).
- **ConflictingOnColor**: three `on*` colours of a `Colors(…)` call that lint 9.6 (not 8.9)
  reports (`compose_material/conflicting_on_color`: 3 missed).
- **FragmentLiveDataObserve** with the receiver lint 9.6 names `null.onViewCreated`
  (`androidx_activity_fragment/unsafe_observer`: 1 missed).

## LaunchActivityFromNotification beside Java receivers (`notification_trampoline.rs`)

lint 9.6 reports `NotificationTrampoline` only for a receiver or service whose Java source it has,
and `LaunchActivityFromNotification` for every other one, Kotlin classes included. greenlight does
not read the Java class, so it says nothing where the `Intent` may name one
(`notification_trampoline/java_receivers`: 4 missed): a class it cannot resolve at all (a Java one
of another module too, which lint has only compiled and reports), an `Intent` in a property of
another file, and a variable set to a Java class's `Intent` in one place and to another in the last.
A class that only a star import or a default one gives (`String::class.java`), or a typealias of
one, is among them, because a Java class of the file's own package would hide it (`java_hidden`: 1
missed; `java_names`: 11 missed, with the `Intent`s of other files and of Java superclasses). It
also leaves to lint a receiver class declared inside a function (`kotlin_receivers`: 1 missed), a
`PendingIntent` kept in a `@JvmField` property (`properties`: 1 missed), a variable assigned in the
methods of a local class or in the body of a `do … while` whose condition reads it, and
`super.setContentIntent(…)` in a subclass of `NotificationCompat.Builder`.

A `var` of a constructor that an `init` block sets, `r.copy().pi`, `super.pi`, `this.pi` in a
lambda with a receiver and the property that overrides an interface's are left to lint too
(`class_members`: 13 missed, `assignments`: 6). Some of these are second reports: lint visits a
constructor whose parameters all have default values twice, and so a `@JvmStatic` function of a
companion object, and reports what is in it twice. greenlight reports it once.

## InstantAppCall (`instant_app.rs`)

A call through a `typealias` of `InstantApps`, or with the class in parentheses
(`(InstantApps).showInstallPrompt(…)`), is left to lint: the resolver does not name the method.

lint does not visit the code `is_visited` (`intent_null_action.rs`) names: the guard of a `when`
branch, an `init` block or a class in an enum entry's body, a value class's `init` blocks and
accessors, what sets a top-level property of a `@JvmMultifileClass` file, and what `@JvmSynthetic`
or a hidden constructor leaves out of the light class. greenlight reports nothing there, nor where
lint does reach such code by another way, as through the constructor without parameters
(`instant_app/unvisited`: 13 missed, with lint's second reports). Only this check and
LaunchActivityFromNotification ask it so far.

## UnsafeOptInUsage (annotation-experimental's `ExperimentalDetector`)

Measured against lint 9.6 on HomeSafe (96 findings, 95 reproduced) and
`androidx_annotation_experimental/media3_usages` (90 of 90).

- **A finding with no line.** With `core-lambda-stubs.jar` on its classpath (Gradle's lint has
  it for Android modules), lint reports one `UnsafeOptInUsageError` in HomeSafe's
  `LivePlayerPool.android.kt` at no line or column. Cutting the file down makes it go away
  (each half alone gives none), so the construct is not found; greenlight does not report it. A
  baseline that holds it matches nothing, which is not a new finding.
- **Markers inherited from two supertypes at one level** (two overridden methods, or two
  supertypes, each with a different marker of the same kind): lint visits only the nearest, in
  an order greenlight does not model, so it reports neither.
- **A compound assignment to a Java synthetic property** (`player.volume += 1f`, calling both
  accessors) and **an unqualified Java field as a property's initializer** (`val x = FIELD`,
  lint's `ASSIGNMENT_LHS` on the variable) are not reported; neither is measured.
- **A Java getter through an implicit receiver** (`with(player) { videoFormat }`) is reported
  only where the name resolves to nothing else in scope.

## ProtoLayout's checks (`androidx_protolayout.rs`)

Measured against lint 9.6 with protolayout 1.4.2's `lint.jar` on the fixtures of
`lint-types/androidx_protolayout`; each case's `missed.txt` counts what is left to lint.

- **`ProtoLayoutMinSchema` says less than its name in lint itself**: it reports only calls of
  functions the module declares in its own source. lint finds `@RequiresSchemaVersion` on a
  compiled function (all of protolayout's own API, and another module's) but cannot read its
  numbers, so it takes the annotation for absent. greenlight reports the same; it is not a gap.
- **Not reported by `ProtoLayoutMinSchema`**: versions that are not number literals
  (`minor = SCHEMA_300`); a call inside a lambda passed to a project function (lint looks for a
  version check around the lambda's call in that function), or under a check that names a
  project function or reads a property other than `SDK_INT` (but for a library's Java getter), or
  a parameter beside `||`; a call through an `invoke` that is not
  certain; a call on `super` (`super.render()`), which the resolver does not follow; constructors
  chosen among overloads with as many parameters (`: this(3)`); two early returns that exclude
  the lower levels only together; a condition of a `when` branch joined by `&&` with another,
  and what follows that branch; what follows a version check that calls something greenlight cannot
  tell to return (lint takes a call of type `Nothing` for leaving: `exitProcess(1)`); a parameter's
  default value beside a constructor with `@RequiresApi`; a property with a getter and
  `@RequiresApi` on the property alone; a function whose name a local variable or a property of an
  anonymous object shadows; a member that overrides two with different versions; a call beside a
  variable of the file named `SDK_INT`; calls in test sources. A lambda or object given to a project
  class's constructor counts as one given to a project function.
- **Conditions `ProtoLayoutMinSchema` leaves to lint**: a function called by an import's alias, since
  lint goes by its own name (`isAtLeastT as newer`); a property without an initializer whose name
  states a version (an abstract `isAtLeastT`); `||` or `&&` beside what may be a constant, directly
  or through a local variable or an `if` (lint evaluates it).
- **Overrides**: lint matches a function to the one it overrides as Java would, so it does not find
  the annotation where a class gives a type parameter in the function's parameters (or in the result
  of a `suspend` function) a primitive, a function type or `List<Int>`. greenlight matches only types
  without arguments there, and leaves `List<CharSequence>`, `Array<String>` or `Class<*>`, which lint
  does match, unreported.
- **An `invoke` on the result of a call** (`h(1)(2)`, `H()(1)`) is left to lint. What is called there
  (`f()` in `f()()`, the lambda in `{ f() }()`) lint does not visit, and greenlight does not report.
- **Hidden declarations**: Kotlin resolves no call to a function or constructor that is
  `@Deprecated` at level `HIDDEN`, and UAST lacks some of what is `@JvmSynthetic` or hidden. greenlight
  reports nothing in a `@JvmSynthetic` property, in what a `@JvmSynthetic` or hidden primary constructor
  runs, in a hidden or synthetic `@JvmStatic` function, for a call of a `@SinceKotlin` function, and for
  one that overrides a hidden function. lint reports some of these.
- **Version constants**: lint takes `S` for API level 31 by its name alone or for its value, by what
  kind of property it is. greenlight leaves a check or a `@RequiresApi` to lint where the name is not
  the one of `Build.VERSION_CODES` (`Api.S`, or `TIRAMISU` imported as `S`).
- **A file that imports by an alias in backticks** (``import a.b as `c` ``) is left out by all three checks:
  lint resolves nothing by such an alias. So is a call of a function annotated in a file that uses one.
- **Modules with `expect` declarations** are left out by all three: UAST lacks those declarations, and
  what is declared through them can be ambiguous to lint.
- **A call inside `when (val x = …)`** is not reported; lint reports it.
- **`ProtoLayoutMinSchema` with an older protolayout**: which schema version comes with which API
  level is in the library's `lint.jar`, up to 1.300 in protolayout 1.1, 1.400 in 1.2, 1.500 in 1.3
  and 1.600 in 1.4; past them any version check will do. greenlight tells 1.3 and 1.4 by a class of
  each, but 1.2 from 1.1 by none: with 1.2 a function that needs 1.301 to 1.400 is not reported
  under a check for too low a level.
- **`ProtoLayoutPrimaryLayoutResponsive`, `ProtoLayoutEdgeContentLayoutResponsive`**: the
  argument of `setResponsiveContentInsetEnabled` decides, and lint evaluates it as a constant.
  Not reported where greenlight cannot tell what lint gets: a `val` of another file (its
  initializer is not read), an enum entry's property, a reassigned local variable, and a call on a
  constant (`true.not()`). A builder passed to a callable reference (`.also(::configure)`) is
  left out too.
- **None of the three is reported** under a suppression, `@RequiresApi` or `@TargetApi` written by
  another name (an import's alias, a typealias), whatever its arguments say, nor under a suppression
  whose string holds a template or an escape.

## Compose runtime checks on the typed pass (`compose_runtime.rs`)

- **RememberReturnType** on a lambda that ends in a call of an `expect` function with `actual`s
  in other source sets (HomeSafe's `remember(appGraph) { startAppServices(appGraph) }`, whose
  body is `traceSection { … }`): the resolver treats such a call as ambiguous, as detekt (all
  source sets one module) does, so its type is not known and nothing is reported. lint, which
  analyses `commonMain` with the `expect`, reports it.
- **Infix calls** are typed only for the standard library's `downTo`, `until` and `step` on
  integers and characters: `AutoboxingStateCreation` misses a value built with any other infix
  call.

## constraintlayout-compose's checks (`constraintlayout_compose.rs`)

Measured against lint 9.6 with constraintlayout-compose 1.1.2: 811 of 1011 findings, none that lint
does not report. What is left to lint (`missed.txt` in the cases) is mostly where a type or a callee
is not known:

- **IncorrectReferencesDeclaration** (508 of 643) reports only where every argument is known to be
  a `String`. Not known are, among others, a delegated property (`val id by lazy { "a" }`), a call
  of an infix function or of a declared unary operator, a call of a lambda (`{ "a" }()`),
  `this@function`, `super.toString()`, and a destructured variable whose `componentN` is an
  extension or that of a data class of the project, or that is a loop's or a lambda's parameter;
  and an unqualified name that is a Java getter of a receiver around
  (`activity.run { scope.createRefsFor(title) }`). A
  call in a `run { … }` that is a property's value in a local class, an anonymous object or an enum
  entry is not resolved either.
- **IncorrectMatchParentUsage** (144 of 164) and **IncorrectChainMarginsUsage** (159 of 204) need the
  references' types too, to know which `constrain` is called: destructuring a `List` or an `Array`
  of references (`val (a, b) = references`) hides them. `this@function.createHorizontalChain(…)` is
  not resolved. A chain of a variable declared as `LayoutReference` is not judged where the
  function asks for the type of anything (`r is ConstrainedLayoutReference`).
- **All three** say nothing where the declaration around asks for the type of a `this` or of a
  variable that is one (`val self = this`), casts it or compares it (`this === other`): by the
  smart cast, a call may be of another class.
- They say nothing either in a lambda with a receiver that a generic function gives it, where that is not
  known (`with(this@Outer) { … }`, a scope function of the project's own), or where the value the
  receiver comes from is smart cast.
- lint reports a finding in the default value of a `val` parameter of a constructor, or in the
  arguments of an anonymous object's superclass, twice at one place; greenlight once.
- A property's accessor is left to lint where the light class may not have it: in a value class,
  with `@JvmSynthetic` or `@SinceKotlin`, or itself deprecated as `HIDDEN`; so are a value class's
  secondary constructors and a property's initializer in the body of an enum entry.
- Code that does not compile (a name or an overload that does not resolve, an argument of another
  type than the parameter's) is not judged.
## Glance Wear's Kotlin checks (`glance_wear.rs`)

Compared with wear-core 1.0.0-alpha25's `lint.jar` in `tests/fixtures/lint-types/glance_wear/` (1674 of
lint's 1839 findings, no extra). What they leave to lint:

- **GlanceWearWidgetAnnotationMissing** on a class with an annotation greenlight cannot resolve: it may be
  a typealias of `@AssociateWithGlanceWearWidget`, which counts for lint.
- **WearWidgetCustomFontFamily** on a call greenlight cannot resolve: one on the `field` or the untyped
  `value` of an accessor, one in a lambda whose own call or expected type is not known
  (`listOf(this).also { … }` on a type parameter, a lambda assigned to an `Object` property), one on a
  receiver whose type is not worked out (a smart cast, a type parameter, a destructured value).
- **WearWidgetCustomFontFamily** where something else could be called: an app's own `RemoteText`, `copy`
  or `merge` in scope beside the library's (a data class's `copy`, an extension, a property with an
  `invoke`), unless each argument's type certainly fits the library's. So also where an implicit
  receiver may be null and an outer one has the function too, and in an initializer that reads a
  `val` of the primary constructor while a nearer receiver, or a local variable around the class,
  has the same name, and in a nested class that names an object its outer class declares beside a
  property of the same name.
- **How often lint repeats a finding.** lint makes one for each JVM element that holds the code, so twice in a
  `@JvmStatic` function of a companion. Where greenlight does not know that both elements exist, it
  makes the finding once: a `@JvmStatic` setter of a property with no type written, a getter whose
  `@JvmStatic` is on the accessor or has the target `@get:`, a value class or an unknown type in the
  signature. A class with secondary constructors only, one of them `@JvmSynthetic`, has none in its
  `init` blocks.

`WearWidgetEmptyBackground` is not ported: the detector in alpha24's and alpha25's `lint.jar` holds the issue
and visits nothing. Androidx has a new one that no release has yet.

## navigation-compose's checks (`androidx_navigation_compose.rs`)

`ComposableDestinationInComposeScope`, `ComposableNavGraphInComposeScope` and
`UnrememberedGetBackStackEntry`, against lint 9.6 with navigation-compose 2.10.2's lint.jar:
693 of 960 findings of `tests/fixtures/lint-types/androidx_navigation_compose/*`, none extra (of the
267, 161 are of the three cases written about smart casts, and 28 are `wrong_arguments`', code that
does not compile). Left to lint:

- **A `remember` key whose type is not known**, where no other key is a `NavBackStackEntry`: a
  value of a delegated property (`val current by nav.currentBackStackEntryAsState()`, then
  `remember(current?.destination) { … }`), the first component of a map entry in a `for`, an infix
  call (`entry to 1`), a star projection, a value typed by a type parameter (lint reports it, its
  bound notwithstanding).
- **Smart casts** (`smart_casts.rs`). The resolver follows them for a plain name, not for a chain
  (`if (x.y is T) x.y.f()`), an implicit receiver (`if (this is T) f()`) or a `var` after an
  assignment, and the flow is wrong for some ways of asking (`(x is T).not()`,
  `when (x is T) { true -> … }`, `this@Class.x`). So where the function around the call checks,
  casts, compares or assigns to a type before it, by which the receiver could have another function
  of that name, or a key of `remember` could be a `NavBackStackEntry`, the call is left to lint. A
  function with a contract counts as such a check. The other Compose checks ask the same of the
  calls whose lambdas they walk up through (`composable::call_step`), not of the calls they report.
- **A lambda that writes another number of parameters than the function takes**
  (`map.forEach { k, v -> … }`): it is Java's `Map.forEach`, which the resolver does not see, and
  that one is not inline.
- **A call in a lambda inside a bare `Box { … }`** (`Box { Box { … } }`): the resolver does not
  choose between the overloads of `Box { … }`, so what is in it has an unknown receiver.
- **`this@function` as the receiver** (`this@graph.composable("a") { }`): the resolver does not type
  it.
- **Code that does not compile.** Mostly lint takes a candidate all the same (`remember(unknown)`,
  `unknown.composable("a") { }`, `composable(1) { }`), but not always: it reports no
  `getBackStackEntry(null)`, nor `composable(1) { }` in a package with a `composable` of its own. So
  a call counts only where an overload takes its arguments, or where it has one overload and none of
  its arguments is known not to fit (`wrong_arguments`: 28 of its 38).
- **Arguments of a type the resolver does not know**, in a call with several overloads that take a
  value there: the same rule leaves these out in code that does compile.
- **A project's own overloads of `remember` in package `androidx.compose.runtime`** that the resolver
  does not choose between.
- **A project's own function in package `androidx.navigation.compose` with another JVM name**
  (`@JvmName`, an `internal` member): the detector compares the method's JVM name, so lint reports a
  renamed `composable` as `ComposableNavGraphInComposeScope`.
- **Composable by a declaration not read as such**: a typealias of a composable function type or of
  `@Composable` itself, `@get:Composable`, a context parameter as the receiver, a lambda passed to a
  parameter with `@Composable` under an import alias in a file where the plain name is another class.
- **navigation-compose before 2.10.** Its lint.jar ends the walk up at every lambda, also one passed
  to an inline function (`forEach`, `runCatching`), and reads from Kotlin metadata whether a library
  function takes a composable lambda: it sees none for an inline one (`composable<Home> { … }`), nor
  where the library was compiled by a newer Kotlin than the lint.jar knows (measured with 2.7.7,
  2.8.9 and 2.9.6 beside Compose 1.13). So with a navigation-compose that is not known to be 2.10's
  (no `DefaultNavTransitions` in it), greenlight reports neither a call in a lambda passed to an
  inline function, nor one in a composable lambda passed to a library function, other than a
  non-inline one of navigation-compose. Before 2.7 it reports no `getBackStackEntry` at all: 2.4's
  lint.jar has another message and does not look at the keys. No fixture holds this: the class path
  the fixtures run with has one version of the library.

## credentials' check (`androidx_credentials.rs`)

`CredManMutableContext`, against lint 9.6 with credentials 1.7.0-alpha03's lint.jar: 402 of 562
`CredManMutableContext`, against lint 9.6 with credentials 1.7.0-alpha03's lint.jar: 409 of 585
findings of `tests/fixtures/lint-types/androidx_credentials/*`, none extra. The `Async` functions of
`CredentialManager` are not reported, because lint does not either: the library's class file has no
parameter names for its abstract methods. androidx's main branch leaves out backup agents and
requests with restore credentials only, which no released lint.jar does. Left to lint:

- **A `CredentialManager` in a property delegated without a written type**
  (`private val manager by lazy { CredentialManager.create(this) }`): the resolver does not type it,
  so no call on it is reported. With `lateinit var manager: CredentialManager` or an initializer it is.
- **An `if`, `when`, `try` or `?:` as the argument or as the variable's initializer**: lint has their
  common superclass, or the type expected there. The same for an initializer `x!!`.
- **A context typed by a type parameter** (`<T : Context>`), destructured, or returned by a function
  the resolver does not infer a type for (`run { activity }`), and a local class.
- **Smart casts** where the code before checks the context for a type that the resolver does not say
  it has: `c is Runnable`, `when { c is A -> … else -> … }`, an early return, or gives the variable
  the value of an `if`, a `?:`, an operator (`c += x`, `c++`) or an object expression
  (`smart_casts.rs`; see navigation-compose above). The same for `(c ?: x).also { … }` and
  `requireNotNull(c)` after a comparison of `c` with `null`. A check inside the argument, and one of a
  variable that was given the context's value, count as well (`names`).
- **A class whose name lint does not find**: one with a space or a `$` in it (``class `Main Test` ``).
- **What a lambda gets from a getter read by its bare name** (`activity?.let { … }` in a fragment, of
  `getActivity()`): the resolver does not type it. `requireActivity()` and `val a = activity ?: return`
  are reported.
- **`super.getCredential(…)`**, a manager of a type parameter's type, a context parameter
  (`context(c: Context)`), and `field` or the value in an accessor.
- **A `@JvmField` property of another file**, or a constructor's property with a default: lint goes by
  its initializer, which is not at hand (and which lint does not have of another module's).
- **A context the resolver has no certain type for**: a type parameter with several or open bounds
  that only the expected type decides (`val c: Context = bothOf()`), the elements of `listOf(a, b)`
  of two classes, `view.context` in a class with a `context` of its own, a name with a private
  property of the class and one of its companion object behind it.
- **A property whose getter lint may not find**: one that is `@JvmSynthetic`, for which it has the field
  and its initializer. A property of another file is left out where that file has any `@JvmSynthetic`.
- **Code in what may have no light declaration** (`@JvmSynthetic` constructors, the constructors of a
  value class): lint visits some of it.
- **Classes of the project's Java files**, and what they are: a subclass of one, the type of its fields
  and methods (`java`). A Java class of a file's own package also hides one of a star import or a
  default one (`import android.app.*` beside an `Activity.java`), so nothing is reported in a file
  that uses such a name where a Java file is called that, nor of a class whose superclass a file of
  that package may mean by it (`java_hidden`). A class that a Java file of another name declares
  is not seen, nor is a Java file that `exclude` leaves out: there greenlight may report what lint does not.
- **Code that does not compile**: lint reports a `createCredential(activity)` without a request, and
  `with(x) { activity }` for an `x` without a type (`broken`).

## lifecycle-runtime-testing's check (`androidx_lifecycle_testing.rs`)

`TestLifecycleOwnerInCoroutine`, against lint 9.6 with lifecycle-runtime-testing 2.11.1's lint.jar:
350 of 398 findings of `tests/fixtures/lint-types/androidx_lifecycle_testing/*`, none extra. The issue
is about `TestLifecycleOwner.currentState = …` in `runTest`, and up to 2.11 lint never reports that: the
detector looks for a field, and the property has accessors (`upstream`). What it reports is a
`currentState` that is a field to the compiler (private or `@JvmField`) and is set to, or compared with,
a `Lifecycle.State`. greenlight does the same. Left to lint:

- **What only the detector of 2.12 reports** (2.12.0-alpha07 and rc01 have it, alpha03 not): it takes
  `setCurrentState` for the property, so it does report `TestLifecycleOwner.currentState = …`. To it
  any other method on the left is one that does not set (`other = CONSTANT`, `f() == CONSTANT`), and
  the last binary expression decides. greenlight does not tell the releases apart, so it reports what
  both do, and leaves out a call where such an expression comes after the assignment. No fixture holds
  this: the class path the fixtures run with has one version of the library.
- **An operand the resolver does not know**: a `@JvmField` property of a local class,
  `super.currentState`, `this.currentState` in `with(holder) { … }`, `this@Class::currentState`, an
  enum entry declared in another file of the project. One after the assignment leaves the call out too,
  since the last binary expression of two fields decides.
- **Two such expressions whose order is not certain**: in the body and the condition of a `do`, in an
  index, among the members of a class in the body.
- **A field the compiler may rename or hide**: a `currentState` whose class has a companion object with
  one too (`currentState$1`), one that is `@JvmSynthetic` or `@Deprecated`, a private one of a
  `@file:JvmMultifileClass`.
- **A property whose getter lint may not find**, which is its field to lint: one with a declared type that
  is a value class (`val timeout: Duration`, `Duration.ZERO`) or not known, or a `@JvmSynthetic` getter,
  as for credentials.
- **Code in what may have no light declaration**, and a file with a name a Java class of its package
  may hide, as for credentials.
- **A `runTest` whose body is an `if`**, or whose arguments do not fit, and a project's own `runTest` in
  package `kotlinx.coroutines.test` that is local or called infix.

## Remote Compose (`remote_compose.rs`, `wear_remote_material3.rs`)

Measured against lint 9.6 with `remote-creation-compose` 1.0.0-alpha26 and Wear's
`remote-material3` 1.0.0-alpha18, on androidx's own Remote Compose sources and samples, and on
Compose's with their composables made remote. `RemoteCompositionLocalUsage` and
`RemoteModifierParameter` reproduce every finding of `composition_local` and `modifier_parameter`.
Left to lint (`parameter_types`: 38 missed, `imports`: 35, `scopes`: 25, `receivers`: 22,
`shadows`: 9, `context_parameters`: 3, `counts`: 3):

- **An annotation through a typealias of another file** (`typealias Remote = RemoteComposable`),
  when the file itself never says `RemoteComposable`.
- **What does not resolve:** a parameter before the modifier, or a function's inferred result,
  whose type is unknown; a name in a class with a supertype that is local to a function
  (`wear_remote_material3/object`: 1 missed); a name in the lambda of a call that does not resolve,
  as its receiver may have a member called so.
- **A name that something nearer may hide**, which the resolver does not look at: a context
  parameter called so, any context receiver, and a class of that name in a superclass (lint lets
  only one with an object of its own hide a value).
- **A name that the project also declares inside a class or as an extension**, where an implicit
  receiver may have it and greenlight cannot tell: a receiver that is cast (`this is A`, a contract,
  a check of what `with` is given), and a lambda whose place does not say whether it has a receiver
  (the last of a block, a `fun interface` with one, a cast, a type argument).
- **A parameter before the modifier, or the modifier, of a nullable or generic value class**, which
  UAST sees as what the class wraps or as the class, and a type parameter bounded by another.
- **An import that does not resolve, or brings in a class where only a value will do**, and any
  import of one name for two classes, which silences the file (it does not compile). For the Wear
  pair also an object through a typealias (`wear_remote_material3/imports`: 16 missed).
- **An inferred result** of a call through `invoke`, of an operator a class declares and of a lambda
  that returns `Unit` early.
- **The arguments of an annotation.** lint reads those of an annotation that resolves, in some
  places; a `CompositionLocal` there does not compile.
- **Files greenlight cannot parse in full**: the context parameters of an anonymous function
  (`context(a: A) fun() { … }`), an explicit backing field.
- **How often lint repeats a finding** (a `@JvmStatic` function of a companion is two methods to
  it): once where a type in the signature is unknown, as a value class there makes it one. Not at
  all in an accessor whose context parameter's type is unknown.
- **`LocalContentColorUsage` and `LocalTextStyleUsage` never fire on the published library**, in
  lint 9.6 as here (`wear_remote_material3/library`, `source`: 0 findings): the detectors ask for an
  element *named* `LocalContentColor`, and Wear Material's is a property, to lint its getter
  `getLocalContentColor`. Only an object of that name is reported (`object`), which is what the
  detectors' own tests declare. lint also reports private properties, locals and parameters called
  so in a file of the library's own package, and the construction of a class called so; greenlight
  does not (5 missed).

## `CoilErrorFunction` (`coil.rs`)

Against lint 9.6 with the lint.jar of coil-core-android 3.7.0 (3.6.3 in the Gradle case): 1279 of the
1881 findings of `tests/fixtures/lint-types/coil/*`, none extra. Left to lint:

- **`error(…)` that may be another function than `kotlin.error`.** The compiler takes the nearest
  `error` that accepts the argument, so every one before `kotlin.error` must certainly refuse it: the
  builder's members `error(Image?)` and `error((ImageRequest) -> Image?)`, and those of the classes,
  receivers, imports and files around. That is not certain with a superclass, receiver, import or argument
  greenlight cannot resolve (Java sources of the project, a file that imports a class's members with
  `*`), a parameter of a type that Kotlin maps to Java's (`java.lang.Number`), a callable reference or a
  suspend function as the argument, or a receiver typed by a type parameter.
- **An argument whose type is not worked out**: `error(1 to 2)`, `error(1..2)`, `error(1u)`, a
  conditional over `R.drawable.x`, `R.styleable.x`, and a value initialized with `R.drawable.x`. (An
  `R.drawable.x` written in the call is known to be an `Int` in a Gradle build, where the class is
  generated; lint's command line has no `R`.) Nor is a constant (`1.toInt()`) where a nearer `error`
  takes a number.
- **The call around the lambda**: a value of a function type (`named { error("x") }`), a function with
  several overloads that greenlight does not choose between (`sumOf { x ?: error("x") }`: lint finds none
  where they are ambiguous), one that is `@Deprecated` at level `HIDDEN` or has context parameters, one
  beside a value or an extension property of its name that can be called there, a member of a local
  class, a superclass's constructor call.
- **A type with an argument greenlight does not know**, around the lambda (`(builder to 1).let { … }`): it
  may be `Nothing`, and Java then has no type arguments at all.
- **A lambda whose expected type is not worked out**, around the builder's: the operand of an operator or
  of `?:`, a value put in a map, one of several arguments for the same type parameter, an argument whose
  type parameter another call infers.
- **The second of two findings at one place**: lint visits some code twice (the default value of a
  constructor's property, `init` blocks of a class whose parameters all have defaults) and reports it
  as often.
- **Views and builders of an unknown type**: `by lazy { ImageView(context) }`, the values of a map, a
  destructured `Pair`, a generated view binding class.
- **A value that may be known to be `null`** at the call, because the code before it in the function compares
  it with `null` or makes it that: `x!!` and `x ?: y` are of other types then, and lint finds nothing in
  code that is never reached. An `if` without `else` as a value is left to lint too.
- **A declaration the compiler may go past**: a private or protected one of another class, an internal one
  of a library, and a member whose name a class around also gives to an extension of a nearer receiver
  (`val a: ImageView` beside `val ImageView.a: String`).
- **A local function with a receiver** (`fun ImageView.load(…) {}` in a function), and calls whose lambda two
  overloads of a class take, one its own and one inherited.
- **Smart casts**: where the code before the call, in the same function, checks or casts a value that could
  be the argument, a receiver, or a value called `error`, to a type that would accept the call, the call
  is left to lint (`smart_casts.rs`), unless the flow knows the type.

## Misses of the checks ported in #144 (Phase 3, B1.1–B1.2)

Each was ported fixtures-first against lint 9.6 and adversarially reviewed; none reports a finding
lint does not. What each leaves to lint (`missed.txt` in its `tests/fixtures/lint-types/<module>/`
cases) is where the resolver cannot settle a type or callee, so the check stays silent:

- **Compose runtime (`compose_coroutine_creation`, `unremembered_state`,
  `mutable_collection_mutable_state`, `autoboxing_state_value_property`,
  `remember_in_composition`, `frequently_changing_value`, `opaque_unit_key`, `produce_state`,
  `compose_retain`):** 166 of 1,659 lint findings. The common causes: calls on a receiver typed by a
  generic parameter (`T : CoroutineScope`), receivers that do not resolve (lint's K2 still picks a
  candidate), lambda parameters whose type is a typealias of a `@Composable` function type
  (`in_composition` does not expand source typealiases), members of library classes, and
  `retain` keys whose types need generic substitution (`compose_retain` leaves the most: 59 of 308).
- **`MissingExplicitUriGrant` (`implicit_uri_grant`):** 11 of 98 — compound assignments
  (`intent.flags += …`), and unqualified `flags =`/`action =` inside a scope lambda when another
  implicit receiver sits in between.
- **`ThreadConstraint`, `StaticInitializerThreadConstraint` (`thread_constraint`):** 53 of 281.
  Only the certain subset of lint's whole-project thread inference is ported: calls directly in
  a named function's body or parameter defaults, and top-level/object/companion initializers.
  Lint's other messages ("Property call must be from …", "Statement / Branch / Condition must run
  from …", "Argument must run from …", "Constructor body …", super-method restrictions) are not.
- **`CompileTimeConstant` (`compile_time_constant`):** 68 of 338 — arguments whose constancy needs
  values that flow through other declarations.
- **`Immutable` (`immutable`):** 13 of 214 — delegated properties (lint checks the delegate's
  type), properties holding an anonymous object, `var`s with an annotation that does not resolve,
  initializers whose type is a branch (`if`/`when`), containers of known immutable types
  (`Pair<Int, List<Int>>`), type parameters named in `containerOf` or inherited from an outer or
  super class, the fields a class inherits from a superclass that is not `@Immutable` (reported at
  the class's name), and anonymous classes. The checks of `@ImmutableTypeParameter` at calls and
  lambdas, and what inner and anonymous classes capture, are not ported.
- **`WrongSdkInt` (`api`):** the `SDK_INT_FULL` half (resolves only with compileSdk 36), qualified
  or cross-file constants, and levels of exactly `100_000`/`100_001` (`gap-wrong_sdk_int*`).

## `SimilarGradleDependency` (version catalogs)

Ported against lint 9.6 (`tests/fixtures/lint/gradle/similar_deps*`): every entry of `[libraries]`
sharing a `group:name`, and of `[plugins]` sharing an id, reported at its value. greenlight stays
silent where lint's own TOML parser reads the catalog otherwise than Gradle does, or where it
cannot tell lint's coordinate (`gap-similar_deps_dotted` shows lint reporting there):

- a section with a `[libraries.x]` / `[plugins.x]` table, a dotted key below an alias
  (`a.module = …`, `a.version.ref = …`), a `section.alias = …` key, or an alias given twice: lint's
  `TomlMapValue.ensure` replaces the whole table on such a path (with a `[libraries.x]` header lint
  itself reports none of the libraries);
- `version.ref` entries when `[versions]` has such a form (a `[versions.x]` table), or names a
  version by a dotted name;
- a catalog with an array of tables (`[[x]]`) or any line greenlight's catalog reader does not
  read (a value on the line after its `=`);
- entries whose version or coordinate is not a string (`version = 1`), or whose inline table
  gives a key twice;
- a section with a bare key that starts like a number and that lint's parser splits (`-lib` is
  `-` and `lib` to it; `1a` is read whole);
- catalogs outside the root's `gradle/` folder (lint reads only `gradle/*.versions.toml`), and
  builds where the project lint reads them in is not an Android module greenlight recognises
  (above, and `similar_deps_holder_*`).

## `GuardedBy` (`guarded_by.rs`)

Off by default, as in lint. The check says what fields, getters and setters a Kotlin declaration
compiles to, resolves the text of each guard as lint does, and walks the methods that use something
guarded with the locks held on the way. On its fixtures it finds 3,826 of lint's 4,835
(`tests/fixtures/lint-types/guarded_by/`, 1,009 in the cases' `missed.txt`), with no extra. A lock it
cannot resolve counts as any lock, so one such `lock()` leaves the rest of its method to lint. After
a use of a guarded name it does not settle, it no longer reports a lock that is still open.
Left to lint:

- **`.java` files:** their own guards and uses, and Kotlin's uses of members Java guards. A guard
  that names a class (`Foo.class`) which no Kotlin file or library has in the file's package is
  reported as unresolved only when another package has a class of that name and no `.java` file may
  declare it.
- **Other Gradle modules:** the uses of what another module guards. lint reads it from the
  compiled classes. There a property is its getter, so that `synchronized(lock)` does not hold what
  the guard `lock` names, the field, and lint reports the use inside. greenlight takes a lock that
  is another module's property for any lock (`modules`, recorded with `gradle lint`).
- **Names of other files' classes:** a use of a top-level declaration whose guard is a top-level
  lock of another file (`FooKt.lock`), and `FooKt.class` for another file.
- **Receivers and locks the resolver does not type:** an element of a list or map whose type is
  inferred from a call (`listOf(ReentrantLock())[i].withLock { }`), a `for` variable, a variable
  that holds an object literal, `this@function` in an extension function, a member of a
  companion object that a superclass has.
- **Calls the resolver does not settle:** what a lambda does in a call of a Java method on a Kotlin
  collection (`mutableMap.computeIfAbsent(k) { }`, `list.removeIf { }`, `list.stream()`), or of
  overloads of which one is `inline` and another is not (`compareBy { }`, a constructor with a
  function parameter beside another). If the call were inline, the lambda would run with the locks
  held, and lint would not look at the other arguments.
- **Names the compiler may take for something else than the resolver:** a use where a Java property
  of an implicit receiver, a private member, a member of a class around a nested class or one of a
  superclass's companion object has the name, and a use of anything whose type hangs on such a
  name; a property read with `.` from a value that may be null when an extension has the name; a
  member of an implicit receiver that may be null, and a private or protected one of a value the
  class does not see it in (`shown`).
- **Guards that name a constructor** (`@GuardedBy("Foo()")`), or a method the class has by
  delegation (`class Foo(b: Bar) : Bar by b`), which lint finds twice (`taken`).
- **The project's own annotations named like the compiler's** (`JvmStatic`, `JvmField`, `JvmName`,
  `JvmSynthetic`, `Synchronized`): what they are on.
- **Calls that a function with a `vararg` or with defaults takes,** when another function of the
  name takes them too, and references to a name that a member extension has. So is a
  call of a function that takes `Int?` beside one that takes `Int`.
- **The project's own `synchronized` or `withLock`:** what is in a call of the name when it is not
  known that the function takes the arguments.
- **Smart casts of an implicit receiver, by `===` or by a contract** (`if (this is Dog) bark()`):
  the uses in such a function of a member that a class of the project overrides or overloads, or
  of what a receiver further in could hide, and those where what `this` is cast to has a member of
  the name.
  So are uses where `a.b` or an object is cast to a type with a member of the name, or where an
  `as?` or a `when (val x = a)` tells what a value is, and, with `===` or a contract in the
  function, uses of an extension. What a call infers from such a `this` (`apply { }`, `also { }`)
  counts as unknown.
- **Local variables given a value of another class than their own** (`var a: Dog = make()`, then
  `a = Puppy()`) or `null`, and what is taken from them: from there on they are of that class, or
  `Nothing` (`assigned`). So is what is compared with `null` in the function and cannot be it.
- **Extensions on an implicit receiver that may be null**, also where a check for null is before
  them.
- **References to one of several overloads**, and `forEach` with a function reference when a type it
  takes is not found.
- **Calls of guarded functions with arguments the resolver does not type**, when another function
  of the name takes as many: an overload, an extension, a top-level function or a member of a
  receiver further out.
- **Calls of an `override fun`** with a type in its signature that has one inside which is not found
  (`List<Missing>`): lint reports those that override nothing. A call that leaves out arguments and
  means an override of a generic class's function.
- **Lambdas in an `inline fun`** given to a function that is not inline.
- **Locks of a type that is not known** or that is a library's value class (`synchronized(uint)`).
- **Members of object literals and local classes:** calls of their guarded functions, and the
  second report lint makes of a use in them when the function around is looked at too.
- **A guarded `operator fun invoke`** called on `this` or on an object (`this(1)`, `Foo(1)`), and
  extensions declared as members with a receiver that is a literal (`1.extension`).
- **Value classes:** the default accessors of a guarded property of such a type, and uses whose
  guard is a function or getter that leaves such a type to be inferred.
- **Accessors with a name of their own** (`accessors`): a property with one renamed (`@get:JvmName`)
  where it is of a value class, is locked on, or is used through its other accessor, and one with an
  accessor that `@Deprecated(level = HIDDEN)` hides. A guard that names an `@JvmOverloads` function
  with a value class among its parameters.
- **Properties called `field`** with a guard on an accessor, a `field` in the accessors of an
  interface's companion object, and guards there that name one of its constants: it is in both
  classes.
- **Enum entries with a body:** the members with a value class in their signature.
- **Files that lint fails on** (`failing`): one of a companion object's members has two guards, of
  which one ends in `this`. lint reports some of the file's uses, and then the failure.
- **Members Java does not see:** `@JvmSynthetic` and `@Deprecated(level = HIDDEN)` properties and
  functions, as what is guarded or as a guard, and `expect`, `actual` and `external` ones and the
  members of an `expect` class or of an `actual` one with the `expect` one beside it, and uses whose
  type is inferred from an `expect` function (`unsure`, `inferred`). An `internal` function as a
  guard (`itself`): lint's message has the module's name in it.
- **Guards that name a method `java.lang.Object` has or the compiler makes** (`finalize()`, a data
  class's `toString()`, `copy()`, `component1()`): lint finds none, one or two of the name.
- **`@JvmMultifileClass` files:** the guards and uses of their top-level declarations.
- **Classes a Kotlin library declares:** a method or getter of a superclass as a guard, whose name
  in the class file may be another (`@JvmName`), and what a companion object there declares.
- **Annotations of the project or another library called `GuardedBy`** whose value is a default, an
  array or one of several arguments.
- **`@JvmStatic` functions guarded by `this`** called elsewhere: lint looks at one of the two
  methods they compile to, by the call.
- **Guards on the parameters of functions**, which the annotation does not allow.

## MemberExtensionConflict (`member_extension_conflict.rs`)

lint asks the K2 resolver for every applicable candidate of a call or a name and reports when a
member wins over an applicable extension. greenlight decides only calls with an explicit
receiver, `r.f(…)` and `r?.f(…)` (also on an object or companion), where both sides certainly
apply (`Sem::member_ext_conflict` in `src/sem/solve.rs`). On the fixtures it finds 194 of lint's
242 (`tests/fixtures/lint-types/member_extension_conflict/`, 48 in `missed.txt`), on HomeSafe 19
of 36 and on Element X 0 of 7 (both flattened to lint's command-line layout and run with the same
classpath as lint), with no extra. What it leaves to lint:

- **Property reads** (`r.p`, `job.isActive`, a smart-cast `isCritical` in a `when`): lint visits
  simple names too; greenlight only calls.
- **Implicit receivers:** calls without a receiver (in a class, in `with`/`run`/`apply` blocks),
  and receivers that are smart casts.
- **Generic members or extensions:** a `fun <T>` on either side (`MutableCollection.remove`'s
  stdlib extension, `fun <T> G<T>.g(x: T)`), and a member whose signature names a class type
  parameter substituted along two supertype paths (`class B : A(), GI<String>`, where lint names
  `A`).
- **Overloads lint ranks and greenlight does not:** `vararg` parameters, typed lambda parameters
  (`{ s: String -> }`), integer literals to anything but `Int` or `Long` on both sides
  (`num(1)` to `Number`), members of two supertypes that differ (intersection overrides, lint
  names the class: `TextView.toString()` on a `Button`), and a delegated member that another
  supertype also declares.
- **Extensions:** of more than one package at the first scope level that has one (two star
  imports), declared in a class around the call or locally, or in an object imported by name.
- **Other Gradle modules and source sets:** greenlight indexes the project's declarations
  run-wide and does not know which modules a module depends on, nor which variant lint runs, so a
  call is left to lint whenever an extension of its name is declared in another module or source
  set directory than the call (`:lib` that `:app` depends on, `src/debug` seen from `src/main`;
  `gradle_units`, 4 of lint's 6; its `expected.xml` is the `app/lint-results.xml` of
  `gradle :app:lintDebug` with Gradle 9.9.3 and AGP 9.6.0-alpha02, paths made relative).
  Without that, an extension in `src/test`, `src/androidTest` or a module `:app` does not depend
  on would be counted for a `src/main` call lint leaves alone. A run without Gradle build scripts
  is one module, as on lint's command line.
- **Data classes and objects, value classes:** `equals`, `hashCode` and `toString` they generate
  are named after the class (unless the inherited one is final, then its declarer); `copy` and
  `componentN`, which greenlight does not model, are left to lint (`names`).
- **Unknowns:** no classpath, an unknown import or supertype, a Java member visible in its
  package only, named arguments to a Java method.

## `ReflectionAnnotation` and `ReflectionWithoutKeepAnnotations` (`keep_rule.rs`)

lint's `KeepRuleDetector` is there twice: lint's own (`ReflectionAnnotation`, off by default) and
a later one in the `lint.jar` of `androidx.annotation.keep:keep-android` (measured with
1.0.0-alpha01; `ReflectionWithoutKeepAnnotations`, an error). Both look for reflection without the
annotations of that library, and report nothing where the class path does not have them. The name
of the class in the message is worked out from constants, casts, assignments and types, so
greenlight reports only where it comes to the same name. On the fixtures, most of them written to
break it, it finds 2706 of the 3449 findings of lint's own and 1329 of the library's 1642
(`missed.txt`), with no extra. In a Gradle build the model says which modules have the library. What
it leaves to lint:

- **`x::class.java`, `this::class.java`, `T::class.java`**, and `X::class.java` of a generic class
  or a type alias: the resolver has no type for these literals (`X::class.java` of any other
  class, `javaClass`, `Class<X>` and `Class.forName("…")` are followed). Neither has it one for the
  `Class` of an inferred property of another file.
- **A `Class` property of another file, in the library's version:** that one names what a field or a
  constructor's default was made with before it goes by the type, and greenlight does not see
  whether there is such a value. It reports where the property has a getter of its own, a delegate
  or is abstract. A type with a class in it that is not on the class path is an error type to both,
  so `Class<out Handler<Missing>>` is not reported either.
- **Smart casts of a class:** where a `Class` was compared (`if (c == X::class.java)`, `when (c)`), cast
  (`c as Class<X>`), given another value or found to be null before, and where the `o` of
  `o.javaClass` was, lint names what the compiler then knows. The resolver follows only `is` and `as`,
  so greenlight reports nothing of that name, nor of one it was assigned to or from, in the rest of
  the member (`smart_casts`). So it does for what is given to a function with a contract
  (`if (o.isFoo())`, `assertFoo(o)`), for what is read through an `in` projection
  (`MutableList<in Foo>`) and for another name of a value that is checked (`val v = o; if (v is Foo) o`;
  `contracts`, `receivers_and_casts`).
- **An implicit receiver that may be null** (`k.apply { getMethod("m") }` of a `Class<X>?`): Kotlin
  passes it over for the receiver around it, which greenlight does not look for (`k?.apply { … }` is
  followed). Neither does it name
  the class of a value of type `Unit` in the library's version (`receivers_and_casts`, `contracts`).
- **`val c: Class<*> = x!!`**, a `Class<in X>` no declaration writes, and `with(m!!) { invoke(null) }`:
  the first two have another type to lint, and it does not follow a member into the third.
- **Constructors' code outside `init`:** defaults of the primary constructor's parameters,
  arguments of the super type's constructor and of enum entries, class delegation. lint sees that
  code more than once, and reports it so.
- **Constants:** a local variable that is assigned again, one joined from constants of other files,
  properties of other files that are not `const val` at the top level, `trimIndent()`,
  `toString()`, `plus()` and casts of a constant, constants of libraries, an `if` whose branch is in
  braces, and what an array was made with (`arrayOf("a.b.X")[0]`, which lint reads). Neither is a
  function of a constant the compiler works out (`4L.toInt()`, `5.rem(2)`), nor a string joined to a
  number that is no literal or `const val` (`"a.b.V" + n`): lint names the class for some of them and
  only says "code" for others.
- **A local variable in the initializer or delegate of a property**
  (`by lazy { val c = Class.forName("a.b.X"); c.getMethod("m") }`): lint does not follow it there, and
  mostly reports nothing. greenlight is silent too where the value is part of a longer constant.
- **Names Java cannot write:** a class in backticks with a space, a `$` or a leading digit has no name
  in lint's message, and greenlight does not report it.
- **An `init` block of a class with `@Suppress` or `@SuppressLint` on a constructor:** the block is
  part of the constructor to lint. greenlight reports nothing there, whatever the annotation names.
- **Where a looked-up member goes:** the finding is at the `invoke`, `get` or `newInstance` of the
  member if there is one, so where one may be and greenlight cannot follow the value to it
  (`runCatching { … }.getOrNull()`, `synchronized { … }`, a call it does not resolve), it reports
  nothing. So it does for a member on which the project's own `inline` function is called whose
  receiver or result names a type parameter (lint reads a `reified` one in another way), a function
  with a context or one `@Deprecated` at level `HIDDEN`. Any other function on a type parameter or an
  array (`fun <T : AccessibleObject> T.open(): T`) loses the value for lint, and both report the
  lookup (`passed_on`).
- **`Class.forName` with a named argument** is followed only as `forName(className = "…")`. Kotlin does
  not compile any of them.
- **Classes lint's own version writes with type arguments** (`recv.Gen<java.lang.String>`), and a
  `Class` of a type parameter on an implicit receiver or in a list (`Class<T>.f() { getMethod(…) }`).
  A `Class<T>` property of `class C<T>` is followed only by its bare name, in `C` itself and not in
  a lambda with a receiver.
- **`kotlin.reflect.full`:** its properties are reported with the library on the class path, not for
  a stub of them in the project (as lint), and `members` not on an implicit receiver.
- **Annotations with arguments by position** (`@UsesReflectionToConstruct(Foo::class)`): taken to
  cover what they are on. So is `Int::class` as the type of what is cast to `Integer`.
- **An `ObjectAnimator`'s property:** with these annotations on the class path lint asks for
  `@UsesReflectionToAccessMethod` there too, as `ReflectionAnnotation`, in place of `AnimatorKeep`.
  greenlight reports neither there.
- **Files lint itself fails on:** a `Class.forName` of a name that is no type with a member looked up
  on it (`"[La.b.X;"`, `"a.int"`, `""`), and for the library's version a parameter assigned to the
  property of its name (`this.clazz = clazz`), end lint's work on the file with a `LintError`. greenlight
  reports nothing of the issue in such a file; lint keeps what it had found until then, and loses
  what its other checks had yet to find there.
## Wear widget providers (`glance_wear_xml.rs`)

Exact in lint's command-line layout (`tests/fixtures/lint/glance_wear_xml/`), but for the gaps at
the end. In a Gradle build a container's `type`, a provider's `configIntentAction` or an `<action>`'s
name may refer to a resource whose value lint takes from the module's repository: its variant's source
sets (`main` first), generated values, the project modules it depends on, then the libraries.
greenlight follows a reference only to a default (`values/`) definition in the module's own
`src/main/res`, which lint takes before any other (`gradle-modules` and `gradle-source_sets`, all 23 of
lint's findings). What it leaves to lint (`gap-gradle` and `gap-gradle-source_sets`, which hold little
else: 24 of lint's 36 findings missed, no extra):

- **WearWidgetUnrecognizedContainerType, WearWidgetUnsupportedContainerType and
  WearWidgetDuplicateContainerType** of a type that refers to a resource the module's `main` does not
  define: one of another module, of `src/debug/res`, of a `resValue`, one only a configuration has
  (`values-round`), or one nothing defines (a library might). Such a type is a duplicate only of one
  with the same text. wear-core's own `glance_wear_container_type_large` and `…_small` are known.
- **WearWidgetMissingProviderConfigCategory** where the action is such a reference; where the provider
  is in another source set than `main` and the filter is not in the same one (`src/debug/res/xml` with
  `src/main/AndroidManifest.xml`: not every variant has both); where a filter of any source set of
  the module has the action and the category, in a variant lint may not be analysing; and, without a
  project model, in every manifest of a module that has one outside `src/`, which the build script may
  name in place of `src/main`'s (`manifest.srcFile`).
- **Modules whose build scripts have names of their own** (`buildFileName`, `gap-gradle-build_file`), with no
  `build.gradle(.kts)` anywhere: greenlight does not know the modules, so it follows no reference and
  reports no filter there.

A test source set's resources and manifests are not judged (`androidTestFree`, `screenshotTest`), as in
lint, which reads none even with `checkTestSources`; nor are those of a Kotlin Multiplatform module outside
`src/androidMain`, nor, with a project model, those in no source directory it has. Those of any other
source set are, whichever variant lint runs for: what greenlight reports in `src/paid`, `lintPaidDebug`
does and `lint`, which takes `freeDebug`, does not.

In either layout:

- **A document type** (`<!DOCTYPE … [<!ENTITY …>]>`, `gap-document_type`): greenlight expands no entities
  and adds no default attributes. It reports nothing in such a provider file or manifest, does not
  know the action of a filter there, nor a resource whose value is written with an `&` in such a file.
- **Several projects in one command-line run** (`gap-libraries`): `project.properties` may make one the
  other's library, whose resources and manifests lint then reads with its own. A reference that another
  directory's `res` (also) defines, and a filter that another manifest satisfies, are left alone, as
  is a provider in one directory for an activity in the other.
- **Values lint reads and aapt2 does not** (`gap-prefixed_values`): one whose element has a prefix
  (`<x:string name="a">`), and one in a `<declare-styleable>`. A reference to a resource of that name is not
  followed.
- **Files the run leaves out** (`exclude`, `include`): greenlight does not follow a reference to a resource
  that only a values file it did not read could define, and reports no filter in a module where it did
  not read a manifest.

## `CoreLibDesugaringV1` (`gradle_dsl.rs`)

Ported against lint 9.6 run by `./gradlew lint` (`tests/fixtures/lint/gradle/desugar` and
`desugar-sdk`, exact). It reports a `com.android.tools:desugar_jdk_libs` 1.x declaration in an
Android module's `build.gradle.kts`, any configuration, when the module's compile SDK is 35 or
later. lint asks the build model for that SDK. greenlight takes the model's (`.greenlight/model`);
without one, the last compile SDK the script sets for `android`: `compileSdk = N`,
`android.compileSdk = N`, `compileSdk { version = release(N) }`, or a `libs.versions.x.get().toInt()`
in either form; only when the script sets none, what greenlight read of the module's build. A last
setting it cannot read (a variable, a call, a preview, another receiver such as
`configure<LibraryExtension> { }`) leaves it silent, never judged by an earlier one
(`desugar-sdk` has both). What it leaves to lint (`tests/fixtures/lint/gradle/gap-desugar` shows
the first three):

- **A version catalog.** lint reports the `libs.versions.toml` entry itself (the version, or the
  library's own version string), once per run and whether or not a module uses it; greenlight
  does not report this check in TOML files. A `libs.…` accessor in the script gets no finding from lint either.
- **A version that needs evaluating:** a string template (`"…:$v"`, which lint resolves through
  the build model) and a range (`[1.0,2.0)`); and a prerelease or other non-numeric version.
- **A compile SDK greenlight does not know:** set by a convention plugin with no model
  (`.greenlight/model`), last set in a form it does not read (a variable, a call, a catalog
  version other than a plain `[versions]` string read by `libs.versions.x.get().toInt()`, another
  receiver), or a preview (`compileSdkPreview`, `preview(…)`).
- **Groovy build scripts**, which greenlight does not parse.

The version lint suggests is the newest stable 2.x of `desugar_jdk_libs` it finds in Google's Maven
repository (online, or its cached index; lint is silent when it has neither). greenlight writes
`LATEST_DESUGAR_JDK_LIBS` (`src/rules/lint/gradle.rs`, 2.1.5): when Google publishes a newer one,
the message differs until that constant is updated from
`https://dl.google.com/dl/android/maven2/com/android/tools/desugar_jdk_libs/maven-metadata.xml`.

## `Aligned16KB`, `GlobalOptionInConsumerRules` (`dependency_detector.rs`)

Both open the AARs a module depends on, for native libraries that are not 16 KB aligned and for
global options in `proguard.txt`. Ported against lint 9.6 run by `./gradlew lint`
(`tests/fixtures/lint-model/library_contents`, judged in `tests/model_lint.rs`: no extra). They need
the build model (`.greenlight/model`), whose AAR directories they read. What they leave to lint:

- **A library that no build script or catalog names**, or that a script names only as `libs.x`
  and the catalog's one finding is another library's. lint reports it inside the unpacked AAR, an
  absolute path in Gradle's transform cache with a hash of its own. These are most of the findings
  of a project that uses a catalog: lint gives a catalog one finding per check, for the first of its
  libraries with a problem. For this reason the hand-off keeps both checks with lint.
- **A library that not every variant has** (`debugImplementation`), has in two versions, or that is
  on the compile classpath alone (`compileOnly`): the model does not say which variant lint
  analyses, or where the AAR is unpacked. When such a library is in the catalog before the first one
  with a problem, no library of the catalog is reported, unless its AAR can be read and is fine.
- **A declaration that has to be evaluated** (`"com.acme:$name:1.0"`), and every one after it in that
  script, as lint reports only the first that names the library.
- **Several catalogs with a problem**, a catalog greenlight cannot read whole, and one where it does
  not know which project's run reads it: then no library of a catalog is reported, in scripts either.
- **A script the build script applies** (`apply(from = "deps.gradle.kts")`): lint looks for
  declarations there too, after the module's own script.
- **Test artifacts.** Unless `ignoreTestSources` is set, lint reports the libraries again for the
  tests, in the cache.
- **Dynamic features, Groovy build scripts, a module whose dependencies the model does not have**, and
  a model of another machine (`greenlight model --bundle` has the AARs' manifests only).

## `InvalidPackage`, `TrulyRandom` (not ported)

Both read compiled classes, so lint's command line on sources reports neither. Measured with
`./gradlew lint` (lint 9.6):

- **`InvalidPackage`** (off by default) is reported at a jar, without a line. One of a repository, and
  one in another module of the project, are at an absolute path (the Gradle cache). One of
  `files("libs/foo.jar")` is at that file, but the message names it with the machine's path
  (`Invalid package reference in __local_aars__:/home/…/app/libs/foo.jar; …`). Each package is
  reported once, for the first jar on the runtime classpath that uses it: with a jar of a repository
  and a local one that both use `java.awt`, only the local one was reported. The build model does not
  have the jars of the runtime classpath, so greenlight could not tell which comes first.
- **`TrulyRandom`** is reported in the source, at a line of the class's debug information
  (`KeyGenerator.getInstance(…)`, `SecureRandom()`, `Cipher.init(Cipher.ENCRYPT_MODE, …)`), but
  only in a module whose `minSdk` is 18 or less or not set, and once: for the first such call in the
  order of the compiled classes and their methods. In a class with two functions and a property that
  each make a `SecureRandom`, it is the property's, the last in the file. A Java class comes in that
  order too, a call in an inline function is reported in the file that calls it without a line, a
  call the compiler drops is not reported, and a suppressed first call or a
  `Class.forName("org.apache.harmony.xnet.provider.jsse.NativeCrypto")` anywhere silences the module.
  A module with one such call could be judged from its source; that is not done, for a check that says
  nothing of an app for Android 4.4 and later.

## `BomWithoutPlatform`, `GradleDeprecatedConfiguration` (`gradle_dsl.rs`)

Ported against lint 9.6 run by `./gradlew lint` (`tests/fixtures/lint/gradle/bom`,
`deprecated-config`, `names-forms`, `names-plugins` and `names-conventions`, exact), for a
module's `build.gradle.kts`. `gap-names` and `gap-dynamic-features` beside them show what is left to
lint:

- **A coordinate that needs evaluating.** A template or an escape before the last colon
  (`"$group:core:1.0"`), or for a BOM a version that may bring a colon of its own (`":"` in the
  initializer of what it names, `\u003a`).
- **A dependency in `return@label …`, or in an anonymous function** (`dependencies(fun … { … })`).
- **`GradleDeprecatedConfiguration` of a `compile` configuration outside tests**, where greenlight
  does not know the module's type: lint's message offers `api` as well when another module can
  consume the module (a library, a dynamic feature, an application whose `dynamicFeatures` are not
  empty). Without a build model (`.greenlight/model`) they are empty when nothing can set them out of
  greenlight's sight: not the application's script, a script or plugin it applies with `apply(…)`, a
  plugin that is not Android's, Google's or Kotlin's, nor the root project's script (one that
  configures other projects or applies a script may). They are also empty when no
  `com.android.dynamic-feature` module depends on the application in the model. They are not when one
  depends on it and the script gives them a literal in a statement that always runs. A library's or
  a feature's type is its plugin's, or the model's.
- **A dynamic feature whose application lists it out of greenlight's sight.** lint reports a
  feature's script with the application that lists it in `dynamicFeatures`, and nowhere when none
  does. greenlight reports it when the script of a module it depends on, or the root project's, has
  that name.
- **A multiplatform module whose convention plugin applies `com.android.lint`.** Without that
  plugin a `com.android.kotlin.multiplatform.library` module has no lint task, so greenlight is
  silent unless the script applies both. (A `com.android.test`, fused library, asset pack or AI pack
  module has no lint task either. Where a convention plugin makes a module a test module, the
  script's `targetProjectPath` says so, else the build model.)
- **A BOM in a string of several dollars** (`$$"androidx.compose:compose-bom:1.0"`), and a finding
  under `@SuppressLint`: lint ignores the annotation in a build script, greenlight honours it.

## Build-script checks of libraries (`gradle_library.rs`)

`FragmentGradleConfiguration` (fragment-testing, fragment-testing-manifest),
`TestManifestGradleConfiguration` (ui-test-manifest) and `MissingKeepAnnotationPlugin`
(androidx.annotation.keep) ship in those libraries' `lint.jar`s. lint loads the jars on the compile
and runtime classpaths of the variant it analyses, tests' not among them, so a library that only
`androidTestImplementation` or `releaseImplementation` names is judged nowhere. Both fragment
libraries define `FragmentGradleConfiguration`: a fragment-testing-manifest coordinate is reported once
by each of the two jars that is loaded, a fragment-testing one by its own jar only.

Ported against lint 9.6 run by `./gradlew lint`
(`tests/fixtures/lint/androidx_activity_fragment/gradle_*`, `compose_ui/gradle_*` and
`androidx_keep_plugin/gradle_scripts`, exact). greenlight reports only where it knows that the jar is
loaded: from the build model (`.greenlight/model`), the debug variants' runtime classpaths; without
one, a declaration of the module's own script, in a top-level `dependencies { }`, in a configuration
the debug variant has. What it leaves to lint (the `gap-gradle_*` cases beside them: 38 of lint's
44 findings missed):

- **A library greenlight does not see on the classpath.** Without a model: one that another module or
  library brings, or whose version it cannot read (a variable, a range, a catalog version that is no
  plain string, one the script does not say unless it names the Compose BOM), and what a `compileOnly` library, or any in a script that says `exclude` or
  `isTransitive`, brings with it. With a model: one that is on the compile classpath only.
- **A release whose AAR has no `lint.jar` of the check**: fragment-testing before 1.2.2,
  ui-test-manifest before 1.2.0-rc01 (read from every published AAR; fragment-testing-manifest has had
  it since its first, 1.6.0-alpha04). A prerelease of 1.6.0 and of 1.2.0 is left alone too.
- **A build that may give the module other libraries than it declares**, without a model:
  `resolutionStrategy` (not for the keep library, whose only release has the jar),
  `dependencySubstitution`, `eachDependency`, `withDependencies`, `withModule`, `replacedBy`, a
  component metadata rule, `enforcedPlatform`, Spring's `dependencyManagement`, and `configurations`,
  whatever is done with it, but for making one (`configurations.create("x")`) and for an
  `all { }` or `configureEach { }` of nothing but `exclude`s that name none of the libraries. They
  count in the module's script, in one above it that configures other projects (`subprojects { }`), in
  one that names another project (`project(":a") { }`), in a script other than a
  `build.gradle(.kts)`, and in the sources of `buildSrc` and of included builds
  (`Project::unread_build`): for every module, since greenlight does not know which they reach
  (`gap-gradle_build_changes`, `gap-gradle_sibling`, `gradle_build_src`). So does a function named
  `dependencies` or as a configuration, an import of that name, and a `return` in the
  `dependencies { }` before the library.
- **A plugin greenlight does not know**, the project's own convention plugins among them: it may do any
  of this and the next. The ones it knows (`PLUGINS` in `gradle_library.rs`) are Android's, Kotlin's,
  a few of Gradle's and some thirty others, measured to change nothing (most in `gradle_plugins`).
  It counts in the module's script and in those of the directories above it, in the settings script, and
  in an `apply` in a script or in build logic, which counts for every module. An `apply(from = …)` of
  anything but a `.gradle` or `.gradle.kts` file of the project is the same (`gap-gradle_applied`,
  `gap-gradle_included_build`). With a model only the variant is in doubt (next).
- **A catalog `libs` that is not `gradle/libs.versions.toml` alone**: a library through it, where the
  settings (or build logic) create or change `libs` or name `defaultLibrariesExtensionName`, or the
  script has a `libs` of its own. A catalog version with a `prefer`, or a `reject` of a range.
- **A build whose lint may analyse another variant than the debug one**: `testBuildType`, `isDefault`,
  `beforeVariants` or `variantFilter` in the same places, the plugin `androidx.benchmark`, which has
  lint analyse the release variant, or a plugin greenlight does not know. A library in a `debug…`
  configuration then counts for nothing; with a model, only one on the classpath of every variant does.
- **A build whose settings name `buildFileName`**: nothing is reported in it.
- **Not seen**: a sibling module's plugin that reaches into the module, and Gradle's init scripts.
- **A dependency in `return@label …`, or in an anonymous function.**
- **The module's kind.** A dynamic feature's script; one whose convention plugin makes it an Android
  module, without a model.
- **Other scripts**: Groovy ones, and one a module's script applies with `apply(from = …)`. A
  `build.gradle.kts` beside a `build.gradle` is not read by Gradle, and nothing is reported in it.
- **`MissingKeepAnnotationPlugin` through a version catalog** that lint's TOML parser reads otherwise
  than Gradle (`Catalog::irregular`), and in every script of a project with a second catalog that
  names the library or the plugin: lint has read that one in one module's run only.
- **`MissingKeepAnnotationPlugin` where greenlight does not know which dependency lint visits first**: it
  reports one per script, by the order of top-level properties, statements, then functions and classes.
  Left alone are a script with one of several such dependencies in a property's getter or delegate, and
  one with several where the first are in different functions, in a class or object, in a
  `do … while`, or in what is called when it is no name (`a("x")("y")`).
## `LifecycleAnnotationProcessorWithJava8` (`gradle_java_level.rs`)

Ported against lint 9.6 run by `./gradlew lint` (`tests/fixtures/lint/gradle/lifecycle-java8`,
exact): a dependency on `android.arch.lifecycle:compiler` or `androidx.lifecycle:lifecycle-compiler`,
in any configuration, in the `build.gradle.kts` of a module whose Java source level is 8 or later.
lint asks the build model for that level: `compileOptions.sourceCompatibility`, else the Java
toolchain's version, else the plugin's default (11). greenlight takes the level of
`.greenlight/model` (its `java-source` record). What it leaves to lint (`gap-lifecycle-java8*`):

- **A coordinate that needs evaluating** before its version: a template, a constant or an escape in
  the group or the name; and one inside an expression lint does not evaluate (`"x:${"…".length}"`,
  `"…" as Any`, `"…" to 1`: `gap-lifecycle-java8-statements`).
- **Without a model, any build with a part greenlight does not know.** Something it does not know may
  set a level below 8 after the module's own, leave the module out, or keep lint from running there,
  so greenlight reports only when all of this holds:
  - The settings script is made of literal `include`s, literal `project(":x").projectDir = file("…")`
    moves, the usual blocks (`pluginManagement`, `dependencyResolutionManagement`, …) and a few
    statements that change no project (`rootProject.name = …`), with no plugin but Android's,
    Develocity's and Foojay's. An `if`, a loop, a function, `buildFileName` or `return` silences every module
    (`gap-lifecycle-java8-conditional`, `-listed`, `-return`, `-settings`, `-walked`).
  - The module's plugins and the root project's are of a list of Android's, Google's, Kotlin's and Gradle's
    own, named by a literal or the catalog. Any other may lower the level, as `gap-lifecycle-java8-plugins`
    does, so a module of a convention plugin needs the model.
  - No script is applied, and nothing else applies a plugin (`gap-lifecycle-java8-applied`; a scope
    function `apply { }` counts, `gap-lifecycle-java8-statements`), and no other library is on the
    `classpath` of the build scripts.
  - No level below 8, or that greenlight cannot read, is in the module's script, the root project's,
    another module's that says more of projects than dependencies on them, a script beside the modules'
    own, or the sources of `buildSrc` or an included build (`gap-lifecycle-java8-build`, `-logic`,
    `-parents`, `-setters`, `-conventions`). It reads `JavaVersion.VERSION_17`,
    `JavaVersion.toVersion(…)` and `valueOf(…)` of a literal or, in a module's script, of
    `libs.versions.x.get()` (unless the settings make catalogs of their own),
    `JavaVersion.current()`, `"1.8"` and `17`. A toolchain it cannot read counts where the module sets
    no level.
  - The same files turn no lint option on or off, but for literals in the module's own `lint { }`
    (`gap-lifecycle-java8-silenced`).
  - The module has no `build.gradle` beside its `build.gradle.kts`.
- **Variants or tasks that may be off** (`beforeVariants`, `variantFilter`, `enabled = false`,
  `onlyIf`) in the same files, with a model too: lint may not run in the module.
- **A JVM module with `com.android.lint`** whose Java plugin greenlight does not see, and a multiplatform
  one that does not say `kotlin { jvm() }` in its script, without a model: lint analyses its JVM
  targets only. The `android { }` target of `com.android.kotlin.multiplatform.library` is left to
  lint, with a model too (`gap-lifecycle-java8-kinds`).
- **A dependency in the `buildscript { }` of the settings script**, which lint reports when the root
  project is an Android module, and one in a script that the module applies (`more.gradle.kts`).

A library that `buildSrc` or an included build depends on is taken to set no level.

`R8GradualApi` is not ported, as lint never reports it in a Gradle run: the Android Gradle Plugin always
writes the property it asks for (`highlightGradualR8Api`) as false.
## `MissingPurpose` and `InvalidPurposeString` (`purpose_declaration.rs`)

lint reads which permissions require a purpose from the compile SDK platform's
`data/permission-versions.xml`, and greenlight reads the same file beside `android.jar`. No platform up
to 38.0-beta2 ships it, so on those neither tool reports anything. The fixtures
(`tests/fixtures/lint-platform/purpose_declaration/`) were recorded on a platform with such a file
added (`tools/lint/oracle-platform.sh`), in the shape lint's own tests give it. When a platform
ships one, record them again on it.

In lint's command-line layout greenlight leaves to lint:

- **A manifest whose merge fails and where lint then finds the wrong element** (`lost_first_child`,
  `lost_plain_name`): one with no white space before its first element, or a permission with an
  attribute `name` or `id` without a prefix. So is a duplicate permission where it does not know
  whether the merge fails.
- **A finding about a `purposeString` where greenlight does not know whether the merge fails**,
  because its place depends on it: a package without a dot (`state_package`), text in one of two
  elements with the same key (`state_twice_text`), two `<application>` or `<uses-sdk>`, a
  `<nav-graph>`.
- **A permission asked for deeper in the manifest first** (`deeper_before`, a `<uses-permission>` in the
  `<application>`): lint reports the root's at that one.
- **A `targetSdkVersion` that is a codename** (`target_codename`): lint takes it for a level. So is a
  manifest whose `<uses-sdk>` states any level but in digits (`levels_signed`).
- **A string that a folder of a minor version defines too** (`values-v36.1`, `string_minor_version`).
- **Libraries named in `project.properties`** (`library_reference`), whose manifests are merged.
- **A manifest that declares entities** (`<!ENTITY …>`, `entities`), here and in a Gradle build.

In a Gradle build it needs an up-to-date project model, and decides for application modules only,
for a permission of `src/main/AndroidManifest.xml` that is asked for once and with nothing else in the
merge to change it (`gradle-modules`: 8 of lint's 20 findings, no extra). Left to lint:

- **A library module's own report**, whose target level is its `lint { targetSdk }`.
- **A permission from another module's or an AAR's manifest**: lint reports it in a file of the build
  directory.
- **A permission that another manifest of the module or an AAR's asks for too, or a module it depends on
  in other words**, one asked for twice, one with instructions to the merger (`tools:node`) or a
  placeholder (its purposes' too), and one of `src/debug` or a flavor. So is a permission that one of
  them may name by a placeholder (`${permission}`, `gradle-sources`).
- **A module whose `minSdk` or `targetSdk` is a preview**, one with flavors or build types that set SDK
  levels of their own, and one whose variants a script or any plugin gives a level, a manifest or an edit
  of the merged manifest (`beforeVariants`, `onVariants`, `gradle-variants`): the model says that they
  do (`variant-api`), not what. A model of a greenlight that did not record it decides nothing.
- **A module with a variant whose libraries the model leaves out**: one with `test` in its name
  (`latestDebug`, `gradle-sources`), or one that `greenlight model --variant` did not ask for.
- **A module with a manifest that greenlight does not read as its own**, or that depends on one: outside
  the project, in a directory it passes over, shared by two modules, or a flavor's taken for a test's
  (`abTest`); and one whose overlay has `tools:node="mergeOnlyAttributes"` on its root
  (`gradle-sources`).
- **An application with dynamic features** (`gradle-merged`): their manifests are merged into its own.
- **A purpose string that `src/main/res` does not define**, or defines once wrongly while another source
  set, another module, a `resValue`, a task or an AAR may define it too, or a values file that greenlight
  does not read: the message names two of them. (With two in `src/main/res`, lint names those.)
- **A run that leaves files out** (`exclude`, `include`): one of them may be such a manifest.

## The densities a build keeps (`MipmapIcons`, `IconDensities`, `IconMissingDensityFolder`)

lint's `Project.getApplicableDensities()` is the densities (`ldpi` … `xxxhdpi`) its variant's
`resourceConfigurations` (`resConfigs`) name: the `defaultConfig`'s and those of the variant's product
flavors. `MipmapIcons` reports only when there is one; the two icon checks then ask for those
folders in place of `mdpi` to `xxhdpi`. Measured with lint 9.6 run by `./gradlew lint`
(`tests/fixtures/lint/manifest/gradle`, `tests/fixtures/lint/icon/gradle`). greenlight reads them
(`ModuleInfo::densities`) from the model, or without one from what the module's
`build.gradle.kts` says of `android { defaultConfig { } }`: `+=`, `add` and `addAll` of string
literals and `listOf(…)` / `setOf(…)` of them, `resConfigs(…)` and `resConfig(…)`. What it leaves
to lint:

- **A density of a product flavor only.** Which flavors lint's variant has depends on the task
  (`lint` takes the default variant, `lintPaidDebug` another), so the three checks say nothing for
  such a module (`gap-mipmap_flavors`). The model lists the flavors' values with the
  `defaultConfig`'s: for a module with flavors only what the script says of the `defaultConfig`
  counts.
- **The manifest of a build type or a flavor** (`src/debug/AndroidManifest.xml`), for the same reason:
  `isDefault`, `testBuildType` and a `beforeVariants` filter choose the variant too
  (`mipmap_script`). `MipmapIcons` looks at `main`'s only, and without a model at none where the
  script moves one (`manifest.srcFile(…)`, `setRoot(…)`).
- **What is no literal** (a variable, a value set under an `if` or after a `return@…`).
- **A script that may take values away**, anywhere: `clear()`, `-=`, or another use of
  `resourceConfigurations` greenlight does not follow (a script's `finalizeDsl { }` runs last,
  wherever it is written), or a declaration of the script's own by that name.
- **What another script or a plugin sets or takes away, without a model.** `MipmapIcons` does not see a
  convention plugin's or a Groovy script's values, nor a module whose Android plugin a convention
  plugin applies. All three checks say nothing for a module without a model as soon as a Groovy
  script (anywhere but in a `src` directory), a build script the run leaves out (`exclude`), or the
  sources of `buildSrc` or of an included build name `resourceConfigurations`, nor for any module
  once a build script changes other projects' (the root's, `subprojects { }`, `project(":x") { }`):
  `gap-densities_elsewhere`, `gap-mipmap_elsewhere`.
  They cannot know of a published plugin's, and the icon checks can then report folders lint does
  not ask for: run `greenlight model`.
- **A library whose resources are off** has no `resourceConfigurations` in lint's eyes. The model does
  not say whether they are, so `MipmapIcons` says nothing in a library when a part of the build that
  is not followed names `androidResources`.

## `ExpiredTargetSdkVersion`, `ExpiringTargetSdkVersion`, `OldTargetApi` (`gradle_target_sdk.rs`)

Ported against lint 9.6 (`tests/fixtures/lint/gradle/target-sdk*`, exact), for a module's
`build.gradle.kts`, the version catalogs and manifests. Lint 9.6 looks nothing up: it knows Google
Play's requirement of 2023 (API 33, 30 for a Wear app, from 2023-08-31), so a level below it is
expired on any later day, and `ExpiringTargetSdkVersion` is never reported by a machine whose clock
is right. greenlight reports it where `[lint] today` in `greenlight.toml` names an earlier day (the
cases `target-sdk-before-deadline`, `before-deadline*` and `deadline-day`, recorded with lint's own
calendar set). A newer lint that knows a later requirement needs the constants of
`gradle_target_sdk.rs` updated. What it leaves to lint (`gap-target-sdk*`):

- **Whether a module is a Wear app, where greenlight cannot tell.** The required level is another
  then, so it reports none of the three. lint asks the merged manifest of the variant it analyses.
  greenlight reads the module's `main` and `debug` manifests and those of the project modules an
  application or a dynamic feature has on its debug runtime classpath. It is silent where the watch
  feature is named by a product flavor's manifest or dependency (`freeImplementation`), beside another
  merge marker than a lone `tools:node="remove"`, by a dynamic feature of the application, by a module
  in a configuration written as a string (`"api"(project(":wear"))`, `add("api", …)`), by one that a
  script may drop again (`exclude`, a substitution, an `if`), or, with a build model, by an external
  library's manifest.
- **A module that may reach a watch module out of sight, without a build model**
  (`gap-target-sdk-reach`, `gap-target-sdk-logic`, `gap-target-sdk-layout`). Where some module of
  the build names the feature, greenlight reports on an application only if it reads every module
  its script depends on. It is silent for a Groovy script on the way, a plugin that is not one of
  `KNOWN_PLUGINS` (an id under `com.google.` or `androidx.` may be the build's own), anything
  applied but a known plugin (`apply(from = …)`, `apply<X>()`), a project named otherwise than by a
  literal or by its accessor (`project(path)`, `findProject(…)`, `rootProject.subprojects`) or that
  may be one by a coordinate or a file (`mavenLocal()`, `includeBuild(".")`, a script that says
  `.aar`), a root project's script or settings that configure projects, a project in the sources of
  `buildSrc` or of an included build, and settings that compute a module's directory. A library's
  test fixtures count as the library (`target-sdk-parts`), and where the build has a configuration
  extend another (`extendsFrom`), any configuration may be on the runtime classpath, with a model
  too.
- **A build with a part out of sight, without a build model** (`gap-target-sdk-outside`): greenlight
  reports none of the three on any application of a build whose settings name something outside the root
  (`includeBuild("../x")`, `includeFlat`, a `projectDir` there) or apply another script, that has the
  watch feature in a manifest of an included build or of an `.aar` file in the tree, or of which the run
  has one directory only (`greenlight check app`, where `app` is not the root of its build).
- **A merged manifest the build changes** (`SingleArtifact.MERGED_MANIFEST` in a module's or the root
  project's script, or transformed in the sources of the build).
- **A build whose default variant may not be the debug one**: a script of the module or of the root
  project, or the sources of `buildSrc` or of an included build, name `isDefault`, `testBuildType`,
  `beforeVariants` or `variantFilter`. What only the debug or the release variant has is then not
  known.
- **An external library that names the watch feature, without a build model** or with one that does not
  know the application's libraries (`--no-manifests`, a classpath Gradle could not resolve, files that
  are gone) (`gap-target-sdk-libraries`, `target-sdk-aliases`, `gap-target-sdk-watch-libraries`).
  greenlight does not see its manifest and goes by its name. Most of Horologist's libraries name the
  feature (0.8.4-alpha), and so do others for watches (`co.tryterra:terra-wearos`,
  `org.jraf:android-wear-color-picker`, `com.github.fleker:hourglass-wear`,
  `fr.nicolaspomepuy.androidwearcrashreport:crashreport-wear`), so greenlight is silent on an
  application whose build script, the root project's, or that of a module it may be merged with has a
  coordinate or another string with `horologist`, `wear` or `watch` in it, or every part of a catalog
  alias or bundle of such a library, also where lint does report (`compileOnly`,
  `horologist-datalayer-phone`), and, when a catalog has such a library, or another script of the build,
  a `gradle.properties` or a catalog outside `gradle/` names one, on one whose dependencies it cannot
  read (as above; `findLibrary(…)` too). Not for a project's path, a `namespace` or `applicationId`, nor
  for `androidx.`, `com.google.android.wearable`, Play services and LeakCanary, which do not name the
  feature. It is silent too where such a script takes a library file from outside the root, from `src`,
  `build` or a hidden directory, or from a path it computes. None of 1,091 `.aar` files of Maven Central
  drawn at random names the feature (2026-12-22); with a library that does and says so nowhere in its
  coordinate, or one added by a plugin whose source is not in the build, greenlight takes the application
  for a phone's.
- **A dynamic feature with a watch library**: its merged manifest has no library its application has
  too, or that only another feature has. greenlight reports only where it can read all the modules, and
  not where the application has the library in any configuration (`compileOnly`).
- **A manifest that only mentions the feature** (in a comment, in a `uses-permission`): greenlight
  also reads the manifests as text, for those a run leaves out, and then says nothing of the module.
- **A manifest of a product flavor** (`src/free/AndroidManifest.xml`), or at a place the build script
  gives (`manifest.srcFile(…)`, `addStaticManifestFile(…)`), without a build model: lint reads the
  default variant's. Which feature such a module's manifest names is not known either.
- **A codename in a string template** (`targetSdkVersion("$name")`), and an entry of a catalog
  whose `[versions]` greenlight does not read as lint does (a `[versions.x]` table, a dotted key: see
  `SimilarGradleDependency`). The catalogs are read in one project's run, as for that check.
- **A Kotlin script a module applies** (`apply(from = "common.gradle.kts")`): lint reports the levels
  there too.
- **A module whose convention plugin makes it an Android module**, without a build model, as for
  every check of build scripts.

## detekt `Deprecation` (the certain subset of the compiler's `DEPRECATION`)

detekt reports the first `DEPRECATION` warning the compiler puts on each element. greenlight
reports two kinds of element, where it is certain (`src/rules/detekt/deprecation.rs`): calls
whose every remaining candidate is deprecated with one message (a project function or
constructor whose `@Deprecated` resolves to `kotlin.Deprecated` at level `WARNING`, with a
message of string literals, `+` and top-level `const val`s; a Java method or constructor of the
libraries, `Deprecated in Java`), and type references naming a deprecated project class or
typealias or Java class as written, plus annotated properties, companion/object qualifiers,
callable references, and Kotlin library `@Deprecated` metadata. Remaining gaps are tracked in
`tests/fixtures/types/Deprecation/missed.txt` (currently allowing 20 of 275; 255/275 matched,
92.7% recall, 0 over-reports):

- **Kotlin libraries' deprecations** (`capitalize`, `Char.toInt`, `sumBy`, `readLine`): their
  level, message and `DeprecatedSinceKotlin` (judged against API 2.4) are not read from the
  class files.
- **Properties, fields and Java getters as properties** (`h.oldProp`, `Date(0).year`,
  `Context.VIBRATOR_SERVICE`, `defaultDisplay`), with their accessor-specific annotations
  (`@get:`, `@set:`, `@property:`) and deprecated constructor `val` parameters.
- **Qualifiers and references**: a class or object used as a qualifier (`OldClass.create()`
  reports `OldClass`), an object as a value, `Foo::class`, callable references (`::oldFun`,
  `Base::f`), enum entries.
- **Operator forms**: `+`, `h[0]`, `invoke`, `for` loops' `iterator`, property delegates
  (`val d by state`, detekt's own test case), infix calls.
- **Calls the resolver does not settle**: `super.f()` (`super` is not typed), overloads it cannot
  narrow to the deprecated one (`any(1)` with `any(Any)` beside `any(Int)`), receivers it cannot
  type (`T::class.java.newInstance()`), the members of local classes (local functions the
  compiler does not report), Java constructors of `java.lang.String`.
- **Supertype calls of a class whose constructors differ** (one deprecated, another not, or a
  Kotlin library's): the compiler reports the constructor it picks there, and also the class when
  that is deprecated (`android.os.AsyncTask` comes out twice, as greenlight reports it too);
  greenlight reports a supertype call only when all the class's constructors agree.
- **`@java.lang.Deprecated` on a Kotlin declaration**: the compiler reports it with an empty
  message; not taken.
- **Suppression greenlight cannot read for certain**: the compiler takes `@Suppress` arguments
  that are constants (`@Suppress(SUP)`, `@Suppress(pkg.SUP)`, at file level too) or strings with
  escapes, and `kotlin.Suppress` under another name (`typealias Sup = Suppress`,
  `import kotlin.Suppress as Sx`). Where a `Suppress` around has an argument that is not a plain
  string literal, or an annotation that is or may be `kotlin.Suppress` under another name says
  `DEPRECATION` (or anything not literal), nothing is reported, even when the constant turns out
  to name another warning (`@Suppress(OTHER)`).

Measured against detekt itself: the fixture (255 of 275, 0 extra); every other type fixture as a
corpus (9 of 12 findings, 0 extra); the `lint-types` fixtures with the Android 35 platform and
their AndroidX libraries (187 of 236, 0 extra) and the `lint` fixtures likewise (130 of 390, 0
extra: most of the rest are `Handler()` supertypes, whose class has an undeprecated constructor
too, and fields); Element X with its model (0 and 0: the project builds with warnings as
errors).

## Findings lost coming from an earlier alpha

Some rules that an earlier 2.0 alpha runs without a classpath run only with type resolution in
alpha.7, so greenlight does not port them. A project that moves its pull-request gate from such an
alpha to greenlight loses their findings silently.

- **UnusedParameter** (on by default). alpha.6 reports unused function parameters with no
  classpath; alpha.7 reports none.

This is the only such rule between alpha.6 and alpha.7: of the rules both releases have, it is the
only one that gained detekt's `RequiresAnalysisApi` marker, and on greenlight's detekt fixtures
alpha.6, with no classpath, reports no other rule that `greenlight rules --unported` lists as needing
type resolution. Releases before alpha.6 were not checked.

The deep tier covers it: import a real detekt report (`[import]` in `greenlight.toml`) made by a
run that includes the rule, which for alpha.7 means one with type resolution. Following an earlier
alpha's defaults is [issue #2](https://github.com/aglose/greenlight/issues/2); as decided there, it
covers only the rules greenlight implements, so it does not bring these back.

## Adversarial lint audits

The Kotlin, security and XML cases under `tests/fixtures/lint/*/adv_*` include
cross-detector reports. The fixture runner reads every ID in the case's `ISSUES` list.
The `adv_dispatch` case checks lookalike receivers, same-name factories, chained calls
and suppression. The Gradle and Kotlin DSL case `gradle/adv_dependency_calls` contrasts
fixed and dynamic dependencies, direct and indirect calls, processor configurations,
paths and SDK settings. Generate its report with `tools/lint/gradle-fixture.sh`.

The typed `adv_receivers` fixtures cover aliases and shadowing in AndroidX fragments,
lifecycle and WorkManager, Coil extension lambdas, RecyclerView branch exits and
LintImpl compiler and UAST type references. The eight new fixtures have 22 matching
findings in lint 9.6.0-alpha08. These probes supplement the original Kotlin, resource,
typography, layout, accessibility and drawable audits. They do not prove every input.

For the broader Kotlin sweep, set up the environment for `tools/lint/oracle.sh`,
run `tools/ci/lint-classpath.sh` and build a release binary. Run
`python3 tools/lint/audit-suppressions.py`. It selects one recorded Kotlin example
per issue and creates a control and a copy with `@file:Suppress`. In the SDK 35
audit 132 of 168 sampled issues fired in both controls. Of these, 126 agreed on
the suppressed count. The other 36 samples lacked a shared positive control.

The following suppressed probes still produce findings in lint that Greenlight misses.
The audit script records the counts and rejects changed results.

| Issue | Lint | Greenlight |
|---|---:|---:|
| BadHostnameVerifier | 5 | 0 |
| EnsureInitializerMetadata | 3 | 0 |
| EnsureInitializerNoArgConstr | 2 | 0 |
| ParcelCreator | 1 | 0 |
| RecyclerView | 6 | 0 |
| TrustAllX509TrustManager | 2 | 0 |

The [release scorecard](SCORECARD.md) also records differences against projects using
AGP 9.4.1. Commons has extra findings from AppBundleLocaleChanges,
ClickableViewAccessibility and PrivateResource (two). File Manager has an extra
EllipsizeMaxLines. Keep the project's upstream lint report authoritative for these cases.

Fixtures named `gap-*` record inputs where greenlight is known to miss findings (never to add
them); the fixture test allows misses there and nothing else.

## Engine

- No Fatal severity: lint's Fatal issues are reported as Error.
- XML elements are dispatched by full tag name; lint matches local names. lint abandons a file's
  whole XML visit when one detector throws (modelled only in app_links).
- `ns_uri` returns the `xmlns` value undecoded (lint decodes entities).
- The root manifest's `<uses-sdk>` is read under the literal `android:` prefix, not by namespace.
- The module model carries `placeholder`, `res-value`, `build-config-field`, `res-config`, `compile_sdk`, and `variant-sdk` records from `.greenlight/model` (`#120`, Batch 4), with shared merged-manifest + placeholder helpers (`Project::merged_manifests` / `substitute_placeholders`) and `[lint] app-modules` / `--app-modules` app-scoped dependency filtering; full AGP variant manifest merging, non-manifest external-dependency inspection, version-catalog API, and `in_test_sources` in command-line layout remain partial.
- `XmlFile::stem()` cuts at the first dot.
- `@SuppressLint` without its import suppresses in greenlight and not in lint 9.6.
- The Gradle-path main target SDK has no command-line lint oracle (lint's CLI refuses Gradle
  layouts); it was checked against `./gradlew lint` on HomeSafe only.
- **Directories no file is read in** (`src/skipped.rs`): hidden ones (`.github`), `node_modules`,
  `Pods`, `DerivedData` and build output. A directory named `build` is a package, and read, only in
  a source set's Kotlin or Java directory (`src/<set>/kotlin/`, `src/<set>/java/`), and there not
  in a sample project (a directory with a build file, or a `src` beside the `build`). Anywhere else
  it may be any tool's output (`src/mobile/build` is Flutter's), so a package of that name in
  another layout (`src/com/example/build`, `java/com/example/build`) is not read. Only a path in it
  named on the command line of `check` gets a note.
- MergeMarker scans manifest and resource XML; lint also scans Gradle scripts and .properties.
- Without a `.greenlight/model`, lint's source sets are taken to be `<project>/src/<set>/`; when
  `.greenlight/model` is present (`greenlight model`), custom Android `sourceSets` directories and
  manifests (`java.srcDirs`, `kotlin.srcDirs`, `res.srcDirs`, `assets.srcDirs`, `manifest.srcFile`)
  inside the project root are discovered and mapped to their owning module and source set.

## The model and its staleness (`src/model/key.rs`, `src/model/mod.rs`)

- Which change is confined to some modules is told from the file's name and, for a module's
  script, from what it says now: a script that configures other projects (`allprojects`,
  `evaluationDependsOn`, `configure(…)`, `project(":x") { }`, a `gradle.` hook) makes the change
  global. A script that *stopped* doing so is not seen as such (the model keeps only hashes).
- Build logic in a package named `build` (`build-logic/src/main/kotlin/com/example/build/`) is not in
  the key: a change there does not make the model stale. Putting it in would make every model of such
  a project stale once.
- With `[model] stale = "hold"`, the parts of the model that are not types (a changed module's
  lint options, detekt task settings, source sets, SDK levels) are still used for the modules it
  is out of date for; only the rules that need types or read the model are withheld there.
- A model made with `--no-tests` has no `test-project-deps`: a module that depends on a changed
  one only through its tests is not withheld (its test files have no test libraries then anyway).
- Groovy scripts, Java and Groovy build-logic sources and lockfiles count byte for byte (CR LF as
  LF): a comment in them changes the key. Script plugins are named by string literals; a script
  applied from a path that is not one keeps every script plugin in the key.
- Not done (Batch 2): runtime classpaths only for app, feature and test modules (libraries' runtime
  classpaths give their `lint-jar` and manifest records, which library-module checks read, so the
  findings would change); the second artifact view only when the first is empty (the providers are
  stored by the configuration cache, and a lazy fallback is not known to stay lazy there);
  isolated projects (supported in piggybacked export and via `greenlight model --isolated-projects`,
  which uses `gradle.lifecycle.afterProject` instead of `allprojects`; standalone `greenlight model`
  still disables Isolated Projects by default unless `--isolated-projects` is passed); the library
  cache keyed per archive (its answers, "no such class" among them, are over the whole classpath;
  a per-archive store is a redesign).
- `model --only-stale` still configures every project (Gradle has no other way); it saves the
  resolution of the modules that are not out of date. It takes the options it is given, not those
  the model was made with: run it with the same `--no-tests` / `--variant` / `--no-manifests`. A
  changed module the model has no record of (one that resolved nothing) makes it resolve every
  module.
- Under the build's configuration cache (Element X), Gradle resolves the classpaths while it
  stores the cache, during configuration: `model`'s timing line then shows a long configuration
  and almost no resolution.
- A library bundle (`model --bundle`) holds the files under `GRADLE_USER_HOME`, the Android SDK
  and `JAVA_HOME` only: a library elsewhere (a `flatDir`, a JDK outside `JAVA_HOME` and the Gradle
  user home) is left out with a warning, and then read as gone. The bundle is a copy (about 360 MB
  for HomeSafe), not links: a cache that already holds the Gradle cache keeps two copies.
- The rules type every file against one classpath, the union of every module's. The modules of
  plugin builds (`java-gradle-plugin`, which `kotlin-dsl` applies) are in it since #210, with the
  build's own libraries (AGP, KGP, …; 118 files on Element X): of a library other modules have too
  (11 on Element X, kotlin-reflect 2.4.21, slf4j-api 2.0.18 and snakeyaml 2.5 newer than any of
  the app's), only the other modules' versions are in the union, so a plugin build's newer version
  does not stand in for the app's. A plugin build's own
  code is then typed against the app's version of such a library. A library only plugin modules
  have stays, at every version they have. A model written before the `gradle-plugin` record
  (0.4.2 and before) does not say which modules those are: every version is in, as before.

## ktlint `fix` (against `ktlint -F`, ktlint 1.8.0, all rules on)

Measured on three corpora (Element X, 4,769 files; 761 files of detekt rule repositories; HomeSafe,
1,289 files): 1, 1 and 25 files differ.

- **Output that does not parse is not copied.** In three cases `ktlint -F` writes code the compiler
  rejects; greenlight leaves that code as it was (and corrects the rest of the file):
  - `try-catch-finally-spacing` joins a `catch` to the `}` before it when a line comment sits
    between them, which puts the `catch` inside the comment (`} // why catch (e: E) {`);
  - the same with a `finally` after a line comment;
  - `class-signature` moves the first super type call to the front of the super type list without
    the line comment before it, and the comma that followed the call lands in that comment
    (`A // why,`), leaving two super types without a comma between them.
  The Element X file `CertificateVerifier.kt` is the first case.
- **Wrapping decided on a passing line length.** ktlint visits each node once per run and decides
  what to wrap on the file as the rules before it (and the nodes before it in the same rule) left
  it, including lines that are too long only for a moment (`multiline-expression-wrapping`
  indenting what follows a wrapped named argument one level too deep until `indent` runs).
  greenlight reproduces this for `binary-expression-wrapping` and `wrapping`, but not every
  interplay of `argument-list-wrapping`, `chain-method-continuation`, `multiline-expression-wrapping`
  and `function-literal`: an inner argument list wrapped where ktlint leaves it (or the reverse),
  or a call chain not split where ktlint splits it. This is all 25 HomeSafe files and the one
  other (`RawQuantityRules.kt`). Correcting a rerun's sites only once, as ktlint does, made more
  files differ, not fewer: the fixers still rely on later rounds for corrections ktlint makes in
  the same visit.
- **A comment moved off an annotated local declaration's line.** For `val a = 1 // c` followed by
  an annotated declaration, `spacing-between-declarations-with-annotations` puts the comment on a
  line of its own; ktlint's `indent` still sees it inside the first declaration and indents it one
  level deeper (which `ktlint` then reports). greenlight indents it as its own line.
- A doc comment link with a dot that no name follows (`[a.]`, `` `R.string.[pkg.]name` ``,
  `@param a.`) makes ktlint reject the file ("Not a valid Kotlin file"); greenlight does the same,
  reading links as the compiler's KDoc lexer of Kotlin 2.4 does (ktlint embeds 2.2.21), except that
  a link between backticks counts too, as it does in 2.2.21.

## lint `fix` (`greenlight fix --lint`, against `lint --apply-suggestions`, lint 9.6)

`lintfix::FIXES` currently ports safe byte-exact auto-fixes for 22 Android lint issues across 20
of lint 9.6's 27 `autoFix()` detectors (`DisableBaselineAlignment`, `UnsupportedChromeOsHardware`,
`UnsupportedTvHardware`, `EllipsizeMaxLines`, `WearBackNavigation`, `RtlHardcoded` redundant attrs,
`GridLayout`, `WrongCommentType`, `UnnecessaryArrayInit`, `AppLinkWarning`, `UnusedQuantity`,
`RelativeClassResolution`, `InvalidVectorPath`, `InnerclassSeparator`, `TrimLambda`, `ShiftFlags`,
`UseRequiresApi`, `ParcelCreator`, `GradleDeprecated`, `GradleDeprecatedConfiguration`,
`AppCompatCustomView`, and `KotlinNullnessAnnotation` warning-only redundant annotations). Lint's
remaining 7 detectors (`WearRecentsDetector` alternatives, Java-only `JavaPerformanceDetector`,
`SyntheticAccessorDetector`, `UseKtxDetector`, `KeepRuleDetector`, and internal lint checks)
are left unchanged. Within `DisableBaselineAlignment`, files lint edits and greenlight leaves alone:

- **Not UTF-8.** lint reads a file in its declared encoding and writes it back as UTF-8 without
  changing the declaration (an `ISO-8859-1` file comes back as UTF-8 that says it is Latin-1);
  greenlight edits only UTF-8 files (with or without a byte order mark, which lint drops and so
  does greenlight). Also a file with text before the first `<` that lint drops.
- **A root element greenlight does not answer `lookupPrefix` for**: one with a namespace prefix of
  its own, or a default namespace (`xmlns="…"`).
- **The Android namespace under another prefix** (`xmlns:a=…`, `a:layout_weight`): `check` does not
  report these findings (it goes by the `android:` prefix), so there is nothing to fix. Where both
  prefixes are declared, the edit is lint's (`a:baselineAligned`).
Findings a baseline holds (greenlight's, or lint's own `lint { baseline }`) and findings imported
from reports (`--import-lint`) are not fixed: lint fixes only the incidents it reports, and the
imported ones are another run's.

## Parser

- On invalid code only: `::Exception()` and a catch with two parameters recover differently from
  the compiler.
- `psi_start` binds no comment before a script's first declaration, nor a plain comment after a
  byte-order mark.

## Configuration and reports

- RuleConfig accepts option types detekt rejects; parity with a partial `--detekt-config` runs
  rules the config does not name.
- detekt trims messages in its checkstyle report; rules whose message can end in white space
  must trim themselves.
- `[detekt] config-version = "2.0.0-alpha.5"` follows alpha.5's default configuration (the rule set
  each rule's settings are read from and `@Suppress` by set name, which rules are on by default,
  alpha.5's `maxDestructuringEntries` of 3) as well as alpha.5's rule behaviour for
  `UnusedPrivateProperty` (no "only used as constructor parameter" report; non-`val`/`var`
  constructor parameters checked as `Constructor parameter ... is unused.`) and `UnusedParameter`
  (skipped on constructor parameters; syntactic per-function reference check),
  `CognitiveComplexMethod` (an object literal's functions count toward the enclosing function),
  `OutdatedDocumentation` (one finding per declaration naming the first mismatch; a type parameter
  is a plain `@param`; an `override` constructor property is documented like any other),
  `RedundantVisibilityModifier` (an `internal` constructor of an `internal` class is not reported)
  and `TrimMultilineRawString` / `MultilineRawStringIndentation` (a raw string is one whose text
  starts and ends with `"""`, so `$"""` strings and unclosed ones are skipped); the
  `*-alpha5` fixtures carry alpha.5's own output. Rules alpha.5 does
  not have (`EqualsWithHashCodeUseSameFields`, `OneTopLevelClassOrObjectPerFile` among the ported
  ones) do not run. Any other rules whose own behaviour changed between alpha.5 and alpha.7 still
  behave as in alpha.7. alpha.6 and other alphas are not supported; legacy 1.x signatures are
  accepted during `baseline --import`. `greenlight rules` lists alpha.7's rule sets and defaults
  whatever the version.
- `[detekt] compose-rules-version` changes only what compose-rules changed in `ModifierReused` and
  `ModifierNotUsedAtRoot` between 0.6.2 and 0.6.8 (#659 in 0.6.3, #711 in 0.6.8; fixtures
  `ModifierReused-compose-*`, `ModifierNotUsedAtRoot-compose-*` from the real 0.6.2, 0.6.3, 0.6.7
  and 0.6.10 plugins). `ModifierClickableOrder` shares the helpers those commits changed and
  behaves as 0.6.8 whatever the version (unmeasured on older releases); a rule a release did not
  have still runs when the configuration turns it on (the `Compose:` rules are off unless
  configured). The model takes the version from a `detektPlugins` dependency only where every
  module that declares one names the same release.
- `[[lint.modules]]` `min-sdk` is read by the checks of the project pass (`NewApi`, `InlinedApi`,
  `UnusedAttribute`, `RtlCompat`, `ObsoleteSdkInt`, ...), not by the second-pass checks that read
  the minSdk from the model's merged manifest (`DeprecatedSinceApi`, `Iterator`): without a model
  those stay silent in a Gradle build whose modules disagree. `init` writes the tables only for
  convention plugins it can map to the modules that apply them (a precompiled script plugin by its
  file name, a binary plugin by its `gradlePlugin { register }`), and leaves out a convention whose
  minSdk it cannot read.
- Imported reports (`[import]` / `--import-detekt` / `--import-lint` / `--import-ktlint`) preserve
  leading `/` on absolute paths outside the project root so imports skip outside-root paths
  cleanly.

## Rule sources (`[detekt] rule-sources`)

- **What runs** (v0.3.0+): a rule admitted whole over its call graph, every row it reaches
  verified. Of the 325 rules of the 46-repository corpus, 194 are admitted (59.7%,
  `tools/rulesrc/CORPUS-PARTITION.md`, up from 170 / 52.3%); the others (131) are listed with their
  first blocker by `rules --sources` and handed to detekt (`--not-running --format detekt-yml`). The
  refusals, each rule counted once by its first blocker: type resolution (58 rules), nested visitors
  (29), members not yet proven against the compiler or not known (12), comment navigation (8), a
  provider that does something a source rule cannot reproduce (concurrency, I/O: 5), I/O or the
  environment in a rule (3), PSI mutation / autocorrect (3), syntax outside the subset (spread
  argument, inner class: 3), `try`/`catch` (3), reflection (2), a visitor hook outside the
  delegation table (2), hash order (1), regex captures (1), static dispatch (1). The `Regex(...)`
  refusals of the first v0.3.0 partition (26 rules) are gone: `Regex` runs on greenlight's port of
  `java.util.regex`, without capture groups (`groupValues`, `groups`, `destructured` refuse).
  Helpers in a module not listed in `rule-sources` are named as unknown, not assumed.
- Differential gate (`tools/rulesrc/DIFFERENTIAL.md`, `DIFFERENTIAL-1X.md`), measured on the table
  of the first partition (93 admitted rules; the 77 admitted after it are covered by the end-to-end
  cases and the probes, but the large differential runs were not repeated for them): over 124788
  real findings of the 28 admitted 2.x rules, greenlight reports 114959, none the real detekt does
  not (detekt 2.0.0-alpha.7, and alpha.5 for Faire's rules); over 16 1.x modules (64 admitted
  rules, about 39,000 Kotlin files, detekt 1.23.8), 0 extra findings. The 9829 it misses on the
  2.x runs are files it skips (syntax errors, a view not modelled) and the stop of
  `ViewModelContract` (`x?.declarations.orEmpty()`: `orEmpty()` on a null of unknown static type).
  1.x files with a byte order mark, with `context(name: Type)`, with a code fence on a doc comment's
  last line or with a `$` in a `$$` string are not modelled and skipped. (The 1.x run skipped 205 of
  39,376 files, also those with a link `[text](url)` in a doc comment, which are modelled since.)
- Admission does not type receivers: a member call on a value lowering cannot type (a property
  read, a call result) needs every row of that name and arity to be verified, so one unproven
  row of a common name refuses every rule calling it (`contains`, `toString` and `isEmpty` were
  such names until their PSI rows were proven).
- `KtFile.name` (1.x) and `virtualFilePath` are the project root greenlight was given joined
  with the file's path; detekt's is the input path made absolute without resolving symbolic
  links, so a rule printing them differs when greenlight was given a resolved path and detekt a
  link (`/tmp` vs `/private/tmp`).
- Language subset: `try`/`catch`, anonymous functions (`fun(x) = …`), inner classes, spread
  arguments, lone surrogate escapes in strings (`"\uDE00"`), mutable state in an `object` or
  companion, and exception constructors other than `error(…)` / `require` / `check` are
  refused at their place. A companion `const val` read initialises the companion first (Kotlin
  inlines the constant and does not): a difference only for a companion whose `init` has side
  effects visible to the rule, which no corpus rule has
  (`tests/rulesrc/conformance/lang/classes_subset.kt`).
- A call `x.f(…)` that Kotlin binds to something other than a library or top-level extension `f`
  is refused (`static-dispatch`) rather than run as the extension (v0.3.4, #171). That something is
  a local, a parameter, a `for` variable, a `when` subject or a property of an extension function
  type named `f`, or a member extension property `f`. The property may belong to the rule class,
  a companion, an enclosing object, an implicit receiver or the visible top level. An import
  aliased to `f` from outside the module counts too. In a module that writes an extension function
  type (`X.(…) -> R`) anywhere, a declaration whose type greenlight cannot tell also counts: a
  delegated or untyped property, or an initialiser that is not a literal, a lambda, a constructor
  or a collection factory. This is conservative: such a rule is handed to detekt even where Kotlin
  would take the extension, and also where the receiver's own class has a member `f` but
  greenlight does not know the receiver's static type. On the 46-repository corpus no rule changed
  status. For `let`, any declaration or explicit import of that name refuses the call, including
  an explicit import of the project's own `let`, which greenlight resolved before v0.3.3. A name
  brought in by a star import of a library package outside greenlight's rows is not seen at all.
- No published rule jar is run, only rule modules with their sources in the repository.
- Typed source rules (2.x rules that implement `RequiresAnalysisApi`) run only on the Analysis API
  subset of `docs/RULESRC.md` section 18 (`analyze`, `returnType`, the `KaType` predicates
  `isBooleanType`, `isStringType`, `isIntType`, `isUnitType`, `isMarkedNullable`, `isClassType`,
  `ClassId`, `KtParameter.symbol`, `resolveToSymbol()`, and `resolveToCall()` with
  `successfulVariableAccessCall()` and its `symbol`, `singleFunctionCallOrNull()`,
  `argumentMapping` / `valueArgumentMapping`, a signature's `name` and `symbol`, the function
  call's `symbol` and its `valueParameters`); any other Analysis API member
  (`successfulFunctionCallOrNull()`, `combinedArgumentMapping`, `partiallyAppliedSymbol`, ...) or
  `bindingContext` keeps the rule refused (`typed`). A symbol or a variable access is answered only
  for a name that resolves to a parameter, a local or a destructuring entry of the file; a
  property, `it`, a type and a library name are withheld. A function call is answered only where
  greenlight's resolver picks one function or constructor and maps every argument; an implicit
  `invoke`, Java, an overload it cannot pick (with no classpath, overloads over library types), and
  a call that does not compile (detekt answers an error call info there, with a
  `singleFunctionCallOrNull()` where there is one candidate) are withheld. `==` of a mapped
  parameter's symbol is answered for a callee of the file, another file or a library, withheld for
  a local function's. Where the type is not certain to greenlight (an inferred type other than a literal
  or what `BooleanPropertyNaming`'s port proves, a platform type, a written name that does not
  resolve: with no classpath, anything but the Kotlin built-ins and their `java.lang` boxes) the
  rule reports nothing for that declaration or file (the whole file when the rule keeps state
  from one visit to the next: `var` fields, mutable collections, closures), and `check` prints a
  note per rule. With no classpath, a built-in classifier (`Boolean`, `List`, ...) is the Kotlin
  one even under a star import of a package declaring the same name, as kotlinc 2.4 resolves it;
  any other name under a star import of a package greenlight cannot see is unknown. On the
  typed probe (`tests/fixtures/rulesrc/_probe/*/typed`, with a classpath for detekt and none for
  greenlight) that is 468 of 591 findings reported, 0 extra; with the classpath, 0 extra over
  it and over inferred types through Java members (`probe/typed-platform-src`). Also withheld: a
  constructor parameter of an enum or annotation class with no classpath, `catch (e:
  Exception)`, and an inferred `Boolean` through a Java member (the resolver binds a Java type
  parameter without its platform flag, so greenlight cannot tell `Boolean` from `Boolean!` there).
  A rule that reaches a construct that throws by design (`throw`, `!!`, an index, `error`,
  `check`, `require`, `checkNotNull`, `requireNotNull`, `TODO`) stops instead of withholding, since
  the code it would skip may throw in detekt (which then fails the run); other exceptions in
  skipped code (a failing `as`, `first()` on an empty list) are not seen, so there greenlight still
  reports the rule's other findings where detekt would fail the run.
- State detekt keeps from one file to the next (`docs/RULESRC.md` section 6.1): a rule that
  changes a top-level property, object, companion or enum entry stops (all its findings dropped,
  one warning), even where detekt's result would not depend on the order of files. A rule that
  only reads such state while it could change (a mutable collection, a `var`) stops as well when
  any other rule stopped or a rule greenlight does not run is on. That rule may live in another
  module and never touch the state, so this is conservative: it drops findings, it never adds
  any. On the corpus (every module's rules on, over Element X and over `tests/fixtures`), no
  admitted rule stops for either reason.
- Importing a 1.x baseline, a primary constructor's finding is first tried with its 2.x-style
  signature, which is its class's. When the same rule has an entry for the class, the
  constructor's finding matches that entry, and its own 1.x entry (signed with the constructor's
  text) is not tried and stays unmatched. So a constructor finding detekt 1.x never baselined is
  suppressed by the class's entry: a miss, never an extra finding. The `is-public-local-v1` case
  leaves primary constructors out for this reason. Secondary constructors match.
- Discovery reads constants only. A rule set id, rule id or alias set that is computed
  (`System.getenv`, a function call) is shown as not read and counts as possibly on (handed off,
  fails strict mode). Option defaults that are expressions are shown as written.
- Read only from the listed directories. A provider or rule class in another module (a shared
  base class in a library module) is not found unless that module is listed too.
- `--all-rules` is measured only for a rule the configuration does not name (1.23.8 runs it,
  2.0.0-alpha does not); for a rule it names off, or names without `active`, the status is
  unknown.
- detekt 1.23.8 fails the whole run on an `aliases:` list under a plugin's rule
  (`PROBE-FINDINGS.md` section 8); greenlight reads the list for any custom-origin rule.
- A pack's custom-origin rule's default severity is its own (a pack's `severity:`, `warning`),
  not the detekt generation's; a source rule's is the generation's (1.x `warning`, 2.x `error`).
- `init` maps a project path to its directory as Gradle's default layout does; a
  `project(":x").projectDir = file(…)` in `settings.gradle(.kts)` is not followed (the project is
  named in a comment instead).

## Importing baselines (`baseline --import`)

- **detekt signatures** come from the node a rule reports about (`Finding::node`), or the leaf or
  other node it names with `Sink::sig_span` / `sig_node` (`tok()` names its token), matching both
  detekt `2.0.0-alpha.7` and `2.0.0-alpha.5` / `1.x` signatures when importing baselines. Imported
  detekt findings (`[import]`) resolve entity signatures from source line/column so `#pending`
  entries match them too. Which element a rule's entity is cannot be told from where it reports:
  `Entity.from(nameIdentifier)` and `Entity.atName(declaration)` report at the same place and are
  named differently (`Sink::name_leaf` and `Sink::name`), and `Entity.from(keyword, property)` is
  named by the property. The type fixtures carry the baseline real detekt wrote for them
  (`tests/fixtures/types/<Rule>/baseline.xml`), and every finding there must be held by it;
  a rule with a two-element entity also keeps the name detekt 1.x gave it (`LongParameterList`:
  the parameter list). A ktlint wrapper rule's finding is named by the leaf at ktlint's offset
  (`root.findElementAt(offset)`): a token, the white space between two (one space, once detekt
  has collapsed it), or a leaf of a doc comment (`/**`) inside the declaration the comment is
  bound to (`tests/fixtures/baseline-wrapper` holds detekt's baseline for these). detekt
  2.0.0-alpha.5 instead names it by the node the ktlint rule was visiting when it emitted
  (`Entity.from(node.psi)`); each wrapper finding carries that node too (`Sink::sig_visiting` /
  `visiting_leaf`), and `baseline --import` tries both names
  (`tests/fixtures/baseline-wrapper-alpha5` holds alpha.5's baseline: 130 of 130 held). alpha.6
  emits the same way per its source but was not run. A few
  malformed-code shapes (a doc comment that never ends before a loop
  body, a declaration after a stray block) are still named otherwise than detekt names them.
- **Build scripts under a model.** When `.greenlight/model` has a detekt task made for build
  scripts (`detektBuildScripts`, or one with `Kts` in its name), a `*.gradle.kts` file is checked
  by the task that takes it and by nothing else: a project without such a task (the root, a
  module that does not apply the convention plugin) has its script left unchecked, as the build
  leaves it. A plain `detekt` task whose `source` was set to the project directory in the same
  build would check those scripts too; the model does not record a task's sources, so that
  combination is not seen.
- **detekt** looks a finding up by file *name* in the module's baseline, so does greenlight; a
  module is the nearest directory with a `build.gradle[.kts]` from the baseline's, else the
  baseline's own.
- **lint** prefers an exact id, message and path match, and falls back to lint's
  `LintBaseline.sameMessage` (ported issue by issue: `NewApi` and friends match on the symbols in
  backticks and ignore the levels, and so on; a third-party detector's own `sameMessage` is not
  called), then to quote/whitespace/trailing-period normalization. lint tries `sameMessage` only
  when no entry of the whole baseline has the exact message; greenlight tries it per file, so it
  may hold a finding lint reports (a miss, never an extra). An issue's second and later locations
  are not modelled. A baseline written by a module that checks its dependencies
  (`dependencies="true"`) names a dependency's file by its path in that module (`src/main/...`):
  such an entry holds a finding in a module the baseline's module depends on, directly or through
  others (read from the build scripts and the model's `project-deps`), after the entries that
  name a file by its own path. The import report sorts what it kept (lint's own baseline already
  holds it in every run and it is not copied; Java source; needs types; off; not ported) and what
  matched nothing (file gone; file out of scope; the rule needs the libraries' types and the run
  has none; code changed, judged by whether a line still reads like `errorLine1`; another
  signature or message; greenlight misses it). The reasons are greenlight's reading of the run
  and the disk, not the real tool's. Positioned (`line > 0`)
  duplicates within one file are deduplicated on read and multiple variant baselines in the same
  module scope take the per-scope multiset union.
- **ktlint** paths are read relative to the module, then to the root; an absolute path is
  reduced against the root.
- `#pending` entries match findings imported from a deep-tier report (`[import]`), and
  unmatched entries for rules only covered by an imported report stay pending rather than stale.

## The classes XML names (`MissingClass`, `Instantiatable`, `InnerclassSeparator`, #186)

lint 9.6 reports a class an XML file names that its lookup does not find in the project or the
lint variant's compile classpath, whatever its package. greenlight does so only for a module the
model *decides* (`missing_class::undecidable`, one predicate for `check` and the hand-off);
elsewhere it reports only project-package classes, as before #186. The hand-off skips the three
ids only where every Android module is decided, so lint keeps them otherwise.

- **Which lint run.** greenlight judges a module by its debug variants (`debug`, `freeDebug`):
  what `lintDebug` and `lint<Flavor>Debug` check, the run the hand-off is for. A class only a
  release variant has (a `releaseImplementation` library, a file under `src/release`) is reported
  missing, as `lintDebug` reports it; `lintRelease` or `lint` (every variant) may report
  differently. Where the debug variants disagree (flavors with different libraries, project
  modules or source sets with sources), or the model has none (a model made with
  `--build-type release` or `--variant`), the module is undecided.
- **Undecided, with a model too (the ids stay with lint):**
  - the run does not read every file: `include` / `exclude` (greenlight.toml or the command line)
    or `[[detekt.sets]]` files-within. `[lint]` include/exclude and a targeted run narrow what is
    reported, not what is read, while the project check is on, so they do not;
  - a model made by 0.4.2 or before (no `classpath-projects`, `namespace` or `codegen` records:
    run `greenlight model`), an incomplete one (Gradle could not resolve the graph, or download or
    transform an artifact: `error` records), a module out of date in it;
  - a module whose libraries or boot classpath are not on disk; a project module on a judged
    classpath that the model lacks, that is outside the project (an included build), that has no
    build script of its own (greenlight would take its files for another module's), or that has sources outside `main` and whose variant the
    depending variant uses is not known (a JVM or KMP module with extra source sets; an Android
    one where no single variant's words are all in the depending variant's);
  - a module, or one on its classpath, whose class lookup has classes greenlight does not read:
    KSP, kapt, an annotation processor (a non-test `*annotationProcessor`, `kapt*`, `ksp*`
    configuration with dependencies), data or view binding, AIDL, RenderScript, a plugin applied
    from this list: Safe Args (`androidx.navigation.safeargs`, `.kotlin`), SQLDelight
    (`app.cash.sqldelight`, `com.squareup.sqldelight`), Wire, protobuf (`com.google.protobuf`),
    Apollo (`com.apollographql.apollo`, `apollo3`), BuildConfig (`com.github.gmazzo.buildconfig`),
    BuildKonfig, OpenAPI Generator, moko-resources, Compose Multiplatform (`org.jetbrains.compose`,
    for its resource accessors); test fixtures of a project module (`testFixtures(project(..))`)
    or a directory of classes (`files("classes")`) on a main classpath; a Java or Kotlin source
    directory under `build` or `generated`;
  - a source directory greenlight does not read as the module's: absolute, outside the project,
    under a directory the walk skips (build output, hidden ones), or named by another module too; or
    a Java or Kotlin source directory (not a test one) that has, at any depth, a directory the walk
    skips (a hidden one, `node_modules`): lint reads the classes there, greenlight does not. The
    model records a module's Java and Kotlin directories whether or not they exist, so a directory
    created after `greenlight model` is still known;
  - a manifest that names a class through a placeholder (`${applicationId}.Main`): lint resolves
    it per variant, greenlight does not.
- **Generators greenlight does not detect:** a plugin not on the list above that adds generated
  sources through the variant API (`variant.sources.java.addGeneratedSourceDirectory`), which
  leaves no trace in the DSL's source sets, and an annotation processor added to a configuration
  in `withDependencies` or at resolution time (the init script reads declared dependencies only,
  resolving nothing). A class such a generator makes, named from XML, would be reported missing
  by greenlight and not by lint after a build; none was found in the projects measured. A project
  that has one should `--keep MissingClass` and say so in an issue.
- **Silent per reference:** a name a `.java` file of the module may declare; `R`, `BuildConfig`
  and `Manifest` (and classes nested in them); XML in a test source set. XML in a source set no
  debug variant builds (`src/release/res/layout`) is not checked at all, as `lintDebug` does not
  check it, and the hand-off keeps the three ids with lint wherever a module has XML there that
  can name a class (a manifest; a file in `layout`, `menu`, `xml` or `transition`; a drawable
  with a `class` attribute or a class-name tag; `values/analytics.xml`:
  `missing_class::unjudged_xml`), for a lint run of another variant. A Kotlin file in a directory the model does not place in a source set is
  taken as seen by every variant.
- **Directories the walk skips inside source directories.** Where any Java or Kotlin source
  directory of the project (the model's; without a model, `<module>/src/<set>/java` and
  `kotlin`) has such a directory, undecided modules report no class missing: a class there may
  be declared in a package greenlight reads elsewhere. The walk itself still skips them (detekt,
  ktlint and the other checks do not read those files either).
- **Without a model** greenlight knows no variants, so XML in `src/release` (or any source set)
  is checked like `main`'s and a project-package class missing there is reported, though
  `lintDebug` does not check that file (as before #186). The hand-off keeps the ids with lint in
  any run without a model.
- **`Instantiatable` and `InnerclassSeparator`** check a class where it was found, reading its
  details from that classpath. In an undecided module, with a model, a library class is checked
  only where it is on one of that module's own debug compile classpaths (none where the model has
  no debug variant of it: such a class is taken to exist and not checked), and a project class
  only where it is declared in `main` or a source set a debug variant of its module builds (a
  class only in `src/release` is taken to exist and not checked; `lintDebug` reports it
  missing, and the ids stay with lint). With `--classpath` and no model, that one classpath is
  every module's, as before #186.
- **Before #186 and #209**, `check` attached the model's classpath after configuring the checks,
  so with a model and no `--classpath` `MissingClass` ignored the libraries, `Instantiatable` and
  `InnerclassSeparator` did not run at all, and the checks that keep the classpath from
  `configure` (`sdk_int`, `androidx_work`, `androidx_uiautomator`, `view_binding_type`,
  `recycler_view`, `slices`, `wrong_thread_interprocedural`, `registered`, `work_manager`,
  `view_type`, and `UnusedAttribute`'s API table) saw none, while the hand-off gave their ids to
  greenlight. The classpath is now given before the checks are configured
  (`model::attach_for_run`); `tests/lint_types.rs` checks that every lint-types case finds the
  same from a model as from the same jars given as `--classpath`.

## Two jobs, one baseline (`--imported-only`, `rules --lint-handoff`)

Plan and measurements: `docs/TWO-TIER-CI-PLAN.md`.

- **Partial reports.** If the deep job reads some modules' lint reports and not others, the entries
  of the missing modules are counted as gone. `--require-imports` catches a missing file, not a
  report that covers fewer modules than before; that would need lint to say which files it checked.
- **A report must be of the checkout being checked.** A finding is recognised by the line the
  report points at; a report of an older commit does not line up.
- **Lint's time.** The hand-off skips detectors, not lint's parsing and type analysis: the deep job
  is as slow as the APK job's lint step, less the skipped detectors (about half or more of a
  module's `lintDebug` on Element X).
- **An older lint.** The generated ids are lint 9.6's (AGP 9.6's lint), and a lint that lacks one
  reports `UnknownIssueId` for it (#189: six on AGP 9.3.2, `CompileTimeConstant`,
  `MissingExplicitUriGrant`, `StaticInitializerThreadConstraint`, `SynchronizeOnValueBasedClass`,
  `ThreadPriorityConfusion`, `TilePreviews`). The init script reads the AGP version each module
  applies and leaves out the ids its lint does not know (`TilePreviews` is disabled as
  `SquareAndRoundTilePreviews` before 9.5); `--lint-version`, or else the lowest AGP version the
  model records, leaves them out of `gradle-kts` and `ids` too. Which lint has which id is measured
  only from AGP 8.13 on (`SINCE` in `src/lint_handoff.rs`, `tools/lint/handoff-since.py`), so a
  lint older than 8.13, a static list made without a version, or a 9.6 pre-release before the one
  measured (alpha02) can still get `UnknownIssueId`. `--import-lint` does not drop those, as that
  would change what it reports for projects that do not use the hand-off; `UnknownIssueId` itself
  is never disabled, so a typo in the project's own lint options is still reported.
- **Not hooked by the init script, or not tried:** the Kotlin Multiplatform Android library plugin
  (lint runs every check there), AGP 7.x, `com.android.dynamic-feature`, `com.android.test`.
- **A lint baseline in the build** stays in effect under the hand-off (`lint.baseline = null` throws
  in AGP 9.6.0-alpha02); take it over with `baseline --import` and remove it.
- **Baselines from 0.3.0 and earlier** have no `@lint` / `@detekt` / `@ktlint` markers, so their
  imported entries are judged like any other until a run with the reports rewrites them
  (`baseline --import-lint ...`, or `baseline --imported-only` with the same flags).
- **What the hand-off gives up.** A check greenlight runs is skipped in lint everywhere, so lint's
  findings that greenlight misses for it (the misses this file lists, such as `Wakelock`'s flow,
  `WrongThread`, `ThreadConstraint`, the Compose runtime checks) are reported by neither job unless
  the id is kept with `--keep` or `--keep-typed`. The generator keeps the checks of Kotlin sources
  whole when the project has `.java` files lint checks and those of build scripts when a module
  has a Groovy `build.gradle`, as greenlight reads neither, and always keeps the checks ported from
  lint's `GradleScanner` (`check_dsl_property_assignment`, `check_method_call`), which greenlight
  hands only a part of what lint hands the original, and `Aligned16KB` and
  `GlobalOptionInConsumerRules`, whose findings are mostly in libraries no file of the project names;
  it cannot keep only the Java files' share. A `.java` file counts only in a module's source directories (the model's `src-dir`
  records, else `<module>/src/`) and outside `exclude`; a module the model has no Java or Kotlin
  `src-dir` for (a KMP module) is looked through whole under its `src/`, so Java in a source set
  that no variant compiles still keeps the checks.
- **A `package-info.java` the generator does not count.** The typed lint checks leave a package
  that a project `package-info.java` annotates unknown, so greenlight reports no call into it
  (`CheckResult` on a method there, which lint 9.3.2 reports with the package annotated
  `@Deprecated` or `@RequiresApi`). They look for those files in the whole tree, `exclude`d paths
  and directories outside every source set included, which is more than lint reads. When such a
  file is one the generator does not count as Java (excluded, or outside the source
  directories), it keeps the checks of Kotlin sources that need types with lint, as greenlight
  would miss those calls; one such file anywhere keeps them for the whole project.
- **Flavored and JVM modules.** `lintDebug` does not run in a module with product flavors
  (`lint<Flavor>Debug`) or in a `com.android.lint` JVM module (`lint`); the deep job must name
  those tasks, and `--require-imports` does not notice a module that wrote no report.
- **`greenlight init`** does not print the hand-off command when it finds lint set up.

## Ported detectors (`greenlight::api::lint`)

- **Member calls with no classpath.** A `Detector`'s `visit_method_call` is called only for a call
  greenlight's resolver resolves (`cx.resolve(n)` in `src/api/lint.rs`). A member call on a class
  of the sources (`Toolbox().Text("x")`, `Kit.Button("x")`, `toolbox.Text("x")`,
  `holder.toolbox.Text("x")`, `Toolbox.Button("x")` on the companion) resolves to the member, as a
  library class's does (#207; lint-tests case `testMaterialMemberCalls`). Where the extensions of
  that name cannot all be told (no classpath, so not the default imports; an import greenlight
  cannot resolve; a receiver around the call it cannot type) it resolves only when a member
  certainly applies, since the compiler then takes the member over every extension: a public
  member function, not generic, without a `vararg`, not `@Deprecated` with `HIDDEN` in its
  arguments, on a receiver known not to be null (or called with `?.`), each argument of a known
  type that is a subtype of the parameter's, each lambda of the parameter's arity with no
  parameter type written. Anything less is still not resolved, and the detector is not called:
  an argument whose type greenlight cannot tell (with no classpath, a value declared as
  `val s: String`), an `internal`, `private` or `protected` member, a generic one, one with a
  `vararg`, a lambda with a declared parameter type (`toolbox.Text { s: String -> }`; lint takes
  the member only when that type fits). Lint resolves some of these to the member (an `internal`
  one, as `Text$app`; a generic or `vararg` one that fits; a typed lambda that fits); those are
  misses (probe: `tests/ported_rules.rs`,
  `member_calls_that_do_not_surely_apply_stay_unresolved`). A member called without a receiver
  (inside its class, in `with(toolbox) { … }`) is resolved with a classpath only.
- **A call written with its package in full** (`androidx.compose.material3.Text("x")`) is resolved
  with a classpath only: without one, the first name (`androidx`) could be a declaration of the
  default imports, which greenlight cannot see.

## Code to consolidate

Not wrong, but copied: three private Compose helper modules; `uast_visits` vs `uast_times`
(about ten rules should move to the latter); the resolution helpers in hardware_id.rs;
`handler::Hierarchy`; FolderConfiguration in three files; string literal helpers in
bidirectional_text.rs and string_auth_leak.rs; `value_type` in android.rs is not
`ResourceType.fromXmlTag`; WrongCommentType keeps a private KDoc lexer on purpose (lint lexes
KDoc code spans differently from detekt; 7 in 30,000 random comments still differ).

## lint's options (`src/lintopts.rs`)

Measured against `./gradlew lintDebug` (AGP 9.6.0-alpha02); fixtures in `tests/fixtures/lint/gradle_options`.

- Without a `.greenlight/model`, options set anywhere but the literal statements of a module's
  `lint { }` block in its `build.gradle.kts` are not seen: a convention plugin, `buildSrc`,
  `subprojects { }`, a Groovy script, a value from a variable (greenlight warns about the last).
  Running `greenlight model` exports effective AGP `android.lint { ... }` options per module (along
  with `vectorDrawables.useSupportLibrary` and module `detekt` configs/excludes) so convention
  plugins and Groovy scripts apply automatically without duplicating them under `[lint]`.
- A module that is not covered by `checkDependencies` is judged by its own options, as its own lint
  task does. A module covered by one (its `project(":x")` dependencies, transitively) is judged by
  its own options with that module's flags laid over them, as that module's task does; the module's
  own task would report the same files with the module's options only, which greenlight does not
  also report. Flags are `warningsAsErrors`, `abortOnError` and so on; whether `disable`, the
  severity lists and `lint.xml` of a covering module apply to the dependencies' files was only
  checked for `lint.xml`, `warningsAsErrors` and the baseline.
- `lintConfig` is read as a `lint.xml` after the module's own; where lint puts it relative to the
  `lint.xml` of the directories above is not known.
- The baseline matches on issue, file and message (preferring exact message and falling back to
  lint's `sameMessage`, then quote/whitespace normalization), and, for the baseline of a module
  that checks its dependencies, a dependency's file by its path in that module (measured:
  `modules-check-dependencies-baseline`). With several modules checking one module, only the
  first one's baseline is read for its files. Entries that match nothing (lint's
  `LintBaselineFixed`) are not reported.
- `checkOnly` was checked with severity lists only; with a `lint.xml` severity it is untested.
- A script of another project that takes issues back out of a module's `checkOnly`
  (`subprojects { afterEvaluate { … checkOnly.clear() } }` in the root script) is not seen in full: a literal
  `checkOnly += "X"` of the module's own `lint { }` still counts, with a model too, so `X` is reported where lint
  leaves it out.
- A finding a check reports with its own severity (`Incident.overrideSeverity`) and no option
  naming the issue keeps it; whether lint lets `lint.xml` override it was not measured.
- `<option>` elements under `<issue>` in `lint.xml` are parsed and resolved across the `lint.xml` / `lintConfig` inheritance chain (`#120`, `src/lintopts.rs` and `src/config.rs`); individual lint checks read options via `LintOptions`/`Effective::option` on demand.
- **Wave 5–6 deferrals (`#120`, `#121`, `#123`–`#125`):** `InvalidPackage` and `TrulyRandom` remain in `src/rules/inventory.rs` `NOT_PORTED` so greenlight never over-reports (`UnsafeCast` was ported in Batch 3, and Layer-7 `Deprecation` later as its certain subset: see its section above). All 42 newly ported `#41`–`#44` detekt type rules matched `detekt 2.0.0-alpha.7` with `0` extra and `0` missed findings across their 42 new fixtures and config-variant tests.
