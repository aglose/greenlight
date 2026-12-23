# Plan: convert custom detekt rules to Rust, and switch from detekt in one command

Status: **proposed** (2026-12-23), written against `origin/main` at `5d72907e` (v0.6.1). None of it
is implemented, except the two faults marked fixed in section 8. Its main bets were tested with
prototypes in scratch copies of `63c162a3`. Section 9 says what they covered.

Words used below: **measured** means it was run for this plan; **read** means it was taken from the
code; **inferred** means neither.

Terms:

- **Source mode**: what greenlight already does with `[detekt] rule-sources`. It runs a detekt rule
  from its Kotlin source, with no JVM (`docs/RULESRC.md`). It **accepts** a rule when it supports
  everything the rule's code can reach.
- **Stops**: an accepted rule meets something at run time that source mode cannot reproduce. All its
  findings are dropped, and `check` warns once.
- **Converted rule**: Rust that `greenlight convert` wrote from the Kotlin. **Hand-finished**: one
  whose gaps a person or a coding agent filled.
- **Port**: any Rust or rule-pack rule with the same rule set and id as a detekt rule. It runs in
  that rule's place.

**In short**

- Converting a detekt rule to readable Rust works. A prototype generator turned 167 of the 170 rules
  it was tuned on into complete Rust. Of 67 accepted rules it was not tuned on, it completed 28, and
  refused the rest instead of getting them wrong. 25 of the 28 are detekt's own, 7 of them counted
  for both detekt versions. Only 3 come from third-party rule sets.
- What limits a new consumer comes before that: the rules source mode accepts. It is 52% of the
  corpus source mode was built with. Of 199 published third-party rules it accepts 34, and only 5 of
  those run without stopping today. A few gaps cause most of this.
- So on day one a consumer runs what greenlight can from the Kotlin, and `switch` sets detekt up to
  run the rest. Converting to Rust is a second command.

## 1. Goal

Two commands:

- `greenlight switch` moves a repository from detekt to greenlight: configuration, baselines, custom
  rules, published rule sets, and whatever still has to run in detekt.
- `greenlight convert` turns a custom detekt rule into a Rust rule and proves that it reports the
  same findings.

Neither may lose a finding without saying so, and neither may add one.

Not in this plan: `.java` files, parsing Groovy build scripts (Gradle answers for those through
`greenlight model`), carrying over a rule's autocorrect, and any call from greenlight to a network
or AI service.

## 2. What the consumer types

The output below is the target. v0.6.1 has neither command.

### Switch

```
$ greenlight switch            # shows the table and the diff, writes nothing
$ greenlight switch --write

Custom and published rules
  AcmeRules  NoBlockingSleep       tools/detekt-rules         greenlight, from the Kotlin source
  AcmeRules  NoForbiddenImport     tools/detekt-rules         greenlight, from the Kotlin source
  AcmeRules  NoTestPrefixFunction  tools/detekt-rules         off in detekt.yml
  AcmeRules  RouteFormat           tools/detekt-rules         detekt: MatchResult.groupValues, RouteFormat.kt:14
  V2Rules    OffsetReport          com.example:v2-rules:1.4   greenlight, from the published sources
  Compose    30 rules              io.nlopez...:0.6.10        greenlight, built in
Baselines    15 entries read, 13 held, 2 kept for RouteFormat
Written      greenlight.toml, greenlight-baseline.txt, config/greenlight/detekt-rest.init.gradle.kts
Next         1 rule stays in detekt. Add the two CI steps below, or port it:
               greenlight convert RouteFormat
```

Rules that greenlight can run work at once, with no Rust toolchain and no build. How many that is
depends on the project (section 4).

### Convert

```
$ greenlight convert                                    # every custom rule of the project
$ greenlight convert path/to/NoForbiddenImport.kt       # one rule

NoForbiddenImport     converted   greenlight-rules/src/acme_rules/no_forbidden_import.rs
                      same as the Kotlin: 41 findings in 2,310 files, 9 of 9 unit test cases
NoBlockingSleep       converted   same as the Kotlin: 2 findings, both under @Suppress; 4 of 4 cases
RouteFormat           needs you   1 hole at route_format.rs:22. It stays in detekt until you fill it and
                                  greenlight convert --check AcmeRules:RouteFormat --with-detekt
                                  passes, or you accept it on its own tests with --accept
```

