# Porting a detekt rule that needs types

detekt runs about a hundred of its rules only with full analysis (`RequiresAnalysisApi`): they ask
the compiler what a name refers to or what type an expression has. `tools/types/type-rules.txt`
lists them for detekt 2.0.0-alpha.7. greenlight answers the same questions with its own resolver
(`src/sem/`) over the sources and the libraries on the classpath (`src/classpath/`). This page is
how such a rule is ported. Read `docs/PORTING.md` first for the tree and the rule interface.

## The one rule

**A ported rule never reports what detekt does not.** The resolver's answers have three values:
yes, no, and unknown (with a reason). A rule acts on yes and no, and on unknown it stays silent.
A finding detekt makes and greenlight does not is a miss, which is allowed and counted; a finding
greenlight makes and detekt does not fails a build for nothing, and is a bug.

In practice, for a rule of the shape "report the declaration no reference uses":

- a reference that certainly means something else does not count;
- a reference that means the declaration counts;
- a reference that cannot be resolved counts too, so the declaration is not reported.

And for a rule of the shape "report the call that resolves to X": report only when the call is
known to resolve to X.

Where detekt itself gives up on something it cannot resolve and reports anyway (VarCouldBeVal
reports a `var` whose only assignments it could not resolve), greenlight cannot know which those
are, and does not report.

## Procedure

1. **Read the rule's source and its spec** in detekt (`detekt-rules-*/src/main` and `src/test`).
   Port what the code does, in the order it does it: several rules depend on the order a visitor
   meets elements (VarCouldBeVal's escape map is one).

2. **Make the fixture from detekt's own test cases**:

   ```sh
   tools/types/mkfixture.py VarCouldBeVal style \
       <detekt>/detekt-rules-style/src/test/kotlin/dev/detekt/rules/style/VarCouldBeValSpec.kt \
       tests/fixtures/types/VarCouldBeVal
   ```

   Each code block of the spec becomes `CaseNN.kt` in a package of its own, unless it declares
   its own `package` line, which is kept: check that no two cases then share a package
   (IgnoredReturnValue's spec has eight in `package foo`, whose redeclared classes made the
   oracle report a case its spec says is clean), and give each its own. Then put the rule's
   options and its `aliases` from detekt's default configuration into the fixture's `config.yml`:
   detekt takes aliases from the configuration, and without them `@Suppress("unused")`
   suppresses nothing in the oracle while it does in greenlight.

3. **Get the real tool's answer**, with full analysis:

   ```sh
   DETEKT_CLI=detekt-cli-2.0.0-alpha.7-all.jar JAVA_HOME=<a JDK> \
       tools/types/oracle.sh tests/fixtures/types/VarCouldBeVal \
       tests/fixtures/types/VarCouldBeVal/config.yml stdlib.txt \
       tests/fixtures/types/VarCouldBeVal/expected.xml
   ```

   `stdlib.txt` names kotlin-stdlib's jar. Compiler errors in the log are expected where a test
   case is wrong on purpose.

   Keep the baseline it writes for the same input too, as the fixture's `baseline.xml` (the same
   command with `--create-baseline --baseline baseline.xml` in place of `--report`): it is how
   detekt names each finding, which the report does not say. `Entity.from(nameIdentifier)` and
   `Entity.atName(declaration)` are at the same line and column and are named differently, so a
   port that matches `expected.xml` can still fail to take over a real baseline.
   `type_fixture_findings_are_named_as_detekt_names_them` (`tests/baseline_import.rs`) imports
   it and fails when a finding is left that it does not hold.

4. **Write the rule** in `src/rules/detekt/<rule>.rs` as a rule of the second pass
   (`wants_sem_file` and `sem_file`, or `sem_kinds` and `sem_node`), and add its `pub mod` line and
   its line in the list to `src/rules/detekt/mod.rs`. `unused_parameter.rs` is the smallest example;
   `unused_private_property.rs` has `Cand::classify`, which says whether a reference means a
   given property and is shared by the rules that need that.