A rule file on its own works too. With nothing to compare on, `convert` writes the Rust, says so,
and asks for a project (`--project DIR`).

This is the prototype's own output for one rule:

```kotlin
class NoForbiddenImport(config: Config) : Rule(config, "This import is forbidden.") {
    private val forbidden: List<String> by config(listOf("android.util.Log"))

    override fun visitImportDirective(importDirective: KtImportDirective) {
        super.visitImportDirective(importDirective)
        val path = importDirective.importedFqName?.asString() ?: return
        if (forbidden.any { path == it || path.startsWith("$it.") }) {
            report(Finding(Entity.from(importDirective), "Do not import $path."))
        }
    }
}
```

```rust
pub struct NoForbiddenImport {
    forbidden: Vec<String>,
}

impl NoForbiddenImport {
    pub fn new(config: &Config) -> Self {
        NoForbiddenImport { forbidden: config.value("forbidden", vec!["android.util.Log"].strings()) }
    }
}

impl DetektRule for NoForbiddenImport {
    fn visit_import_directive(&mut self, cx: &mut Cx, import_directive: KtImportDirective) {
        self.super_visit_import_directive(cx, import_directive);
        let Some(path) = import_directive.imported_fq_name().map(|it| it.as_string()) else {
            return;
        };
        if self.forbidden.any(|it| path == it || path.starts_with(&format!("{it}."))) {
            cx.report(Finding::new(Entity::from(import_directive), format!("Do not import {path}.")));
        }
    }
}
```

### After the first hand-finished rule

That rule exists only in Rust, so from then on the repository needs its own greenlight (D6).
`--accept` says so and prints the change: `./greenlightw check` replaces the greenlight step in CI.
It downloads the team's binary, or builds it when there is none yet.

### Finish

`greenlight convert --retire tools/detekt-rules` makes the Rust the only source. It refuses while
any rule of the module still needs the Kotlin, then lists the Gradle lines, the Kotlin module and
the `detekt-baseline.xml` files that can be deleted. It deletes nothing itself.

## 3. Decisions

**D1. Source mode first, Rust second.** `switch` puts every rule greenlight can run from Kotlin to
work at once. `convert` is a separate step, and the reference that proves it is source mode.

This makes the switch seamless: it needs no toolchain, build or library. It also means a team can
stop there, because the Rust reports the same findings. The reasons to convert are owning the rules
without Kotlin, Gradle and detekt's API, and finishing the rules source mode refuses. Speed is a
weak reason. Seven hand-written rules in the chosen form used 13 to 41% less CPU than source mode,
but the largest generated module was no faster. Source mode is not free: five simple rules took a
2,026-file check from 37 to 770 ms of CPU (measured).

`docs/V030-PLAN.md` section 6.1 rejected generating Rust. It was judged to cover 2 of 12 sample
rules, and it needed a toolchain, a library per platform and static types for Kotlin. Greenlight's
resolver can be extended to supply the types. The rest still holds for a rule that exists only in
Rust, which now needs a binary per platform. Every other rule avoids it by running from source.

**D2. The Rust is typed code over a PSI-shaped API, `greenlight::api::psi`.** Three forms were built
(measured):

| Form | Same findings as the Kotlin | Readable | CPU saved against source mode |
|---|---|---|---|
| Calls into the interpreter's runtime | Yes: 144 rules, 0 differences | No: 3.5 to 6 times the Kotlin's length | 0 to 4% |
| Idiomatic Rust on `greenlight::api::detekt` | No: 4 of 5 rules passed their fixture, then differed on a large input, one with 7,935 extra findings | Yes | 69 to 75% |
| **Typed Rust on `greenlight::api::psi` (chosen)** | Yes: 192 of 195 generated rules with two fixes to source mode, 180 without. In the other cases source mode stops | Yes, about 1.6 times the Kotlin's length | 13 to 41% (hand-written rules only) |

The likely reasons `api::detekt` differs are that it has no `super` call or pruning, does not visit
an enum entry as a class, and runs on files with syntax errors (inferred from the findings that
differed). `api::psi` has detekt's own node classes, visitor methods and walk order, so a rule keeps
its shape.

**D3. A conversion is proved by comparing it with the Kotlin** over the consumer's whole project:
file, line, column, message, severity and stops. The comparison ignores the baseline, `@Suppress`,
excludes and `active: false`, because a project that enforces a rule has few open findings of it. It
needs no JVM. In the prototypes it caught faults that compiled, such as a dropped constructor
argument. It also missed three, found by reading the code, in rules that had not fired or that
source mode stops on. So `convert` reports how much was compared, and never just "identical". Where
there is a JDK, `--with-detekt` runs the consumer's own detekt through Gradle and compares with that
instead. A team leaving detekt still has both.

**D4. The generator refuses instead of guessing.** Where it cannot type or translate an expression
exactly, it leaves a marked hole with the Kotlin line and the reason. A rule with a hole never runs.

**D5. A rule greenlight cannot run gets a port kit, not a dead end.** `convert` writes the Rust it
could produce, the holes, the original Kotlin, the test cases mined from the rule's own unit tests,
and the command that accepts the result. A person or a coding agent fills the holes. Until then the
rule stays in detekt. Accepting it takes it out of the detekt run.

**D6. Converted rules run in the project's own greenlight binary.** `convert` writes one rule crate
per repository, which builds a complete greenlight with those rules in it. Rule crates already work
this way (`docs/CUSTOM-RULES.md`, section 2).

- A machine with the ordinary greenlight still works: it runs the Kotlin and reports the same
  findings. Nobody has to install anything until a rule exists only in Rust.
- Hand-finished and retired rules exist only in Rust. `convert` lists them under a new key,
  `[detekt] own-rules`, and a greenlight without them exits 2. All four releases tried refuse the
  key already, as they do any unknown key (measured).
- A rule is named `RuleSet:RuleId` there and in every command. A bare id works while it is unique.
  Two modules that give the same set and id stay in detekt.

A plugin behind a lock file was built too, and rejected. A greenlight upgrade or an edit anywhere in
the rule module turned the Rust off, and a hand-finished rule was then lost with exit 0. It also
needed a new interface version, and the static musl build cannot load plugins. What it does better
is size: 3.7 MB a library against 22 MB a binary, and everyone keeps the ordinary greenlight.

**D7. The Kotlin is the source of truth until `--retire`.** A committed file,
`greenlight-rules/proof.toml`, holds each rule's label (section 5), and the hashes of its Rust and
of the Kotlin files it reaches. `check` runs only the Rust listed there.

| Changed since the proof | What `check` does |
|---|---|
| The Kotlin, and source mode can run it | Says so and runs the Kotlin |
| The Kotlin, and source mode cannot run it | Exits 2 and names the rule |
| The Rust, by hand | Runs the Kotlin if source mode can, else exits 2, until `convert --check` passes |

`convert` never overwrites Rust that was edited by hand. It writes its new version beside it.

**D8. `switch` is a new command.** `init` promises to write only `greenlight.toml`. `switch` also
writes the baseline and the detekt hand-off, shows a diff by default, and merges into an existing
`greenlight.toml`, where `init --force` drops hand edits.

## 4. What converts

Measured on three samples:

| | Corpus: 46 public repositories | Published third-party rule sets | detekt's own rule modules |
|---|---|---|---|
| Rules | 326 (309 distinct) | 199 | 403 |
| Source mode accepts | 170 (52%) | 34 (17%), 31 of them in one library, Koin | 33 (8%) |
| Of those, run without stopping in v0.6.1 | 155 of the 167 checked | 5 | 30 |
| The generator completes, of those accepted | 167 | 3 | 25 |
| Same findings as the Kotlin, of those completed: source mode as shipped | 155 | 2 | 23 |
| The same, with two fixes to source mode | 164 | 3 | 25 |

The corpus flatters both source mode, whose supported members were chosen by how often the corpus
uses them, and the generator, which was tuned on it. Neither had been tried on the other two
samples. A consumer does not need detekt's own rules converted, since greenlight has them built in;
they are here as code nobody tuned for. How private in-house rules compare is unknown.

- **Acceptance is the bottleneck.** Of the 535 rules refused in the last two samples, 301 stop first
  at one missing member, function or hook, and 120 at a type. Three small gaps, written out by hand
  in two rule sets, took 48 of their 56 rules from refused to accepted. 47 of those converted, and
  all 47 equal real detekt.
- **Source mode stops on 28 of Koin's 31 accepted rules**, from one fault (package 0). None of the
  31 converts either, because they share a helper class that the generator cannot translate yet.