5. **Compare**:

   ```sh
   greenlight parity tests/fixtures/types/VarCouldBeVal --only VarCouldBeVal \
       --detekt-config tests/fixtures/types/VarCouldBeVal/config.yml \
       --detekt-report tests/fixtures/types/VarCouldBeVal/expected.xml \
       --classpath std.txt --examples
   ```

   `std.txt` names kotlin-stdlib's jar and the JDK's `java.base.jmod`. Extras must be zero. A
   miss that needs something the resolver does not do yet is written down: `missed.txt` in the
   fixture holds how many are allowed, and the test fails when there are more.
   `GREENLIGHT_TEST_CLASSPATH=std.txt cargo test` runs every type fixture three ways (reading the
   libraries, keeping what was read, and from what was kept).

6. **Add your own cases for every reading you are not sure of**, and run the oracle again. The
   real tool decides, not the reading. Cases that were added this way and were wrong before the
   oracle said so: a companion object's private property is visible in its class; a
   constructor's argument name (`Foo(size = 3)`) is not a use of the property; a parameter of a
   function type with a receiver is called as `receiver.block()`; `Entity.from(declaration)`
   starts at the declaration's KDoc.

7. **Run both on real projects.** The test cases are not enough: every rule so far that passed
   all of detekt's cases still had an over-report on a real project. Run the oracle on a
   project with its real classpath (`tools/types/mkconfig.py` writes a configuration with every
   type rule on, each with its default options and aliases; `tools/types/counts.py` counts the
   findings per rule), run `greenlight check --only <rule>` with the same configuration and
   classpath, and compare. Every extra is looked at until it is explained and fixed.

## What the oracle gets wrong

- **A multiplatform project analysed as one source set** sees a class once per target and
  cannot resolve it. Its findings in `*.ios.kt`, `*.desktop.kt` and the like are then artefacts.
  Analyse per target, or leave those files out of the comparison.
- **Generated code** (KSP, kapt, view binding) is not there without a build: detekt reports
  compiler errors and its rules see unresolved names. greenlight says unknown for the same
  names, so this mostly shows as misses, not extras.

## What the resolver does not do yet

Each is a reason for unknown, and so for misses: types inferred from a call's arguments or from
a lambda's result where the resolver does not follow them; the visibility of one
module's declarations from another; a symbol table per target of a multiplatform project.

A call `r.f(…)` whose extensions named `f` cannot all be told (no classpath, an unknown import,
an unknown receiver around it) is unknown, except where a member of `r`'s type certainly
applies: the compiler takes such a member over every extension (`Sem::a_member_surely_applies`
in `src/sem/solve.rs` says what "certainly" is). Where both are known, a member and an extension
that both fit are still left to `narrow`, as before.

## Flow typing

`Sem::type_of` gives a name its declared type. A rule that needs what the compiler knows at a
place asks the flow (`src/sem/flow.rs`):

- `cx.flow_type(e)`: the type of an expression where it stands, smart casts applied, and
  whether it can be `null` (`Nn::NotNull`, `Nullable`, `Platform`, `Unknown`). `Nullable` is
  what detekt's `isMarkedNullable` says; `NotNull` is where the compiler warns about `?.`, `!!`
  and `?:`.
- `cx.reach(n)`: whether a statement is reached (`Reach::Alive`, `Dead`, `Maybe`), as the
  compiler reports `UNREACHABLE_CODE`.
- `flow::compiler_suppressed(f, n, "NAME")`: whether `@Suppress` takes a warning of the
  compiler away at a node. A rule that reports the compiler's warnings must ask: detekt sees
  none there.

The walk of a body happens once, the first time a rule asks about it. Unknown and `Maybe` mean
what they mean everywhere: say nothing. What the flow does not know yet: a value the compiler
knows to be `null` and then reads (a smart cast to `Nothing`), `crossinline` and `noinline`
lambdas, what a loop leaves known in code that is never reached, and the stability of a
property declared once per target.
`greenlight check --stats` prints how many names, calls and types were known and why the rest
were not; `GREENLIGHT_TRACE=<path suffix>:<line>` prints how each name on a line was resolved.