- **What the generator completes matches the Kotlin.** All 28 compiled, fired and matched. On
  greenlight's own 94 fixture rules, which are written to be hard, 53 came out complete, 51 of those
  compiled, and 50 fired and matched.
- **Matching the Kotlin is not always matching detekt.** Two of the 28 print a wrong message in rare
  cases, because source mode drops backticks from an import path.

**Raising acceptance.** On the corpus, each step was tried in a scratch copy. The rows still have to
be written and proved against detekt's jars, and some may not be provable.

| Step | Corpus rules, cumulative | Basis |
|---|---|---|
| Today | 170 (52%) | Measured |
| Resolve the receiver of `val x = C(...)` and `by lazy { C(...) }` | 180 | Measured (5 distinct rules) |
| 40 more supported members, the first 22 of which give 24 rules | 217 (67%) | Measured |
| Comments, whitespace and KDoc; nested visitors; regex groups, `try`, `value::class.simpleName` | 239 (73%) | Measured |
| Inner classes, spread arguments, provider shapes | about 248 (76%) | Inferred |
| detekt 2.x rules that need types, by widening the supported Analysis API | about 268 (82%) | Inferred |

On the published sets, five gaps are the first blocker of 155 refused rules: `Config.ACTIVE_KEY`
(56), class delegation (48), `config(default) { ... }` for detekt 1.x (33), `hasCommentInside` (10)
and `valueOrNull` (8). Two more show up behind the first: `hasInterpolation`, and `issue` read in an
abstract base class. Closing these seven and the Koin fault should let about 80 of the 137
third-party rules that are not compose-rules run (inferred). `docs/CONVERT-PLAN-DATA.md` lists the
members, options and rule sets behind the numbers.

**Only as ported Rust** (corpus, inferred): about 40 more rules that need types, mostly for detekt
1.x, and 8 that read KDoc or files, use custom positions or autocorrect. The last 9 stay in detekt:
they need compiler diagnostics, control-flow graphs or constant evaluation, or write files.

A rule that runs but does not convert keeps running from its Kotlin. A rule that does neither stays
in detekt until someone finishes it (D5).

## 5. How a conversion is proved

`convert` prints one label per rule, with the counts behind it.

| Label | What it takes | Used |
|---|---|---|
| Verified against detekt | A detekt report made without a baseline, with at least one finding of the rule: 0 missed, 0 extra | Yes |
| Same as the Kotlin | Identical to source mode on the project and on every mined test case, with at least one finding | Yes |
| Never fired | Identical, but nothing made the rule report | Only with `--accept RULE` |
| Passes its tests | Hand-finished: every mined case passes, one of them with a finding, and each baseline entry and `@Suppress` site holds or is explained | Only with `--accept RULE` |
| Typed | The rule needs types: it runs from its Kotlin, and is not converted until package B7 | No |
| Differs, stopped or has holes | | No |

Beside the label, `convert` lists the lines of the Kotlin that no input reached. A case that
stopped, did not load, or sits in a skipped file never counts as proof.

**Mined tests.** A prototype read 2,671 of the 3,161 `lint(...)` calls (84.5%) in 25 public rule
modules' tests without running them. Of these, 697 belong to rules source mode runs, and 661 of
those passed. They cannot be the only proof: the suites of 105 rules caught 62% of the faults seeded
into the rules, and 39% of changed name strings (measured). For that reason a hand-finished rule
needs a detekt report or an explicit `--accept`.

**What source mode cannot prove.** The converted rule and the interpreter read the same tree, so a
fault in that tree shows in neither. Only detekt's own report catches it. `switch` asks for one, and
prints the command that makes it, because the report CI already writes leaves baselined findings
out.

## 6. The project's own binary

```
greenlight-rules/
  Cargo.toml                 greenlight by git tag, pinned to the version that wrote it
  proof.toml                 each rule's label and hashes
  src/main.rs                registers the rules
  src/<module>/*.rs          one file per Kotlin file, with shared helpers once
  src/<module>/config.yml    the module's bundled detekt configuration, if it has one
  tests/cases/               the mined test cases
```

This route was run on the sample project of section 7 with three hand-written rules in the
generator's shape, one hand-finished rule and one left in Kotlin. The only difference from v0.6.1
was three added findings, all from the hand-finished rule that v0.6.1 cannot run (measured).

- **In greenlight** it took about 125 lines on top of `api::psi`, without tests: comparing the
  hashes, `own-rules`, a panic hook and a `--version` suffix. The first two rows of D7 held in every
  case tried. Working out which Kotlin files a rule reaches is still to be built.
- **Editing.** With a debug build, a rule edit takes about a second from save to result. The first
  build takes 80 to 90 s.
- **Release builds** take 224 s, then 0.7 s after an edit, if the crate turns link-time optimization
  off. With greenlight's own profile an edit costs 210 s. The binary is 22 MB, 10 MB compressed.
- **It must unwind.** With greenlight's own `panic = "abort"`, a rule that throws ends the run
  instead of stopping that rule.
- **Alpine** should work. A static build gave the same findings in an empty chroot, at about 1.5
  times the run time.
- **Distribution.** `convert` writes a release workflow and a small `greenlightw` script that
  fetches the binary matching the checkout, or builds it if the Rust was edited. That is one build
  per platform the team uses. The GitHub Action and `install.sh` can already fetch a binary from
  another repository. The Linux build has to run in the image `release.yml` uses: one made on a
  current Ubuntu needs glibc 2.39.
- **Upgrades.** A greenlight release changes nothing until the team moves the version in
  `Cargo.toml`. It also gets no fixes until then.

If no rule is hand-finished or retired, publishing the binary is optional.

## 7. How `switch` works

On a sample project (four modules, seven custom rules, one published rule) the move took about 17
steps today. Five of them were outside greenlight and five needed a decision. The parts that exist
work well: 12 of 15 detekt baseline entries matched, the other 3 belonged to rules that do not run,
and all six rules that could be compared agreed with real detekt. `switch` joins those parts and
fills these gaps:

1. **Find every custom rule.** `init` sees only `detektPlugins(project(...))`. Catalog aliases,
   coordinates, jars and included builds are dropped without a word. `switch` reads them from the
   Kotlin DSL or from `greenlight model`, which today records projects and versioned coordinates and
   has to learn the rest. For Groovy scripts without a model, it says that it cannot tell.
2. **Read published rules** from their sources jar. All 11 published artifacts that could be checked
   have one on Maven Central. Gradle fetches it with the consumer's own repositories and
   credentials. A rule set without sources, or whose jar does not say which provider to load, stays
   in detekt.
3. **Take over the configuration.** For detekt 1.23.8 that includes 16 rules whose options were
   renamed, 29 that moved to another set and 14 whose id is gone. Renamed options are ignored
   without a warning today.
4. **Take over the baselines**, and keep the entries of rules that do not run yet.
5. **Check what detekt checked.** Leave out modules that do not apply the detekt plugin, and set
   `[lint] enabled = false` when neither the build nor CI runs Android lint.
6. **Hand the rest to detekt**, with a Gradle init script that runs only the leftover rules over the
   same modules, and `greenlight check --require-imports`, so that a missing report fails. The
   leftovers are the rules source mode refuses and those that stop when `switch` runs them on the
   project.
7. **Keep that list true.** `switch` lists the leftovers in `rule-sources-off` and sets
   `require-rule-sources = true`. A rule that later stops, is refused after an edit, or is turned on
   without being supported then exits 2 instead of running in neither tool. Running `switch` again
   updates the list.
8. **Prove it** with `greenlight switch --detekt-report FILE`.
9. **Print the end of the journey**: the CI change, and what can be deleted when no rule is left.

## 8. Work packages

Track A gets consumers off detekt. Track B converts. Each can ship without the other, and both need
package 0. Every package ends with a gate that can fail.

**0. Fix what is wrong today.** Separate changes, reproduced on v0.6.1 unless marked:

| Fault | Effect | Where |
|---|---|---|
| A port ignores the detekt baseline entries of the rule it replaces | Old findings fail the build | `src/baseline_import.rs:654` |
| A baseline entry kept for a rule left in detekt does not hold a finding reported at an offset inside its element | Old findings fail the build | `src/baseline_import.rs` |
| A plugin rule loses the aliases and default excludes it declares | Extra findings | `src/plugin.rs:866` |
| In the files of a `[[detekt.sets]]` set, a port reports next to the source rule it replaces, and a rule crate's untyped rules report twice | Extra findings | `src/config.rs:573`, `src/engine.rs` |
| Typed plugin rules go silent everywhere once a set takes a Kotlin file, and a rule crate's go silent in the set's files | Lost findings, no warning | `src/engine.rs:1177` |
| A rule that panics hangs the run when greenlight is built to unwind, cargo's default for a rule crate (measured on the prototype) | The run never ends | `src/engine.rs`, the work queue |
| The hand-off command says `--input .`, so detekt also checks the rule module's own tests | A clean tree fails | `src/rulesrc/handoff.rs:82`, `docs/CUSTOM-RULES.md:489` |
| `rules --sources` says `runs` for a typed rule while types are off | Looks covered, is not | `src/rulesrc/mod.rs` |
| `parity` prints "100.00%" and exits 0 when no rule was on to compare, and `--custom` leaves out a rule that shares a built-in id | False proof | `src/cli.rs:2041`, `:2160` |
| Source rules for detekt 2.x skip files with `val [a, b]`; the parser rejects explicit backing fields | Lost findings, reported as syntax errors | `src/rulesrc/psi/build.rs`, `src/kotlin/parser.rs` |
| Source mode drops the backticks of an import path (`importPath.pathStr`) | Wrong message | `src/rulesrc/psi/names.rs:311` |
| `KtFileAnnotationList.annotationEntries`, `KtDestructuringDeclaration.entries`, `KtNullableType.typeArgumentsAsTypes`, `Char + String` and a companion's `operator fun invoke` (Koin) stop accepted rules | Lost findings, with a warning | `src/rulesrc/` |
| The docs print `greenlight = "0.x"`, a name nobody has registered on crates.io | Anyone can take it | `docs/CUSTOM-RULES.md:258` |

Fixed since: `check` skipped every folder named `build`, also a package such as
`com.example.build`, without a word. It now reads such a package in a source set's Kotlin or Java
directory (`src/<set>/kotlin/`), and says so when a path named on its command line is in build output.

*Gate:* each has a test that fails before the fix. The two rows about sets have to land together:
with only the second one fixed, a lost finding becomes a duplicate.

**Track A: switch**

- **A1. `greenlight switch` for in-repository rules.** Section 7 without published rules. The
  hand-off to detekt is part of it, because most new consumers will need it. *Gate:* three
  checked-in samples: Kotlin DSL with detekt 2; Groovy with 1.23.8 and a plugin from a Maven
  repository; three rule modules, two of them with the same rule id, a convention plugin and a
  second detekt configuration. On each, the printed CI steps run as written and their merged
  findings equal those of detekt alone. A clean tree exits 0. A new violation of a leftover rule
  fails, and so does each way in item 7 for a rule to drop out.
- **A2. detekt 1.x configuration.** Item 3 of section 7, and a warning for every option that is not
  read. Until it is done, `switch --write` refuses a configuration that sets such an option. *Gate:*
  a generated 1.23.8 configuration passes `switch --write`. For each of the 16 renamed option sets a
  fixture with a non-default value gives real detekt 1.23.8's findings exactly. Each moved rule
  takes its settings, and each rule that is gone is named, and handed to detekt if it is on.
- **A3. Published rules**, from a sources jar. *Gate:* three published rule sets run, each exact
  against detekt.
- **A4. Acceptance.** First the seven gaps of section 4, then its table, plus two known gaps:
  `.orEmpty()` on null, and 1.x files with a byte order mark, which are valid Kotlin but which the
  note calls syntax errors. (Fixed since: 1.x files whose KDoc has a Markdown link were skipped too,
  370 of the 373 skipped in section 9's published sources.) *Gate per row:* the proof
  `docs/RULESRC.md` already asks for. *Gate for the package:* before the work starts, pick a second
  list of rule sets, measure it once and use it for nothing else. The share that source mode accepts
  and runs without stopping has at least doubled at the end.

**Track B: convert**

- **B1. `greenlight::api::psi`.** Node classes, visitors and argument-free members, generated from
  the tables in `src/rulesrc/psi` plus the types in detekt's jars, and Kotlin's standard library,
  one function per proved row, calling the interpreter's own code. The prototype wrote about 2,200
  lines of this by hand. *Gate:* the visit log equals the Kotlin compiler's in both detekt
  generations, and the interpreter's existing conformance cases give the same results through the
  Rust API.
- **B2. The generator.** It takes types from greenlight's resolver, extended for this use only, and
  uses its nullability to choose a shape, never as proof. The prototype is about 9,500 lines,
  written fast, and has to be rewritten rather than merged. Next come a project's own helper
  classes, which stop Koin, and a mutable top-level collection, which came out without a hole and
  did not compile. Converted code also needs the interpreter's limit on nested calls: one corpus rule
  recurses without end on `val a = scope.async { use(a) }`. Source mode stops that rule with a
  warning, and the converted one aborts the whole run (measured). *Gate:* at least 160 of the 170
  corpus rules, and 75% of the accepted rules in A4's second list, convert completely.
  Every one compiles, fires, and equals real detekt.
- **B3. One file as input.** Source mode wants a module, so a lone `.kt` file is a case of its own:
  climb to the enclosing module, or else make up a provider (`--rule-set ID`), and name any class
  the file refers to that was not given. *Gate:* the example of section 2, alone in an empty
  directory, converts and says that nothing was compared. With `--project` it is proved and reports.
- **B4. Proof.** The test miner, the comparison, `--with-detekt`, the labels and `proof.toml`, as
  `convert --check`. *Gate:* seed faults into converted corpus rules, and publish per kind of fault
  the share that keeps "Same as the Kotlin". Set the limit before the work starts, and explain every
  survivor.
- **B5. The own binary.** The files each rule reaches, D7's checks, `own-rules`, the crate, the
  workflow and `greenlightw`, and what the Action and `install.sh` need for a team's own tags and
  private releases. *Gate:* in a sample repository, CI and a clean Mac, Linux and Alpine machine all
  run the converted rules. The pull request that accepts the first hand-finished rule passes before
  any release exists. No row of D7, and no greenlight without the rules, exits 0 with a rule
  missing.
- **B6. The port kit, `--accept` and `--retire`.** *Gate:* three refused corpus rules, finished from
  the kit alone, are exact against detekt. A module whose rules are on only in its bundled
  configuration gives the same findings after `--retire` and after its Kotlin is deleted.
- **B7. Type queries in `api::psi`**, one for each that source mode has. *Gate:* the typed corpus
  rules that source mode runs convert and equal real detekt, with a complete `greenlight model`.

**Order.** Package 0; then A1 with A2; then A3, A4 and B1 side by side; then B2 to B7 in turn. After
A2 a new consumer has the one-command switch. A4 decides how much track B is worth, since a rule
source mode does not accept needs a hand to convert. B4 can start on hand-written rules.

**Done when** a CI job takes a sample project through `switch --write`, `convert`, an edit to a
Kotlin rule, an edit to a Rust rule, a greenlight upgrade and `--retire`, and the findings equal
real detekt's at every step.

## 9. What the evidence covers

- **Corpus rules against real detekt**, all 167 that converted:

  | Code | Rules | detekt | Rust, all matching | Extra | Missed |
  |---|---:|---:|---:|---:|---:|
  | Published sources of eleven projects: 6,975 files, 1.8 million lines | 167 | 41,475 | 39,543 | 0 | 1,932 |
  | Eight whole repositories with their tests: about 23,800 files | 133 | 374,157 | 366,206 | 0 | 7,951 |
  | Fixtures and snippets that source mode reads | 133 | 203,370 | 203,370 | 0 | 0 |
  | Fixtures and snippets, some of which it skips | 34 | 11,483 | 11,235 | 0 | 248 |

  All misses but six are in files that source mode skips; those six are in `.github`, which
  greenlight does not walk. In the published sources that was 373 files for detekt 1.x, 370 of them
  for a Markdown link in a doc comment (fixed since, see A4), and 3 for 2.x. The third row leaves
  such files out, so it can't show a miss.
- **How much each rule was tested varies.** Every rule fired at least once, and 108 of the 167 on real
  project code. For 64 the match rests on fewer than ten findings, and some fired only on files
  written for this test.
- **How detekt was run:** from its command line, every rule on, default options, no type resolution,
  and version 1.23.8 or 2.0.0-alpha.7 whatever the project uses. The published sources had every
  `@Suppress` removed. In the eight repositories, folders named `build` were renamed (skipped then,
  fixed since), and template files that crash detekt 2 were left out. One slow module of 37 rules
  ran on ten of the eleven projects and three of the eight repositories.
- **Unseen rules against real detekt:** of the 28, 22 match on their findings. Two print a wrong
  message, and two have 3 extra findings because the test renamed their rule set, which broke a
  `@Suppress`. The last, counted for both detekt versions, was compared only with greenlight's own
  port. One of the 28 turned out to be a copy of a corpus rule.
- **Eight projects' own rules on their own code**, with default options: detekt reports 385
  findings for RevenueCat, 9 for the Anthropic Java SDK and 1 for LiveKit. The Rust gives 361, 9 and
  0, and nothing extra. The 25 misses are in skipped files. The other five have no findings, which
  proves little: two of those rules look for an annotation that the published code never uses.
- **Two fixes to source mode** were made in the copy used for comparison: the static type of a null
  `.orEmpty()`, and `Char + String`. The comparison with real detekt does not depend on them.
- **Inputs were adapted.** detekt's own providers extend an internal class that source mode does not
  know, so they were rewritten to the public one, and one published jar got the services file it
  lacked. For real detekt, five corpus rules got a generated provider, because their own needs files
  that do not compile against detekt 2.0.0-alpha.7. Two 1.x modules needed the newer Kotlin compiler
  that comes with that version.
- **Not built:** the Gradle init script of the hand-off, and generated rules in the own-binary
  setup.
- **Not run:** a whole switch in a real repository with its own `detekt.yml`, baseline and Gradle
  build, converted rules with other than their default options, macOS, arm64, Alpine itself, a GitHub
  release or Action run, a private repository, a real `./gradlew detekt` (Maven Central answered
  429), 232 fixture checks that need types (same cause), and any private rule set.
- **Timings** are from one four-core Linux machine shared with other builds.

The prototypes are on the branch `claude/convert-prototypes`, which is not meant to be merged. Its
`prototypes/convert/README.md` says how to run them; the scripts that ran real detekt are not there.
The lists they produced are in
`docs/CONVERT-PLAN-DATA.md`.

## 10. Risks

- **Many rules stay in detekt at first.** For a consumer whose rules look like the published ones,
  most do. The switch is only as smooth as the hand-off in A1.
- **A green switch that checks less.** An ignored plugin, option or report ends in exit 0 today.
  Every package has to list what does not run; none may drop it.
- **Slow rules stay slow.** One corpus module of 37 rules takes about 50 s in Rust on 2,482 files,
  using four cores. Real detekt takes 55 to 60 s on one thread and about 32 s with `--parallel`, with
  a third to a half of the CPU time (measured). The rules look up every import's name for each call,
  and source mode works that name out anew each time.
- **Partial conversion and shared state.** If two rules share a changeable object and only one is
  converted, source mode stops the other with a warning (measured). `convert` has to convert or
  refuse such rules together.
- **Hand-edited Rust drifts from Kotlin's meaning.** `len`, `trim` and `find` on Rust strings differ
  from Kotlin's and still compile. `api::psi` offers Kotlin's versions, and `--check` catches the
  difference until the Kotlin is retired.
- **A large public API.** After `--retire`, consumers own code written against `api::psi`, so it can
  only grow within a major version.
- **detekt 2 is still in alpha** and moves its API. Each release needs the walk and member checks
  again.
- **A team with its own binary now ships a tool**, with a release workflow and a token for private
  repositories. That is why D6 asks for it only when a rule exists only in Rust.

## 11. Questions for the maintainer

Work can start on the assumed answers.

1. **Is source mode acceptable as the first stop, with Rust as the second command?** Assumed yes. If
   the Rust must be there from the first command, every consumer needs a build before anything
   works.
2. **May a project with a hand-finished or retired rule require its own binary?** Assumed yes. The
   ordinary greenlight then refuses to run there.
3. **Should a rule that never fires stay on its Kotlin until someone passes `--accept`?** Assumed
   yes.
4. **May `switch` copy a published rule set's sources jar into the consumer's repository?** Assumed
   yes, with its licence, so that CI stays offline. The alternative is Gradle's cache.
5. **In a repository with several detekt configurations (`[[detekt.sets]]`), do ports follow
   greenlight or detekt?** Today custom rules run once, over every file, while detekt runs its
   plugins in every configuration. Assumed: a port behaves as the rule it replaces.
6. **Who registers `greenlight` on crates.io?** The plan uses a git tag, so only the name is at
   stake.
