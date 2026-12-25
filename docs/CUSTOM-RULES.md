# Writing your own rules

greenlight runs detekt's rules, Android lint's checks and compose-rules out of the box. A project's own
rules come in three forms, from the simplest to the most powerful, and a fourth for rules that
already exist as detekt rules in the repository ([section 4](#detekt-rules-in-the-repository-detekt-rule-sources):
greenlight reads their Kotlin source and runs the ones it can match exactly). All of them are rules like the
built-in ones: they run in the same single pass over each file, are suppressed the same way
(`@Suppress("Id")`, `tools:ignore="Id"`), share the one baseline, and report in the same formats.

**Before replacing a CI check**, run `greenlight rules --sources` and compare the listed rules with your expected plugin inventory. Set `require-rule-sources = true` under `[detekt]` to fail when an active source rule cannot run. This does not verify discovery of missing plugins. Keep the original checks for uncovered rules.

Rules you already ship as detekt plugin jars or lint check jars don't have to be ported first:
they can keep running in detekt and lint, with their reports fed to greenlight
([section 4](#4-rules-you-already-have-as-jars)). Porting them is a translation: greenlight has a
rule API shaped like lint's `Detector` and detekt's `Rule`, with type queries, and `greenlight
parity --custom` compares a port with the original's report
([section 5](#5-porting-a-lint-detector-or-a-detekt-rule)).

| | Rule pack (YAML) | Rust rule crate | Plugin (shared library) |
| --- | --- | --- | --- |
| Like | detekt's configurable rules, Konsist tests | detekt / lint rules compiled into the tool | detekt plugins, lint `lint.jar`s |
| Written in | Kotlin code patterns + conditions | Rust, the API the built-in rules use | Rust, the same API |
| Change takes effect | next run, no build | rebuild the `greenlight` binary | rebuild the plugin, not greenlight |
| Can see | one file at a time | everything: tree, tokens, comments, XML, project facts | one file at a time |
| Cost per run | patterns are tried only on nodes of the pattern's own kind | same as built-in rules | one extra parse of the files the plugin asks for |

## 1. Rule packs

A rule pack is a YAML file. Point greenlight at it in `greenlight.toml` (`rules = ["greenlight/rules.yml"]`) or
with `--rules FILE` on the command line. `greenlight test-rules FILE` runs the examples every rule
carries.

```yaml
pack: ElementXRules        # the rule set: `@Suppress("ElementXRules")` silences the whole pack
version: 1.0.0
rules:
  - id: RunCatchingNotAllowed
    message: Use `runCatchingExceptions` or `tryOrNull` instead of `runCatching`.
    severity: error          # error | warning (default) | info
    any: ["runCatching($$$)", "mapCatching($$$)"]
    tests:
      match: ["fun f() { runCatching { x() } }"]
      no-match: ["fun f() { runCatchingExceptions { x() } }"]

  - id: ByPreferencesDataStoreNotAllowed
    message: Use `PreferenceDataStoreFactory.create(name)` instead of `by preferencesDataStore(...)`.
    kind: [PropertyDelegate]
    regex: "^by preferencesDataStore"
    excludes: ["**/DefaultPreferencesDataStoreFactory.kt"]
```

These two rules are Element X's own detekt plugin (`tests/detekt-rules`), rewritten. On a fixture
of hits and near misses they report exactly what detekt with the compiled plugin reports
(`tests/fixtures/custom/element-x`).

### Kotlin rules: patterns

A pattern is Kotlin with holes. `$NAME` is any one node (an expression, a name, a type, a statement,
an argument); `$$$NAME` is any run of siblings (arguments, parameters, statements, members);
`$_` and `$$$` are holes without a name. A name used twice must match the same text both times.

| Pattern | Matches |
| --- | --- |
| `runCatching($$$)` | every call of `runCatching`, whatever its arguments, type arguments or trailing lambda |
| `$X.mapCatching($$$)` | the same, on a receiver (`$X` is the receiver) |
| `$X == null` | comparisons with `null` (on the right) |
| `$X == $X` | comparing something with itself |
| `@Composable fun $F($$$)` | composable functions, any modifiers, parameters, return type and body |
| `@Composable fun $F($$$) { $$$ }` | the same, with a block body only |
| `LaunchedEffect(Unit) { $$$ }` | a `LaunchedEffect` keyed on `Unit` |
| `val $V = mutableStateOf($$$)` | properties initialised with `mutableStateOf` |
| `try { $$$ } catch ($E: $T) { }` | empty catch blocks |
| `val $A = $_` then a new line, then `use($A)` | the two statements in a row |

The pattern is parsed by greenlight's own Kotlin parser and means what the same text means in a file.
It is matched node by node and token by token, ignoring layout and comments. A declaration in a
pattern matches leniently: what it leaves out (modifiers, annotations, a return type, a body) may
be anything, and the modifiers it lists must be among the target's. Everything else matches
exactly.

One limit: where a declaration pattern lists no modifier or annotation (`fun $F($$$)`, `class $C`,
`val $V = $_`) and the declaration has one, the hole for its name binds the modifier list
(`private`, `@Deprecated("x")`) instead. A `where`, `report` or message on that hole then goes
wrong. To select declarations by name, use `kind:` with `name:` (below).

Instead of a pattern, a rule may select nodes by kind: `kind: [PropertyDelegate]`, with `regex:`
(found anywhere in the node's text), `name:` (a regex the whole of a declaration's name must match)
and `annotated: [Composable]`.
The node kinds are the names of `K` in `src/kotlin/syntax.rs` (`Fun`, `Class`, `Call`,
`DotQualified`, `Property`, …); `greenlight dump File.kt` prints a file's tree with them.

### Conditions

| Key | Meaning |
| --- | --- |
| `where:` | per hole: `X: "[a-z].*"` (a regex its whole text must match), or `X: { regex, not-regex, kind: [..], refers-to: "fq.Name", matches: <condition> }` |
| `inside:` / `not-inside:` | an enclosing node (any ancestor) does / does not satisfy a condition |
| `has:` / `not-has:` | a node inside the match does / does not satisfy a condition |
| `not:` | the matched node must not also satisfy this (or any of this list) |
| `report: X` | report at hole `X` instead of at the start of the match |
| `files:` / `excludes:` | globs on the file path, on top of the project's own |
| `active: false` | off unless turned on (`--only`, or a pack override) |

A condition is a pattern (a string), a list of conditions (any of them), or a map whose keys must
all hold: `pattern`, `any`, `kind`, `annotated`, `name`, `regex`, `not`.

`refers-to: android.util.Log` checks what a name stands for, going by the file's imports and
package (syntax-only, zero classpath needed): `Log` imported from `android.util`, or written as
`android.util.Log`, refers to it; `Log` imported from elsewhere does not.

#### Typed predicates (optional, second pass)

When a YAML rule needs real type resolution (subtypes, resolved call targets, resolved annotations,
or Compose scope), add any of these predicates at the rule level or under `where: $HOLE:`:

| Key | Where | Meaning |
| --- | --- | --- |
| `subtype-of: ["fq.Base"]` | `where: $X:` | Resolved type of `$X` equals or extends/implements any listed FQN |
| `type-is: ["fq.Type"]` | `where: $X:` | Resolved type of `$X` equals any listed FQN |
| `resolves-to: ["fq.fn"]` | rule or `where: $X:` | Call resolves to any listed qualified function/method/constructor |
| `receiver-subtype: ["fq.Base"]` | rule | Receiver of the matched call is a subtype of any listed FQN |
| `extends: ["fq.Base"]` | rule | Matched `Class` / `ObjectDeclaration` is a subtype of any listed FQN |
| `annotated-with: ["fq.Ann"]` | rule or `where: $X:` | Declaration carries any listed resolved annotation FQN |
| `in-composable: true\|false` | rule | Matched node is (or is not) inside a `@Composable` scope |

Rules without typed predicates stay syntax-only and incur zero type-resolution overhead. Rules with
typed predicates run in the second pass (and stay silent on `Unknown`, never over-reporting).

A name a condition or `report` uses must be a hole of every pattern of the rule; otherwise loading
the pack fails, rather than the rule silently never firing.

### Messages

`$NAME` in a message is replaced by the text the hole matched, whitespace folded and long text
shortened. XML rules have `$ELEMENT`, `$ATTRIBUTE`, `$VALUE` and `$MISSING`.

### XML rules

```yaml
  - id: NoHardcodedTextColor
    language: xml
    folders: [layout]              # manifest, layout, values, drawable, menu, xml, navigation, …
    element: "*"                   # or a tag name
    attribute: android:textColor   # report at this attribute when present …
    value: "^#"                    # … and its value matches
    message: Use a color resource instead of `$VALUE`.
  - id: ImageNeedsDescription
    language: xml
    folders: [layout]
    element: ImageView
    missing: [android:contentDescription, android:importantForAccessibility]
    message: "`$ELEMENT` has none of: $MISSING."
```

### Recipes for common shapes

Three shapes that many in-house rules have. The pack below passes `greenlight test-rules`; change
the names and keep an example of each hit and near miss. Write a multi-line example as one
double-quoted string with `\n`: a `- |` block in a list is not read, and the rules after it are
dropped.

```yaml
pack: TeamRules
version: 1.0.0
rules:
  # A forbidden call on a class: `Log.d(...)`, imported or written in full.
  - id: NoAndroidLog
    message: Use `Timber` instead of `Log.$METHOD`.
    severity: error
    pattern: "$LOG.$METHOD($$$)"
    where:
      LOG: { refers-to: android.util.Log }
      METHOD: "v|d|i|w|e|wtf"
    tests:
      match:
        - "import android.util.Log\nfun f() { Log.d(\"tag\", \"message\") }"
        - "fun f() { android.util.Log.e(\"tag\", \"message\", error) }"
      no-match:
        - "import com.example.Log\nfun f() { Log.d(\"tag\", \"message\") }"
        - "import android.util.Log\nfun f() { Log.isLoggable(\"tag\", 3) }"

  # A forbidden top-level function.
  - id: NoRunBlocking
    message: Make the caller `suspend` instead of using `runBlocking`.
    severity: error
    pattern: "$CALL($$$)"
    where:
      CALL: { refers-to: kotlinx.coroutines.runBlocking }
    excludes: ["**/src/test/**"]
    tests:
      match:
        - "import kotlinx.coroutines.runBlocking\nfun f() { runBlocking { load() } }"
        - "import kotlinx.coroutines.*\nfun f() { runBlocking<Int> { 1 } }"
      no-match:
        - "fun f() { runBlocking { load() } }"

  # A forbidden import: a package, with star and `as` imports.
  - id: NoGsonImport
    message: Use kotlinx.serialization, not Gson.
    severity: error
    kind: [ImportDirective]
    regex: '^import\s+com\.google\.gson\.'
    tests:
      match: ["import com.google.gson.Gson", "import com.google.gson.*", "import com.google.gson.Gson as Json"]
      no-match: ["import kotlinx.serialization.json.Json", "import com.google.gsonfire.GsonFireBuilder"]

  # An annotation required on some declarations: classes picked by name.
  - id: ViewModelNeedsHiltViewModel
    message: A ViewModel needs `@HiltViewModel`.
    severity: error
    kind: [Class]
    name: ".*ViewModel"
    not:
      - { annotated: [HiltViewModel] }
      - "abstract class $_"
      - "sealed class $_"
      - "enum class $_"
      - "annotation class $_"
      - "interface $_"
    tests:
      match:
        - "class HomeViewModel : ViewModel()"
        - "@Deprecated(\"old\") internal class HomeViewModel(val repo: Repo) : ViewModel()"
      no-match:
        - "@HiltViewModel class HomeViewModel @Inject constructor() : ViewModel()"
        - "abstract class BaseViewModel : ViewModel()"
        - "sealed class StateViewModel : ViewModel()"
        - "interface HasViewModel"
        - "class HomeViewModelTest"
```

What these cannot do:

- **Types.** "No `!!` on a platform type", "no `toString()` on a `ByteArray`" or "every subclass of
  `ViewModel`, direct or not" need the compiler. Matching by name, or by the supertype as written,
  is an approximation; where that is not good enough, leave the rule in detekt or lint (section 4).
- **A top-level function written in full.** `NoRunBlocking` goes by the file's imports, so
  `kotlinx.coroutines.runBlocking { }` in a file that does not import it is not reported. In a file
  that does, a method of the same name (`repo.runBlocking()`) is reported too.
- **Where the original reports.** A selector rule such as `ViewModelNeedsHiltViewModel` reports at
  the start of the declaration (its first annotation or modifier), not at its name, and its message
  cannot quote the name.

For a plain ban on imports, detekt's `ForbiddenImport`, which greenlight runs, needs no pack. A pack
rule that replaces one of your own should be compared with the original's report
(`greenlight parity . --rules FILE --detekt-report detekt.xml --only RuleId --examples`, or
`--lint-report`).

### Keeping packs up to date

A pack is a file in the repository, versioned with the code it checks: a change to a rule goes
through review like any other change, and takes effect on the next run, with no build. A pack
shared between repositories can live in its own repository (as a submodule, or fetched by CI at a
pinned tag); `version:` is shown by `greenlight rules`. A rule added to a pack with existing violations
goes into the baseline (`greenlight baseline`) like any new built-in rule.

## 2. Rust rule crates

For a rule that needs more than patterns (state across a class, arithmetic, several files), write
it as the built-in rules are written: implement `greenlight::rules::KtRule` (Kotlin) or
`greenlight::rules::LintCheck` (XML, Gradle, project-wide facts) in a crate that depends on `greenlight`,
and build a `greenlight` binary that includes it:

```rust
// src/main.rs of your crate
fn main() {
    std::process::exit(greenlight::cli::run_with(std::env::args().collect(), |registry| {
        registry.kt.push(Box::new(my_rules::NoGlobalScope::default()));
        registry.checks.push(Box::new(my_rules::LayoutNaming::default()));
    }));
}
```

The API, the tree, its mapping to the Kotlin compiler's PSI, and how to check a rule against the
original tool are in `docs/PORTING.md` and `docs/PORTING-LINT.md`; 300-odd built-in rules under
`src/rules/` are worked examples. Updating is a dependency bump (`greenlight = "0.x"`) and a rebuild.

A rule you are porting from a lint `Detector` or a detekt `Rule` is easier to write against the
layer shaped like them, `greenlight::api` (section 5): the same hooks by the same names, an
`Issue` / `RuleInfo` for the metadata, and type queries.

### What a rule crate may depend on

A rule crate or plugin should use only the documented surface of the `greenlight` crate (`cargo doc
--open` shows exactly that; the crate's front page lists it):

- `greenlight::cli::run` / `run_with`: the whole command line, with your rules added;
- `greenlight::api` (`api::detekt`, `api::lint`): the Detector- and Rule-shaped layer, which
  re-exports what its rules need (`KtFile`, `K`, `RuleConfig`, `psi`, `XmlFile`, `TOOLS_URI`, …);
- `greenlight::rules`: the rule interfaces (`KtRule`, `LintCheck`, `Registry`, `RuleMeta`, `Sink`),
  `rules::prelude` (everything a rule file needs, in one import) and `rules::psi`; except the
  second-pass hooks of `KtRule` and `LintCheck` (`sem_kinds`, `sem_node`, `wants_sem_file`,
  `sem_file`), whose contexts (`sem::Sem`, `rules::lint::types::Typed`) are the engine's own
  resolver: a rule crate whose rules need types writes them with `greenlight::api`, whose type
  queries are part of the surface (and which plugins can run, section 3);
- `greenlight::java`: `java.lang.Character`'s classifications, exactly (`is_letter`,
  `is_java_identifier_part`, …), for rules that must answer as the Java original does;
- `greenlight::kotlin` and `greenlight::xml`: the trees those rules read;
- `greenlight::plugin` and `greenlight::export_plugin!`: plugins (section 3).

Every other module (`engine`, `config`, `sem`, `report`, the built-in rules under `rules::detekt`,
`rules::lint`, `rules::ktlint`, …) is public only for greenlight's own binary and tests: hidden from
the docs, and not semver-stable.

## 3. Plugins

A plugin is a Rust rule crate built as a shared library that greenlight loads at start, as detekt
loads plugin jars and lint loads a library's `lint.jar`: the plugin can be rebuilt and shipped
without rebuilding greenlight. In the plugin crate (`crate-type = ["cdylib"]`, `greenlight` as a
dependency), write rules exactly as for a Rust rule crate and export them in one line:

```rust
greenlight::export_plugin!("my-rules", "1.0.0", |registry| {
    registry.kt.push(Box::new(NoGlobalScopeLaunch::default()));
});
```

Load it with `plugins = ["libs/libmy_rules.dylib"]` in `greenlight.toml` (or `--plugin PATH`): a
`.dylib` on macOS, `libmy_rules.so` on Linux, `my_rules.dll` on Windows, built for the same platform
as the greenlight that loads it. The static musl Linux builds cannot load plugins; the glibc ones
can. Its rules
read their options from the detekt-style configuration under their rule set and id, run in the
same pass as everything else, and are suppressed, baselined and reported like greenlight's own.
`examples/example_plugin.rs` is a complete plugin; `tests/plugin.rs` loads it.

The interface (`src/plugin.rs`, version 1) is deliberately small and owns no memory layout but
its own: greenlight gives the plugin a file (its path and bytes), the plugin runs its rules, and
calls back with each finding (rule, byte offset or line and column, message). A plugin built with
`export_plugin!` is also handed greenlight's own parse of each Kotlin file (`ParsedKtV1`: pointers to
its tokens, comments, line starts and node arrays, valid for the call) through `check_kt_parsed` and
`check_typed_parsed`, and copies them into its workspace instead of parsing the file again. That
layout is versioned by `TREE_ABI`. A plugin without those hooks, or one built for another
`TREE_ABI`, is handed the path and bytes alone, through `check` and `check_typed`, and parses the
file itself with its own copy of greenlight's parser, which costs one more parse of each Kotlin
file its rules run on, a few milliseconds on a large project. Either way a plugin built against
one greenlight keeps working with the next that speaks version 1; a plugin of another version is
refused rather than guessed at. Plugins work on macOS, Linux and Windows
(greenlight's glibc Linux releases are dynamically linked for this reason).

Version 1 has one optional extension, which `export_plugin!` exports and a greenlight that knows it
uses (`PluginExtV1` in `src/plugin.rs`; an older plugin without it runs as before):

- **Lint checks' XML hooks**: greenlight hands the plugin each resource file and manifest of the
  kinds its checks read, and the plugin runs their element, attribute and whole-file hooks.
- **The rules of `greenlight::api`** (section 5) run in greenlight's second pass, and their type
  queries ("does this call resolve to…", "is this class a subtype of…", "which annotation is
  this") are asked of greenlight, which resolves them against the whole project and its
  classpath, naming the node by its byte range. Nothing but strings crosses the boundary.
- **The dependency declarations of Kotlin build scripts** (`check_gradle_dependency`): a lint
  `GradleScanner` ported with `greenlight::api::lint` (section 5, `check_dsl_property_assignment`)
  is handed, one call each, the declarations greenlight's own analysis of each module's
  `build.gradle.kts` recognises, as a read-only record (`GradleDependencyV1`: the script's path,
  the configuration, the value as written, its notation, the blocks around, and three byte
  ranges). No tree crosses, and the plugin parses nothing.
- **The calls of the dependency blocks of those scripts** (`check_gradle_method_call`): a port of
  `GradleScanner.checkMethodCall` (section 5, `check_method_call`) is handed, one call each, the
  calls of `dependencies { }` blocks greenlight names as lint does, as a read-only record
  (`GradleMethodCallV1`: the script's path, the call's name, the blocks around, its named and
  unnamed arguments as written, and its byte range).
- A lint issue stays a lint issue: configured by `lint.xml`, suppressed by `@SuppressLint`, and
  matched as lint's in `greenlight baseline --import`.

A plugin's lint checks run their Kotlin syntax hooks (`kinds`, `node`, `kt_file`) as well, and
their project-wide hook (`wants_project`, `finish`; a `greenlight::api` detector's
`after_check_project`) once after every file (`finish_project`), with the facts their own hooks
recorded in any pass (`record_fact`), the project's file list and its minSdkVersion. That `finish`
sees only its own facts: not the facts greenlight's checks share (`p.core`: resources defined and
used, classes declared), the model, or lint options. What a plugin cannot run: a `KtRule`'s or
`LintCheck`'s own second-pass hooks (`sem_node`, `sem_file`: they need greenlight's resolver in
the plugin's memory; write such a rule with `greenlight::api` instead), and Gradle-script hooks
(`gradle_kinds`, `gradle_node`) other than the dependency declarations and calls above. A greenlight older than the extension runs only the plugin's syntax rules: the
others are listed but never report.

**Per-rule phases.** One plugin may bundle rules of every kind: XML, Kotlin syntax, typed, and
project-wide. `export_plugin!` tells greenlight, per rule, which phases serve it
(`PluginExtV1::issue_caps`, worked out from the hooks each rule and check has), and greenlight
enters a phase of the plugin only where a rule that phase serves is on: on in the run, and in
that file (its excludes and includes, per-module configuration, `--only`, `lint.xml`, a targeted
run's other files). So a plugin with only its XML rule on costs what a plugin of just that rule
does: no Kotlin file is handed to it, no second pass or library read is started for it, and no
project file list or fact is built (what greenlight itself reads for every run stays: the build
scripts' plugins while a lint rule is on, and the names of the project's `.java` files while a
plugin with a project hook is loaded). Likewise a plugin is handed no dependency declaration
unless a rule served by them (`CAP_GRADLE`) is on in that build script, and no call of a
dependency block unless a rule served by those (`CAP_GRADLE_CALLS`) is: no record is made and no
call is made otherwise, and a build script whose only rules on are such rules is not handed to
the plugin's Kotlin pass. A rule with a project-wide hook is served in every file by
each phase it records facts in, since its `finish` reads them from every file. All issues of one
lint check share the check's phases (any hook of the check may report any of them). The phases
are worked out when the plugin is loaded, before its rules are configured, so which hooks a rule or
check has (`kinds`, `wants_kt_file`, `portable`, `xml_kinds`, `wants_project`) must not depend on
its configuration. Nothing changes in what is found: a skipped call could only have reported rules
that are off there.
What `--no-types`, a module whose model is out of date (`stale-model = "hold"`), baselines and the
lint hand-off judge "needs types" is per rule too: a rule is typed when its phases include the
typed one (`CAP_TYPED`, and the plugin runs a typed hook). So with `--no-types` a plugin's XML,
syntax and project rules still run, and in a module whose model is out of date they report and
their baseline entries are judged, exactly as they would from plugins of their own; its typed
rules, and a project rule whose facts come from the typed pass (which carries `CAP_TYPED`), are
off or held there. A plugin without `issue_caps` (built before it) is typed as a whole when it
has a typed hook, as before. So a rule whose typed hook may report it, or record a fact for it,
must carry `CAP_TYPED`: the host judges "needs types" from that bit alone. As a defence against
a hand-written plugin that under-declares, the host drops what the typed pass reports for a rule
without `CAP_TYPED` (and the facts it records when no rule has both `CAP_TYPED` and
`CAP_PROJECT`), so an untyped rule cannot report from a pass that runs with types in a module whose
model is out of date.

### Compatibility rules (the plugin ABI)

What a greenlight (the host) and a plugin built against another `greenlight` crate can count on.
`export_plugin!` follows them for you; they matter when you ship a plugin to users of several
greenlight versions, or write the C interface by hand. `src/plugin.rs` (`cargo test --lib
plugin::`) checks each on plugins made in memory, and `tests/plugin.rs` on real shared libraries
built the ways `export_plugin!` never builds one (`examples/abi/`: another version, an older, a
newer and an empty extension, and per-rule phases written by hand).

1. **The interface version comes first, and is all that is read of another version.** A plugin
   exports `greenlight_plugin_v1`, which returns a struct whose first field is a `u32` interface
   version (`PluginV1::abi`, `greenlight::plugin::ABI`, now 1). The host calls that one function
   and reads that one field before it checks it. A plugin of any other version is refused before
   anything else of it is read or called (not its `configure`, not its `check`, not even
   `greenlight_plugin_v1_ext`), with an error that names both versions:

   ```
   greenlight: libs/libmy_rules.dylib: a plugin for greenlight plugin interface version 2, and this greenlight speaks version 1: rebuild the plugin against a greenlight crate that speaks version 1
   ```

   `greenlight check` exits with code 2, as for any bad configuration. A later interface version
   will keep exporting `greenlight_plugin_v1` with its own number first, so that older hosts refuse
   it the same way. A library without the symbol is "not a greenlight plugin".
2. **Within a version, `PluginV1` and `RuleInfoV1` never change.** Anything new goes into the
   extension, or into a new version.
3. **The extension (`greenlight_plugin_v1_ext`, `PluginExtV1`) only grows at the end, and says its
   own size.** `PluginExtV1::size` is where the struct ends as the plugin was built: the end of its
   last field (`offset_of` plus `size_of` of that field, `PluginExtV1::SIZE`), not
   `size_of::<PluginExtV1>()`. The two are the same for today's struct, but `size_of` counts
   trailing padding, and a field added later may be laid out inside it: a plugin that counted the
   padding would seem to have that field. The host reads a field only if `size` covers it all:
   - *An older plugin* (a smaller struct): the fields it has are read, and each it does not have
     takes the default that means "as a plugin without the extension":

     | Field | Default when the plugin's `size` does not cover it |
     | --- | --- |
     | `origins` | every rule custom (configured as a detekt plugin's) |
     | `syntactic` | 1: `PluginV1::check` is called |
     | `typed` | 0: `check_typed` is never called |
     | `xml_kinds` | 0: no XML file is handed over |
     | `check_typed`, `check_xml` | absent: their hooks are off, whatever `typed` and `xml_kinds` say |
     | `tree_abi` | absent: `check_kt_parsed` and `check_typed_parsed` are off (so is any value but `TREE_ABI`) |
     | `wants_project` | 0: `finish_project` is never called |
     | `check_kt_parsed`, `check_typed_parsed`, `check_xml_v2` | absent: `check`, `check_typed`, `check_xml` are called instead |
     | `finish_project` | absent: off, whatever `wants_project` says |
     | `issue_caps` | absent (as is a null pointer, or one not aligned for `IssueCapsV1`): every rule is served by every phase the plugin has, and a phase is entered wherever any of its rules is on |
     | `check_gradle_dependency` | absent: no dependency declaration is handed over (a null pointer too) |
     | `check_gradle_method_call` | absent: no call of a dependency block is handed over (a null pointer too) |

   - *A newer plugin* (a larger struct): the host reads the fields it knows and never looks past
     them; bits of `xml_kinds` for kinds of file it does not know are ignored too.
   - *Per-rule data* is an array of `rule_count` elements whose own layout never changes:
     `issue_caps` points at one `IssueCapsV1 { phases: u32, xml_kinds: u32 }` per rule, in the
     order of `PluginV1::rules`. `phases` has a bit per phase (`CAP_KOTLIN` 1 for `check_kt_parsed`
     / `check`, `CAP_TYPED` 2 for `check_typed_parsed` / `check_typed`, `CAP_PROJECT` 4 for
     `finish_project`, `CAP_GRADLE` 8 for `check_gradle_dependency`, `CAP_GRADLE_CALLS` 16 for
     `check_gradle_method_call`), `xml_kinds` a bit per kind
     of XML file as `xml_kinds` has. A rule's bits
     must name every phase whose hook may report it or record a fact that a project hook reporting
     it reads; greenlight then calls a hook only where a rule it serves is on, or is on in the run
     and has `CAP_PROJECT`, and passes the same `enabled` bytes as before. Bits the host does not
     know (a phase or a kind of file added later) are ignored, as is a bit for a phase the plugin as
     a whole does not run (its flag 0 or its hook null). A later phase is a new bit (and its hook a
     new field at the end of `PluginExtV1`); other per-rule data a later version needs is an array
     of its own. `CAP_GRADLE` was added so: its hook, `check_gradle_dependency`, is the field after
     `issue_caps`; then `CAP_GRADLE_CALLS`, whose hook `check_gradle_method_call` is the field
     after that. A plugin built before one never covers its field and is handed nothing by it; a
     host built before one never reads its field and ignores its bit.
   - *Records handed to a hook* keep their layout: `GradleDependencyV1` (strings as
     `PluginStrV1`, then the statement's, the configuration's and the value's byte ranges, then
     `kind`: 1 a catalog accessor, 2 a string coordinate; a plugin skips a kind it does not know)
     never changes; nor do `GradleMethodCallV1` (strings as `PluginStrV1`, then a pointer to
     `named_len` `GradleNamedArgumentV1 { name, value }` and one to `unnamed_len` `PluginStrV1`,
     either null when there are none, then the call's byte range) and `GradleNamedArgumentV1`.
     `const` assertions in `src/plugin.rs` hold every offset and size. A later need is a new
     record with a hook of its own.
4. **An extension that cannot be read is no extension.** A null pointer, a `size` too small to
   hold `size` and `rule_count` (0 included), or a `rule_count` other than
   `PluginV1::rule_count`: the plugin runs exactly as one that does not export the extension
   (custom rules, `check` called, nothing else). A null function pointer (`None` in
   `PluginExtV1`'s hooks, which are `Option<extern "C" fn …>`) turns its hook off, a null
   `origins` makes every rule custom, and a null (or misaligned) `issue_caps` serves every rule by
   every phase.

## 4. Rules you already have as jars

A large set of detekt rules (`detektPlugins(...)`) or lint checks (`lintChecks(...)`) takes time to
port. greenlight cannot load the jars, but it can take their findings: run detekt and lint for those
rules only, away from the pull-request path (on the main branch, nightly or in a merge queue), and
feed the reports to greenlight. All findings then share one baseline and one gate.

This keeps the JVM run. It moves it off the pull request, and with it the news of a violation: those
rules are checked where that job runs, not by greenlight's pull-request check.

### detekt rule sets

With the CLI, at the detekt version your rules are built against:

```bash
java -jar detekt-cli-VERSION-all.jar --input . --base-path "$PWD" \
  --disable-default-rulesets --plugins team-rules.jar \
  --config config/detekt/detekt.yml \
  --report checkstyle:build/reports/detekt-custom.xml \
  --fail-on-severity never
```

- A plugin rule runs only if it is turned on, by the jar's own `config/config.yml` or by `--config`.
  Otherwise the report is empty and nothing says why.
- Rules that need type resolution (`RequiresAnalysisApi`; `@RequiresTypeResolution` in 1.x) do not
  run like this. Add `--analysis-mode full --classpath …`, or use the Gradle tasks with type
  resolution.
- detekt 1.x calls the report `xml` and has no `--fail-on-severity`: don't let its exit status stop
  the job.

With the Gradle plugin, switch on a property that only that job passes (`-PcustomRulesOnly`):

```kotlin
if (providers.gradleProperty("customRulesOnly").isPresent) {
    detekt {
        disableDefaultRuleSets = true   // the `detektPlugins` rules stay
        ignoreFailures = true
    }
}
```

Keep the checkstyle (XML) report on, and use no detekt baseline for this run (the plugin picks up
`detekt-baseline.xml` by default: move it away).

### detekt rules in the repository: `[detekt] rule-sources`

The fourth form. When the rules are a module of the repository
(`detektPlugins(project(":tests:detekt-rules"))`), greenlight reads them from their Kotlin source and
runs the ones it can match exactly, with no build and no JVM. Editing a rule takes effect on the
next run. Of the 325 rules of a corpus of 46 repositories, 170 run (measured,
`tools/rulesrc/CORPUS-PARTITION.md`); the rest are named with their first blocker and left to
detekt. How it works is `docs/RULESRC.md`.

To adopt it:

1. `greenlight init` writes `rule-sources` when it finds the module in a script or convention
   plugin; otherwise add the line below by hand (or pass `--rule-sources DIR` for one run).
2. `greenlight rules --sources` shows, for each rule, whether it runs, is off, or is not run and why.
3. `greenlight check` runs the rules that run. For each one that is on and does not, it warns once
   (and with `require-rule-sources = true` it exits 2 instead).
4. For those, `greenlight rules --sources --not-running --format detekt-yml` writes the detekt
   run that covers exactly them (the "Hand-off" item below), and greenlight imports its
   report, so the gate still sees one baseline.

```toml
[detekt]
rule-sources = ["tests/detekt-rules"]   # Gradle module directories or source roots, from the root
require-rule-sources = false            # true: exit 2 if an active source rule does not run
rule-sources-off = []                   # rule ids to keep out of greenlight
```

`greenlight init` writes `rule-sources` when a module script or a convention plugin adds a project
to `detektPlugins` (in any of the forms `project(":x")`, `project(path = ":x")`,
`project(mapOf("path" to ":x"))`, `projects.x.y`). `--rule-sources DIR` adds one for a run.

greenlight runs the rules it can match exactly, in-process, over every file detekt would check
(the main run and each `[[detekt.sets]]` run), and reports each finding with detekt's file, line,
column, message, severity and baseline signature. A rule it cannot match exactly is not run, and
says why:

- `greenlight rules --sources` lists every rule the modules register: rule set, id, detekt API
  generation (1.x or 2.x), and its status under the project's detekt configuration: `runs`,
  `off: …`, or `not run: <the first construct that keeps it from running> at file:line:col`
  (with the call path from the rule when it is in a helper). `--json` gives the same as objects,
  with each rule's options and their defaults.
- A 2.x rule that implements `RequiresAnalysisApi` runs when the Analysis API it uses is the
  subset greenlight models: `analyze(element) { … }`, `returnType` of a declaration (a
  `KtDeclaration` too, as in a `KaSession` helper taking one),
  `KaType.isBooleanType` / `isStringType` / `isIntType` / `isUnitType` / `isMarkedNullable` /
  `isClassType(ClassId)`, `KtParameter.symbol` and its `name`, `resolveToSymbol()` of a name
  expression's `mainReference`, `resolveToCall()?.successfulVariableAccessCall()?.symbol` of a name
  expression (each compared with `==` to a parameter's `symbol`: the same declaration, never just
  the same name), a call's `resolveToCall()?.singleFunctionCallOrNull()` with its
  `argumentMapping` / `valueArgumentMapping` (each argument to its parameter's `name` and `symbol`,
  so a rule can tell forwarding to the same-named parameter from passing to another overload's),
  its `symbol` and `valueParameters`, and `ClassId(FqName, Name)`, `ClassId.topLevel`, `ClassId.fromString`,
  `FqName(…)`, `Name.identifier(…)` (`docs/RULESRC.md` section 18). Such a rule is gated like
  detekt's own typed rules (`[detekt] type-resolution`). Where it asks for a type or a declaration
  greenlight cannot tell for certain (inferred, a platform type, a name that does not resolve with
  the classpath given, a name that resolves to a property, a library declaration or `it`, a
  type's name given to `resolveToCall()`, a call through Java or an implicit `invoke`, an
  overload greenlight cannot pick, a call that does not compile), it
  reports nothing for that declaration, or for the whole file when the rule keeps
  state from one visit to the next (a `var`, a mutable collection), and `check` prints a note: it
  never guesses, so it can miss findings detekt reports, never add one. A rule that also reaches
  code that throws by design (`throw`, `!!`, `check`, `require`, `error`, an index) stops there
  instead (no finding, one warning): the code greenlight would skip may throw in detekt, which then
  fails the run.
- A rule is not run when it needs type resolution beyond that subset (any other Analysis API
  member, `symbol` of anything but a `KtParameter` or a variable access, a call info's function
  call (`singleFunctionCallOrNull()`, `argumentMapping`), `bindingContext`,
  `@RequiresTypeResolution` in 1.x; `rules --sources` names the construct, such as
  `KaSession.expressionType`, `KaSession.symbol` or `KaCallInfo.singleFunctionCallOrNull(…)`),
  navigates comments or whitespace, autocorrects
  or changes the PSI, keeps state shared across files, does I/O, reflection or concurrency,
  uses a Kotlin construct outside the verified subset (`try`/`catch`, an anonymous function, an
  inner class, a spread argument, ...), or calls a library member greenlight has not proven
  against the compiler and detekt (`unknown-member:Regex()`). `greenlight rules
  --source-subset` lists what is proven.
- A rule that meets something at run time it cannot reproduce (an exception the JVM would
  throw, a budget) loses all its findings for the run, and `check` warns once. A file with
  syntax errors is not given to source rules, and `check` notes once how many such files there
  were and the first of them (detekt may report there; `--quiet` leaves the note out).
- The ids are read as detekt reads them: in 2.x the class name, `override val ruleName`, or the
  provider's `mapOf(RuleName("X") to …)` key; in 1.x the first argument of `Issue(…)`
  (`javaClass.simpleName`, a string, a constant, or what a subclass passes a base class) or
  `override val ruleId`. A value that is not a constant in the source is shown as not read
  (`?ClassName`), never guessed; such a rule counts as possibly on.
- A rule is on as detekt decides for a plugin's rule (measured on 1.23.8, 2.0.0-alpha.5 and
  alpha.7, `tools/rulesrc/PROBE-FINDINGS.md`): only if a configuration in effect says
  `active: true`. The module's own `src/main/resources/config/config.yml` counts with
  `build-upon-default-config = true` or with no detekt configuration, not otherwise.
- `greenlight check` warns once for each rule that is on and is not run, and for a rule the
  configuration turns on that no provider registers. With `require-rule-sources = true` it exits
  2 instead. A rule in `rule-sources-off` is neither warned about nor fails the run (detekt still
  runs it if it is on).
- Hand-off: `greenlight rules --sources --not-running --format detekt-yml` writes the detekt configuration
  for exactly the rules that are not run (each with the settings in effect for it), with the
  command line and the `[import]` lines that bring the report back. Run detekt with it as in
  "detekt rule sets" above; greenlight then gates on those findings with its own.

A rule pack, plugin or rule crate rule of the same rule set and id (a port) runs in the source
rule's place: `rules --sources` shows it as running, and it is not handed off.

### lint check jars

Lint runs the checks of `lintChecks` and `lintPublish` jars and of libraries' `lint.jar`s with its
own. greenlight does not know the ids of your own jars, so leave them to lint and skip only what
greenlight runs itself:

```bash
greenlight rules --lint-handoff --output greenlight-lint.init.gradle
./gradlew lintDebug -I greenlight-lint.init.gradle
```

The init script disables, in every Android module, the issues `greenlight check` runs under the
project's configuration, and sets `abortOnError = false`. Lint keeps its own defaults and the
project's `lint.xml` for the rest: your jars' checks, and the checks greenlight has not ported. The
module writes `build/reports/lint-results-debug.xml`; leave `xmlReport` and `absolutePaths` on, as
they are by default. `lintDebug` does not run in a module with product flavors (it has
`lint<Flavor>Debug`, which writes `lint-results-<flavor>Debug.xml`) or in a `com.android.lint` JVM
module (it has `lint`, which writes `lint-results.xml`): name those tasks too. "One baseline, one gate" below reads the reports back. The whole recipe, with
what the generator leaves with lint and why, is under "Two jobs, one baseline".

To run only your own checks instead (a nightly job that should do nothing else), list their ids (as
in `lint-baseline.xml`'s `id=`, not the detectors' class names) in each module's
`android { lint { } }`:

```kotlin
lint {
    if (providers.gradleProperty("customRulesOnly").isPresent) {
        checkOnly += listOf("MyIssueId", "MyOtherIssueId")
        abortOnError = false
        // no baseline here
    } else {
        baseline = file("lint-baseline.xml")
    }
}
```

`./gradlew lintDebug -PcustomRulesOnly` writes the same report. A project that lint's command line
can read (no Gradle build files) can use
`lint --lint-rule-jars team-lint.jar --check MyIssueId,MyOtherIssueId --xml lint-custom.xml .` instead.

### One baseline, one gate

In the same job, on the same checkout, hand greenlight the reports:

```bash
greenlight check . \
  --import-detekt build/reports/detekt-custom.xml \
  --import-lint app/build/reports/lint-results-debug.xml
```

`[import]` in `greenlight.toml` does the same on every run:

```toml
[import]
detekt = ["build/reports/detekt-custom.xml"]
lint = ["app/build/reports/lint-results-debug.xml"]
```

Name every report (one per module, say). The flags take globs (`--import-lint
'**/build/reports/lint-results*.xml'`, expanded from the current directory); the table does not,
so that a local run does not pick up an old report under `build/`. A report that does not exist is
skipped without a word, unless `--require-imports` (or `required = true` under `[import]`) is set:
then a missing file, or a flag's glob that matches nothing, is an error (exit 2). The same finding in
two reports (a module named twice, the report of an app that checks its dependencies and the
library's own) counts once. With the flags, only the job that passes them reads reports; with the
table, so does a local run that finds an old report under `build/`.

- **Ids, places and messages are the report's.** Custom ids need no declaring. greenlight's settings
  (`include`, `[lint] disable`, `lint.xml`, `--only`) do not filter imported findings; set the rules
  up in detekt and lint. Anything else in a report, such as lint's own `LintError`, is imported too.
- **Only errors fail the check.** A new imported finding the report calls a warning is printed but
  does not fail `greenlight check`. Custom lint checks are often warnings: raise the ones that should
  block (`<issue id="MyIssueId" severity="error" />` in `lint.xml`).
- **The report must be of the files being checked.** A finding is recognised by the text of the line
  the report points at. With a report from an older commit, lines have moved: baselined findings come
  back as new, in the wrong places. So don't hand a nightly run's reports to a pull-request check.
  Its paths must also lie under the checked root (absolute, or relative to it, as `--base-path`
  makes them); a report made in a checkout at another path does not match.
- **Move the old baselines over once.** greenlight does not read `lint-baseline.xml` or
  `detekt-baseline.xml` as baselines (`greenlight baseline --import` takes their entries over, for the
  rules greenlight runs and the findings of its own; see the README), and a tool run with its baseline
  on leaves those findings out of the report. Run the JVM step above without them, then
  `greenlight baseline . --baseline greenlight-baseline.txt` with the same reports. Don't list an old
  baseline under `[import]`: its entries would count as current findings after they are fixed.
- **Without the reports**, as in the fast job below, the baseline's imported entries are held: the
  baseline marks each one with the tool whose report it came from (`GuardedBy @lint 1033cc4f`), and
  a run that read no report of that tool neither matches them nor counts them as "no longer found"
  (`--strict` passes). `greenlight baseline`, `--prune` and `--update` keep them as they are. A
  baseline written before greenlight marked them (0.3.0 and earlier) has no marks: write it once
  with the reports to add them (`greenlight baseline --import-lint ...`, or `--imported-only` with
  the same flags, which marks an unmarked entry an imported finding matches and none of
  greenlight's own does).

When you later port one of these rules, keep its id (its baseline entries still match where the port
reports the same lines) and take it out of the JVM run.

### Two jobs, one baseline

A project can split its checks across two CI jobs that share `greenlight-baseline.txt`. Nothing here
is required: a project that runs only the fast job, or one job with `[import]`, is unchanged.

- **Fast job**, on every pull request: `greenlight check` runs ktlint, detekt and every lint check
  greenlight has, with no compilation.
- **Deep job**, in the job that builds the APK: Gradle lint runs the checks greenlight does not have
  (and your own lint jars), and greenlight gates its report against the same baseline.

```yaml
jobs:
  fast:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: aglose/greenlight@v0
        with:
          args: check . --strict

  deep:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: aglose/greenlight@v0
        with:
          args: ""                          # only install it
      # No `greenlight model` here: the fast job has none (see below).
      - run: greenlight rules --lint-handoff . --output greenlight-lint.init.gradle
      - run: ./gradlew assembleDebug lintDebug -I greenlight-lint.init.gradle
      - run: |
          greenlight check . --imported-only --require-imports --strict \
            --import-lint '**/build/reports/lint-results*.xml'
```

Make the hand-off with what the fast job has. Without `.greenlight/model` or `--classpath` the
generator keeps with lint the checks that need the libraries' types or read the model, because
greenlight finds less or nothing with them there; with them it hands those checks off. A deep job
that runs `greenlight model` before the hand-off while the fast job runs without one skips checks
(`CommitPrefEdits`, `MockLocation`) that neither job then reports. Give both jobs the model (it is
not committed: build it in each, or cache it), or neither. When the output was made with the model
or `--classpath`, a note in it says so.

`lintDebug` runs only in Android modules without product flavors. Add `lint<Flavor>Debug` for a
module with flavors and `lint` for a `com.android.lint` JVM module (`./gradlew lintDebug
:lib:lintFreeDebug :checks:lint`), or lint does not run there. The glob above reads their reports
too (`lint-results-freeDebug.xml`, `lint-results.xml`); `--require-imports` cannot tell that a
module wrote none.

What each part does, as implemented:

- **`rules --lint-handoff`** prints the lint issues `check` runs under this project's configuration
  (`greenlight.toml`, `lint.xml`, the build's lint options, `.greenlight/model`) as a skip list for
  Gradle lint. `--format init-script` (the default) is a Gradle init script, used as
  `./gradlew lintDebug -I FILE`: it disables those issues in every Android module and sets
  `abortOnError = false`, because greenlight gates the report. `--format gradle-kts` is an
  `android { lint { } }` block to paste into each module's build file, for a build the init script
  does not reach, and `--format ids` is the plain list, one id per line. `--output FILE` writes to a
  file. The comments at the top of the output say where the reports go and how to read them back.
- **Lint keeps its own defaults and `lint.xml`** for everything else, your own lint jars included
  (the list is a skip list, not a `checkOnly` list, so an issue that is off by default stays off).
  The list also keeps with lint what greenlight would not report everywhere lint would, each with a
  note in the output: the checks that need types or the libraries when there is no model and no
  `--classpath` (with `--no-types` or `[types] enabled = false` too), the checks that read the
  model when there is none, both of these when the model is incomplete (Gradle could not resolve
  everything when it was made: the note and a warning name the modules; `--require-model` fails
  instead), `--keep-typed` and `--keep ID,...` by choice, checks held in a module
  whose model is out of date, the minSdk checks (`NewApi`, `InlinedApi`, `UnusedAttribute`,
  `RtlCompat`) while minSdk is not known for every module, every check of Kotlin sources when the
  project has a `.java` file (lint checks Java with the same detectors; greenlight reads no Java),
  every check of build scripts when a module has a Groovy `build.gradle`, and every check ported
  from lint's `GradleScanner` through `check_dsl_property_assignment` or `check_method_call` (a
  plugin's rules served by `CAP_GRADLE` or `CAP_GRADLE_CALLS`): greenlight hands such a port only
  the dependency declarations and the calls of the dependency blocks of Kotlin build scripts,
  where lint hands its original every property assignment and every named call of every build
  script, so skipping it in lint's run could hide what the original finds. A check greenlight
  runs but misses some of lint's findings for (`docs/KNOWN-GAPS.md`) is handed off all the same:
  keep it with `--keep` if those findings matter. Libraries' `lint.jar`
  checks are skipped only in the modules the model says have them: lint reports `UnknownIssueId` for
  an id a module does not know, so with no model they stay with lint everywhere. Run it on the
  configuration the fast job uses: a different `--no-types` hands off a different list.
- **A lint baseline in the build stays in effect** (it cannot be unset from the build script).
  Take it over once with `greenlight baseline --import lint-baseline.xml` and remove it from the
  build, or the report will not hold what it hides.
- **The ids are lint 9.6's.** A lint that does not know one reports `UnknownIssueId` (a warning,
  at the module's build file) for it, so the init script reads the version of the Android Gradle
  plugin each module applies and leaves out the ids that version's lint does not know (`--info`
  says which). `gradle-kts` and `ids` cannot: make them with `--lint-version 9.3.2` (or with a
  model, whose lowest AGP version is the default). `UnknownIssueId` itself is never disabled.
- **`check --imported-only`** reports and gates only the findings of the reports named
  (`--import-*` or `[import]`; exit 2 with none). greenlight's own rules still run, because the
  merge needs them to drop a report's duplicates of what greenlight finds (that keeps fingerprints
  the same as a full run's), but their findings are not reported and their baseline entries are
  held. Only entries marked as imported are judged, so a native error does not fail the deep job,
  and a new imported error does.
- **`--require-imports`** makes a report that is not there, or a glob that matches nothing, an
  error instead of a pass. Without it a lint step that wrote nothing leaves the deep job green.
- **The fast job needs no change and no report.** A run that read no report of the tool an imported
  entry came from holds it (see "Without the reports" above), with or without `greenlight model`:
  `check --strict`, `baseline`, `baseline --prune` and `baseline --update` leave those entries as
  they are. `greenlight baseline` writes with `keeping N entries of reports this run did not read`.

Updating the baseline:

```bash
# in the deep job's checkout, or on a developer machine with the CI artifact's reports
greenlight baseline . --imported-only --import-lint '**/build/reports/lint-results*.xml'
```

rewrites only the entries of the tools whose reports were read, from those reports, and leaves
greenlight's own entries as they are: it accepts new deep findings and drops fixed ones without a
full rewrite. It cannot be combined with `--prune`, `--update` or `--import`. A plain `greenlight
baseline` in the fast job rewrites greenlight's own entries and carries the imported ones, so it does
not drop an imported entry `check` reports as no longer found: the hint names the report flags
then.

What stays open:

- **A partial report.** If the deep job reads some modules' reports and not others, the entries of
  the missing modules are counted as gone. `--require-imports` catches a missing file, not a report
  that covers fewer modules than before.
- **One report, one commit.** A report must be of the checkout being checked.
- **Lint's time.** The skip list removes detector work, not lint's parsing and type analysis. On
  Element X (measured, a loaded Mac, lint 9.3.2 with the 590 ported ids disabled) a module's
  `lintDebug` took about half its time or less: 52 s to 18.6 s for `:features:messages:impl`, 20.5 s
  to 9.8 s for `:libraries:designsystem`. Configuration and model generation remain.
- **An older lint** than 9.6 lacks some of the ids (six on AGP 9.3.2, thirteen on 8.13): the init
  script, `--lint-version` and the model leave them out, as measured from AGP 8.13 on. Older than
  that, or a static list made without a version, lint still reports `UnknownIssueId` for them;
  greenlight does not drop them from `--import-lint`.
- **Where the init script reaches.** It was tried on AGP 8.13 and 9.1 to 9.6 alpha, with application,
  library, convention-plugin and `com.android.lint` JVM modules, and under Isolated Projects and the
  configuration cache. Not tried: AGP 7.x, `com.android.dynamic-feature`, `com.android.test`, and
  the Kotlin Multiplatform Android library plugin (not hooked, so lint runs every check there).

## 5. Porting a lint detector or a detekt rule

`greenlight::api` is a layer over the rule interfaces of section 2 shaped like the two you are
porting from, so that a port is a translation: the same hooks under the same names, the same
metadata, and the questions custom rules ask of the compiler.

- `greenlight::api::lint`: `Issue`, `Category`, the `Detector` trait, `JavaContext` and
  `XmlContext`. `detector(d)` makes a check of it: `registry.checks.push(detector(MyDetector))`.
- `greenlight::api::detekt`: `RuleInfo`, the `Rule` trait (a visitor), `RuleContext`, `Finding`,
  `Entity`. `rule(r)` makes a rule of it: `registry.kt.push(rule(MyRule::default()))`.

Either goes into a Rust rule crate (section 2) or a plugin (section 3) unchanged, runs in the same
pass as everything else, and is configured, suppressed and baselined like a built-in rule: a lint
`Issue` as lint's issues are (`lint.xml`, `[lint] enable/disable`, `@SuppressLint`,
`tools:ignore`, test sources left out, `greenlight baseline --import` of `lint-baseline.xml`); a
detekt-shaped rule as a detekt plugin's rule is (options, `active`, `excludes`, `includes`,
`severity`, `aliases` and `ignoreAnnotated` under `<rule set>: <id>:` in the detekt-style
configuration, `severity` also under `<rule set>:`, `@Suppress("Id")`).

`examples/ported/` holds four real-world-shaped rules ported this way, each file beginning with
the original Kotlin; `examples/ported_greenlight.rs` builds them into a `greenlight`, the example
plugin carries them too, and `tests/ported_rules.rs` and `tests/plugin.rs` run them on
`tests/fixtures/ported` (the `GradleScanner` on `tests/fixtures/ported-gradle`).

### Hooks

| lint | `greenlight::api::lint` |
| --- | --- |
| `Issue.create(id, brief, explanation, category, priority, severity, implementation)` | `static X: Issue = Issue::create(id, brief, explanation, Category::CORRECTNESS, priority, Severity::Warning)`; `.disabled_by_default()`. `Fatal`/`Error` is `Severity::Error`, `Informational` is `Severity::Info` |
| the issues of the `Implementation` | `fn issues(&self) -> &'static [&'static Issue]`, from a `static ISSUES: &[&Issue] = &[&A, &B];` |
| `getApplicableMethodNames()` + `visitMethodCall(context, node, method)` | `applicable_method_names()` + `visit_method_call(cx, call, method: &Method)`: called when the call resolves, every candidate the same declaration (lint too calls it only for a resolved call) |
| `getApplicableConstructorTypes()` + `visitConstructor(context, node, constructor)` | `applicable_constructor_types()` (qualified names) + `visit_constructor(cx, call, constructor)` |
| `getApplicableUastTypes()` + `createUastHandler` with `visitClass`, `visitMethod`, `visitAnnotation`, `visitCallExpression` | `applicable_uast_types() -> &[Uast::Class, …]` + `visit_class(cx, class)`, `visit_method(cx, function)`, `visit_annotation(cx, entry)`, `visit_call_expression(cx, call)` |
| `appliesTo(folderType)` | `applies_to() -> &[XmlKind::Layout, …]` (resource files by default; add `XmlKind::Manifest` for the manifest) |
| `getApplicableElements()` + `visitElement(context, element)` | `applicable_elements()` (tag names, or `ALL`) + `visit_element(cx, element)` |
| `getApplicableAttributes()` + `visitAttribute(context, attribute)` | `applicable_attributes()` (local names, or `ALL`) + `visit_attribute(cx, element, attribute)` |
| `context.report(ISSUE, node, location, message)` | `cx.report(&ISSUE, location, message)`; the location carries the node whose `@SuppressLint` / `tools:ignore` apply |
| `context.getLocation(node)` / `getNameLocation` / `getCallLocation(call, includeReceiver, …)` | `cx.location(n)` / `cx.name_location(decl)` / `cx.call_location(call, include_receiver)`; as lint's, `cx.location(call)` of a call takes in its receiver (`toolbox.Text("x")` starts at `toolbox`). Up to 0.4.2 it started at the call itself: a finding on a qualified call now moves to the receiver's start, and on a chain that spans lines (`toolbox` then `.Text("x")` on the next line) to the receiver's line, which a baseline written before no longer matches (baseline entries are anchored to the line's text), so such a finding shows as new until the baseline is written again (`greenlight baseline`) |
| `getLocation(attribute)` / `getValueLocation` / `getLocation(element)` / `getElementLocation` | `cx.location(element, attr)` / `cx.value_location(element, attr)` / `cx.element_location(element)` / `cx.element_name_location(element)` |
| `method.name`, `method.containingClass?.qualifiedName`, `evaluator.isMemberInClass(method, fq)` | `method.name`, `method.containing_class()`, `method.is_member_in_class(fq)`; a top-level function has `method.package()` (lint names its file facade, `ButtonKt`, which greenlight does not) |
| `context.isEnabled(ISSUE)` | `cx.is_enabled(&ISSUE)` |
| `GradleScanner.checkDslPropertyAssignment(context, property, value, parent, parentParent, propertyCookie, valueCookie, statementCookie)`, for dependencies | `wants_gradle_dependencies() -> true` + `check_dsl_property_assignment(cx: &mut GradleContext, dep: &GradleDependency)`: `dep.property`, `dep.value`, `dep.parent`, `dep.parent_parent` as lint's; `dep.path` the script relative to the root. Called for the dependency declarations below only |
| `context.getLocation(valueCookie)` / `(propertyCookie)` / `(statementCookie)` | `cx.value_location(dep)` / `cx.property_location(dep)` / `cx.statement_location(dep)` |
| `GradleScanner.checkMethodCall(context, statement, parent, parentParent, namedArguments, unnamedArguments, cookie)`, in dependency blocks | `wants_gradle_method_calls() -> true` + `check_method_call(cx: &mut GradleContext, call: &GradleMethodCall)`: `call.statement`, `call.parent`, `call.parent_parent`, `call.named_arguments` (`namedArguments[k]` is `call.named_argument(k)`), `call.unnamed_arguments` as lint's; `call.path` the script. Called for the calls below only, before `check_dsl_property_assignment` for the same call |
| `context.getLocation(cookie)` | `cx.location(call)` |

| detekt | `greenlight::api::detekt` |
| --- | --- |
| `Issue(javaClass.simpleName, severity, description, debt)` and the provider's `ruleSetId` | `static INFO: RuleInfo = RuleInfo::new("rule-set", "RuleId", "description")`; `.inactive()`, `.severity(…)`, `.excludes(&[…])` |
| `valueOrDefault` / `by config(default)` | `fn configure(&mut self, cfg: &RuleConfig)`: `cfg.int`, `cfg.bool`, `cfg.str`, `cfg.list` |
| `visitKtFile`, `visitImportDirective`, `visitClass`, `visitObjectDeclaration`, `visitPrimaryConstructor`, `visitSecondaryConstructor`, `visitClassInitializer`, `visitNamedFunction`, `visitProperty`, `visitAnnotationEntry`, `visitCallExpression`, `visitDotQualifiedExpression` | `visit_kt_file`, `visit_import_directive`, `visit_class`, … `visit_dot_qualified_expression`, each `(cx, node)`. Each is called for every node of its kind: there is no `super.visitX(…)` to call |
| `report(Finding(Entity.from(e), message))` (`CodeSmell` in 1.x) / `Entity.atName(decl)` | `cx.report(Finding::new(Entity::from(e), message))` / `Entity::at_name(decl)` |

The tree, its node kinds and the helpers to walk it (`cx.file()`, `f.tree.children(n)`,
`f.name(decl)`, `greenlight::rules::psi`) are those of the built-in rules: `docs/PORTING.md`.

### Type queries

Both contexts ask the resolver of `docs/PORTING-TYPES.md`, which reads the project's sources and
the libraries on the classpath (`greenlight model`, or `--classpath`). Each answer is `Some(true)`,
`Some(false)`, or `None` when it cannot be told: a library not on the classpath, overloads the
resolver does not choose between, a supertype it cannot find. **Report on `Some(true)` only**: a
port must never report what the original does not.

| Question | Query |
| --- | --- |
| What does this call resolve to? (`call.resolve()`) | `cx.resolve(call) -> Option<Method>` |
| Does it resolve to `pkg.Class.method`, `pkg.function`, or a constructor of `pkg.Class`? | `cx.resolves_to(call, "android.widget.Toast.makeText")` |
| Is this class `X` or a subtype of it, directly or not? (`evaluator.extendsClass(cls, X, false)`, `inheritsFrom`) | `cx.is_subtype_of(class, "androidx.lifecycle.ViewModel")`; by name, `cx.class_is_subtype_of(fq, X)` |
| Which annotations does this declaration carry, as qualified names? | `cx.annotations(decl)`; `cx.has_annotation(decl, "javax.inject.Inject")`; one entry's, `cx.annotation_name(entry)` |

The Kotlin hooks of both shapes run in greenlight's second pass, where these are answered; a run
with such a rule on reads the project's declarations and the classpath as the built-in type rules
do. What the resolver does not resolve yet is unknown, not a guess. A member call on a class of
the project's own sources (`Toolbox().Text("…")`, `Kit.Button("…")`, `toolbox.Text("…")`, a
companion's) resolves to the member as a library class's does; with no classpath it resolves
only when the member certainly applies (docs/KNOWN-GAPS.md, "Ported detectors"). A call written
with its package in full (`androidx.compose.material3.Text("…")`) resolves with a classpath
only.

### What is not there

The API leaves out what greenlight cannot do, rather than offer a hook that never fires:

- **Java sources**: greenlight does not parse them (lint's `JavaContext` covers both languages;
  here it is Kotlin only).
- **lint**: quick fixes (`LintFix`), lint options (`<option>` in `lint.xml`),
  `applicableSuperClasses` (use `visit_class` and `cx.is_subtype_of`), reference visits
  (`getApplicableReferenceNames`), the class-file and other-file scanners, partial results across
  modules. Of the `GradleScanner`, only the dependency declarations of Kotlin build scripts and the
  calls of their dependency blocks (the next sections): not Groovy `build.gradle` scripts, which greenlight does not parse (a Groovy
  check stays with Android Lint), not other DSL properties, not the method calls outside the
  dependency blocks (`checkMethodCall` of `android { }`, `plugins { }`, `apply(…)`), and no
  `GradleContext.getPropertyValue` or tree to walk. An `Issue`'s
  brief, explanation and priority are kept, not printed.
- **detekt**: the `BindingContext` / Analysis API as such (the queries above are what there is),
  `visitElement` over every PSI element, autocorrect, debt. Detekt-shaped rules run on `.kt`
  files, not on `.kts` scripts.
- For anything else, the interface of section 2 is there underneath (`KtRule`, `LintCheck`):
  tokens, comments, project-wide facts, Gradle scripts.

### Gradle dependency declarations

A common custom `GradleScanner` restricts where a dependency may be declared ("`libs.example.images`
only under `samples/`"). A detector that says `wants_gradle_dependencies()` is handed, through
`check_dsl_property_assignment`, each dependency declaration that greenlight's own analysis of a
module's `build.gradle.kts` recognises. The declarations come out of the walk greenlight already
makes of each build script for its built-in Gradle checks (`UseTomlInstead`,
`KaptUsageInsteadOfKsp`, …), through the same recognition (`lint::gradle::declared_dependency`,
whose unit tests hold the two to the same statements). No second parse, no Gradle process, no
classpath, no evaluation of the script. A run with no such detector on hands no declaration to
anyone and makes no test for one. With one on, each call of a build script is tested once per
subscribing detector (in a plugin, the host tests it and makes one call per declaration into the
plugin), and each build script is asked once whether lint analyses its module (below): without
a model, a look at its calls named `android`, `id` and `apply`, the test greenlight's built-in
Gradle checks make of every script they read. A plugin is handed nothing unless such a rule is on
in that script (section 3).

**Kotlin DSL only.** greenlight does not parse Groovy, and never will: a Groovy `build.gradle` has no
declaration events, whatever it holds, and a check of such scripts stays with Android Lint.

**Which scripts.** lint runs a `GradleScanner` on the build script of each module it analyses:
an Android module, or a JVM module that applies `com.android.lint`, of the build `gradle lint`
runs in. It does not run one on the root project's script when the root applies no such plugin,
on a JVM module's, on `buildSrc`'s, on a build of build logic's (`pluginManagement {
includeBuild(…) }`) or on any other included build's, and never on `settings.gradle.kts` or a
script applied with `apply(from = …)`. greenlight hands over the declarations of a
`build.gradle.kts` only where it can tell that lint analyses the module; where it cannot, a port
reports less than the original, never more:

- with a model (`greenlight model`), where the model has the script's directory as a module of
  kind `app`, `lib` or `feature`;
- without one, where the script itself applies an Android plugin (`com.android.*`, so
  `com.android.lint` too) by its literal id, in `plugins { }` or with a top-level `apply(plugin =
  …)`, or configures `android { }` at its top level, and does not lie in `buildSrc` or below a
  directory other than the root that has a `settings.gradle(.kts)` of its own. A module that is an
  Android module only through a convention plugin (`id("example.android.library")`, no
  `android { }` in the script) is missed; so is one whose Android plugin is applied through a
  catalog alias only (`alias(libs.plugins.android.library)`, no `android { }`), and a JVM module
  applying `com.android.lint` when there is a model.

Then, as for every lint finding, greenlight leaves out what is found in a module whose script
names no `com.android.*` plugin (nor the model gives it one) when another module's script names
one: in a build that applies the Android plugin by id in some modules and through a convention
plugin in others, the second ones are missed even with `android { }` in their scripts.

**Which declarations.** A call `configuration(value)` in such a script:

- unqualified, with exactly one argument, unnamed and not a lambda, and no trailing lambda;
- a statement (annotated or not) of a `dependencies { }` block (`dep.parent` `dependencies`, also
  in `buildscript { }` or `androidMain.dependencies { }`, as `dep.parent_parent` says), of
  `declarativeDependencies { }`, or `implementation(…)` in any block directly inside
  `dependencies { }` (`constraints { }`, `add { }`, …: `dep.parent` is that block's name), so
  check `dep.parent` as the original checks `parent`;
- whose value is one of the two forms below, inside any parentheses.

The first column of the table holds complete examples, one per code span before any note in
parentheses: a statement of `dependencies { }`, a top-level block, or a file name.
`tests/gradle_reference/mod.rs` reads this table and checks every example, through both entry
points, against what the row says.

| Form | Delivered | `dep.value` (lint's `value`) | `dep.notation`, `dep.kind` |
| --- | --- | --- | --- |
| `implementation(libs.example.images)` | yes | `libs.example.images` | `libs.example.images`, `Catalog` |
| `implementation(libs.bundles.ui)`, `implementation(libs.example.ui.compose.material)` (any dotted chain of names) | yes | as written | as written, `Catalog` |
| `api(libs./* c */example.core)` | yes | with the comment, as lint's | with the comment, `Catalog` |
| `@Suppress("X") implementation(libs.example.images)` (an annotated statement) | yes | as written | as written, `Catalog` |
| `implementation((libs.example.images))` | yes | `(libs.example.images)` | `libs.example.images`, `Catalog` |
| `implementation("com.example:images:1.0")`, `implementation("com.example:images:1.0@aar")` | yes | `"com.example:images:1.0"` with its quotes | `com.example:images`, `Coordinate` |
| `implementation("com.example:images:$version")` (a template in the version only) | yes | as written | `com.example:images`, `Coordinate` |
| `buildscript { dependencies { classpath("com.example:images:1.0") } }`, `buildscript { @Suppress("X") dependencies { classpath(libs.example.images) } }` | yes | as above | as above (`dep.parent_parent` `buildscript`) |
| `dependencies { constraints { implementation("com.example:images:1.0") } }`, `dependencies { add { implementation(libs.example.images) } }`, `dependencies { @Suppress("X") constraints { implementation(libs.example.images) } }` (`implementation(…)` in any block directly inside `dependencies { }`) | yes | as above | as above (`dep.parent` the block, `constraints`, `add`) |
| `androidMain.dependencies { implementation(libs.example.images) }` | yes | as above | as above (`dep.parent_parent` `androidMain`) |
| `declarativeDependencies { implementation(libs.example.images) }` | yes | as above | as above (`dep.parent` `declarativeDependencies`) |
| `implementation("$group:images:1.0")`, `implementation("${g}:a")`, `implementation("""com.example:images:1.0""")`, `implementation("com.example:images:\u0031.0")` (a template in group or artifact, a raw string, an escape other than `\$ \" \\ \'`) | no | | |
| `implementation(libs.example.images.get())`, `implementation(kotlin("stdlib"))` (any other call) | no | | |
| `implementation(platform(libs.example.images))`, `implementation(enforcedPlatform(libs.example.images))`, `implementation(testFixtures(libs.example.images))` | no | | |
| `implementation(project(":core"))`, `implementation(files("a.jar"))`, `implementation(fileTree("libs"))` | no | | |
| `implementation(myDep)`, `implementation(group + ":a:1.0")` (a variable or property, a `+`) | no | | |
| `add("implementation", libs.example.images)`, `implementation(dependencyNotation = libs.example.images)`, `implementation(group = "g", name = "a", version = "1")`, `implementation("g", "a", "1")`, `implementation(dependencyNotation = @Suppress("X") libs.example.images)` (named arguments, three strings; lint hands the last one over, its annotated argument unnamed: docs/KNOWN-GAPS.md) | no | | |
| `implementation(libs.example.images) { isTransitive = false }` (a trailing lambda) | no | | |
| `dependencies { constraints { api(libs.example.images) } }`, `dependencies { add { api(libs.example.images) } }` (another configuration than `implementation` in a block inside `dependencies { }`) | no | | |
| `project.dependencies.add("implementation", libs.example.images)`, `project.dependencies.implementation(libs.example.images)`, `"implementation"(libs.example.images)` (a qualified call, a string callee) | no | | |
| `settings.gradle.kts`, `deps.gradle.kts` (a script applied with `apply(from = …)`, any `*.gradle.kts` not named `build.gradle.kts`) | no | | |
| `build.gradle` (a Groovy script) | no: never parsed | | |

What is not delivered is what the analysis cannot tell without evaluating the script; a check that
needs those forms, or Groovy scripts, stays with Android Lint. Where lint hands a form over and
greenlight does not, a port reports less than the original, never more.

**Against the real lint.** `tests/fixtures/ported-gradle-lint` is a Gradle project whose build
scripts hold the forms above (the module `undelivered/` the ones not delivered, `forms/` the
blocks, tabs, non-ASCII text and annotated blocks, `crlf/` CRLF line ends, `legacy/` a Groovy
script), and its `expected.xml` is what the real Android lint 9.6 reported for the original
Kotlin detectors on it (`tools/lint/gradle-deps/`: the `SampleOnlyDependency` original of
`examples/ported/sample_only_dependency.rs`, and a probe reporting every call lint hands to
`checkDslPropertyAssignment` in a declaration block at its three cookies, and what it hands over
for `implementation(…)` in any block inside `dependencies { }`).
`tests/fixtures/ported-gradle-lint-conventions` is the layout of the section on scripts: a root
that applies no plugin and declares a `buildscript` classpath, a build of build logic with a
convention plugin, `buildSrc`, an included Android build, a module that is an Android library by
its convention plugin only, one with `android { }` besides, one by the plugin's id, a JVM module
and a JVM module applying `com.android.lint` (lint analyses it, and runs a `GradleScanner` on its
script). `cargo test` compares the ports with both reports (`tests/ported_gradle_lint.rs`, and
through the example plugin `tests/plugin.rs`): on every module whose declarations are delivered,
no finding missed, none extra, the same columns and messages; on the others, no finding lint does
not have, and the forms lint hands over and greenlight does not are exactly those the table says
`no` (`"$group:…"`, `"""…"""`, an escape, `.get()`, `kotlin(…)`, `platform(…)`, `project(…)`,
`files(…)`, a variable, `+`, `api(…)` in `constraints { }`, a string callee, and every
declaration of a Groovy script). Lint hands over none of `add("implementation", …)`, a named
argument (it routes those to `checkMethodCall`, which a port of `checkDslPropertyAssignment`
never has), three strings, a trailing lambda, or a qualified call: for those the table's `no` is
also lint's. Running lint is on demand only, never in `cargo test` or CI; to regenerate both
reports (a JDK 17, Gradle 9 and the Android SDK; it fetches lint's artifacts, and fails rather
than write a report some module's lint did not run for):

```bash
ANDROID_HOME=$HOME/Library/Android/sdk GRADLE=/path/to/gradle-9/bin/gradle \
    tools/lint/gradle-deps/regenerate.sh
```

**Where to report.** lint's Kotlin-script visitor (`UastGradleVisitor.handleMethodCall`) passes the
call's `methodIdentifier` as `propertyCookie`, the argument as `valueCookie` and the call as
`statementCookie`, and `context.getLocation(cookie)` starts at each (for the call,
`getCallLocation` with its receiver, and the call is never qualified here):
`cx.property_location(dep)` and `cx.statement_location(dep)` are the configuration's name,
`cx.value_location(dep)` the start of the argument: the `"` of a string, `libs` of an accessor,
the `(` of a parenthesised one. A comment between the tokens (before the argument, between the
name and `(`, inside the accessor) moves none of them. `dep.statement`, `dep.property_range`,
`dep.value_range` are the byte ranges. A finding is suppressed as lint suppresses one in a Kotlin
script and as greenlight's own Gradle checks are: a `//noinspection Id` comment on the line
before the statement (or before a block around it), `@Suppress`/`@SuppressLint` around it,
`lint.xml`'s `ignore`; it is baselined as lint's.

### Method calls of the dependency blocks

lint's Kotlin-script visitor (`UastGradleVisitor.handleMethodCall`, lint-api 32.6.0-alpha02) hands
*every* call of a build script that has a name to `GradleScanner.checkMethodCall(context,
statement, parent, parentParent, namedArguments, unnamedArguments, cookie)`, and only then, if the
call has one unnamed, non-lambda argument and is a statement of a block, to
`checkDslPropertyAssignment` as well. So a dependency written with named arguments
(`implementation(group = "g", name = "a", version = "1")`), with several arguments or with a
trailing lambda reaches a `GradleScanner` through `checkMethodCall` only. A detector that says
`wants_gradle_method_calls()` is handed, through `check_method_call`, the calls of the dependency
blocks: in the same walk of the same scripts as the declarations ("Which scripts" above; Kotlin DSL
only), one call per call, before the declaration of the same call. A run with no such detector on
hands no call to anyone, and a plugin gets none unless a rule served by them (`CAP_GRADLE_CALLS`)
is on in that script.
`rules --lint-handoff` leaves such a detector's issues (and those of a
`check_dsl_property_assignment` port) with lint, so lint's own run still reports what the original
finds in the calls greenlight does not hand over.

What lint passes, from its source: `statement` is the call's name; `parent` and `parentParent` are
the first two of the call's receiver names (a qualified call), then the names of the block it is
in and of that block's call's receiver or of the block around that one. lint finds the block by
walking up from the call through binary expressions and the calls it is an argument of, then a
`return`, to a block that is a lambda's body; the call of that lambda names it. `namedArguments`
maps each `name = value` argument's name (without backticks) to its expression as written, in the
order written; `unnamedArguments` holds the others as written, then the trailing lambda. The cookie
is the call: `cx.location(call)` is its start, the call's name.

**Which calls.** greenlight hands over a call

- with a simple name (not a string, not in backticks), not qualified (`a.b(…)`) and not a receiver;
- that is a statement of a block (annotated or not), inside the arguments of such a statement
  (`implementation(platform(…))`, at any depth), an operand of a binary expression there (any but
  `?:`: `+`, `to`, `==`, `&&`, `in`, `..`, `=`, `+=`, …), or the value of a `return`;
- whose block is a dependency block: `call.parent` is `dependencies` (also in `buildscript { }`,
  `subprojects { }` or `androidMain.dependencies { }`, as `call.parent_parent` says) or
  `declarativeDependencies`, or `call.parent_parent` is `dependencies` (a call in any block
  directly inside `dependencies { }`: `constraints { }`, `add { }`, a declaration's trailing lambda
  such as `exclude(…)` in `implementation(x) { exclude(…) }`).

lint itself names no block for a call inside parentheses, a string template, `?:`, `as`, `is`,
`!`, `!!`, `[…]` or `if`, nor for a call in a labelled lambda, so neither hands those over.

**Arguments as text.** Every argument is handed over as the source text of its expression, exactly
as written and never evaluated: a string with its quotes, templates and escapes as written
(`"$group:a:1"`, `"""…"""`, `"1"`), an accessor (`libs.example.images`), a call
(`platform(libs.example.images)`, `libs.x.get()`), a variable's name, a binary expression
(`group + ":a"`), a parenthesised one with its parentheses, comments inside the expression
included. Not part of the text: `name =` (the name is the key), a `*` before a spread argument,
and comments or line breaks between the parenthesis or `=` and the expression. An annotation on
the expression (`group = @Suppress("X") "g"`) is not part of it either, and makes the argument
unnamed, even with `name =`: lint reads the name from the expression's parent, which is then the
annotated expression. The trailing lambda
is its whole text, braces and label included (`{ isTransitive = false }`, `l@{ … }`). Line ends are
`\n`. A call whose trailing lambda carries an annotation is not handed over.

The first column of the table holds complete examples (a statement of `dependencies { }`, or a
top-level block), the second the names of the calls handed over for it; `tests/gradle_reference/mod.rs`
reads the table and checks every example through both entry points.

| Call | Handed over | Notes |
| --- | --- | --- |
| `implementation(group = "com.example", name = "images", version = "1.0")` | `implementation` | named `group`, `name`, `version`, each `"…"` with its quotes; no declaration |
| `implementation(dependencyNotation = libs.example.images)` | `implementation` | named `dependencyNotation`; no declaration |
| `implementation("com.example", "images", "1.0")` | `implementation` | three unnamed |
| `implementation(libs.example.images)` | `implementation` | one unnamed; the declaration as well, after it |
| `implementation(libs.example.images) { isTransitive = false }` | `implementation` | unnamed `libs.example.images`, `{ isTransitive = false }` |
| `implementation("com.example:images:1.0") { exclude(group = "com.example", module = "core") }` | `implementation`, `exclude` | `exclude`: parent `implementation`, parent's parent `dependencies` |
| `implementation(platform(libs.example.images))` | `implementation`, `platform` | `platform`: parent `dependencies`, unnamed `libs.example.images` |
| `implementation(pick(a("x") + b("y") to c("z")))` | `implementation`, `pick`, `a`, `b`, `c` | the operands of binary expressions |
| `implementation(pick(*arrayOf(a("s"))))` | `implementation`, `pick`, `arrayOf`, `a` | `pick`'s unnamed `arrayOf(a("s"))`, without the `*` |
| `implementation(pick { return@pick a("r") })` | `implementation`, `pick`, `a` | `a`: parent `pick`, parent's parent `dependencies` |
| `@Suppress("X") implementation(group = "com.example", name = "images")` | `implementation` | at the call, not the annotation |
| `acc += artifact("images")` | `artifact` | |
| `dependencies { constraints { api("com.example:core:1.0") { because("pinned") } } }` | `constraints`, `api` | `api`: parent `constraints`, parent's parent `dependencies`; not `because` (its parent's parent is `constraints`) |
| `androidMain.dependencies { api(libs.example.core, transitive = false) }` | `api` | parent's parent `androidMain`; unnamed `libs.example.core`, named `transitive` |
| `buildscript { dependencies { classpath(group = "com.example", name = "core") } }` | `classpath` | parent's parent `buildscript` |
| `declarativeDependencies { api(dependency = libs.example.images) }` | `api` | parent `declarativeDependencies` |
| `subprojects { dependencies { add("implementation", "com.example:core:1.0") } }` | `add` | parent's parent `subprojects` |
| `implementation(group = @Suppress("X") "com.example", name = "images")` | `implementation` | named `name`, unnamed `"com.example"`: an annotated argument is unnamed, its text without the annotation |
| `implementation(pick(@Suppress("X") a("x")))` | `implementation`, `pick`, `a` | `pick`'s unnamed `a("x")` |
| `run { return@run dependencies { implementation(a("x")) } }` | `implementation`, `a` | parent's parent `run`: lint steps over the `return` from the block's call too |
| `dependencies { return@dependencies constraints { implementation("com.example:core:1.0") } }` | `constraints`, `implementation` | `implementation`: parent `constraints`, parent's parent `dependencies` |
| `dependencies { null ?: constraints { implementation("com.example:core:1.0") } }` | none | lint names no block for `constraints` (after `?:`), so `implementation` has no parent's parent |
| `implementation((a("x")))`, `implementation("${a("x")}")`, `implementation(null ?: a("x"))`, `implementation(a("x") as Any)`, `implementation(!a(true))`, `implementation(a("x")!!)` | `implementation` | not `a`: lint names no block for it (parentheses, a template, `?:`, `as`, `!`, `!!`) |
| `implementation(pick l@{ a("x") })` | `implementation`, `pick` | `pick`'s unnamed `l@{ a("x") }`; not `a` (a labelled lambda) |
| `listOf(1).forEach { implementation(a("x")) }` | none | lint's parent is `forEach`, not a dependency block |
| `project.dependencies.add("implementation", libs.example.images)` (a qualified call) | none | lint hands it over (parent `dependencies`, parent's parent `project`, from the receiver); greenlight does not |
| `"implementation"(libs.example.images)` (a string callee) | none | lint hands it over with `statement` `(`; greenlight does not |
| `android { implementation(libs.example.images) }` | none | not a dependency block |

**Against the real lint.** The module `calls/` of `tests/fixtures/ported-gradle-lint` holds these
forms (and `undelivered/`, `forms/`, `comments/`, `crlf/`, `suppress/` and the rest hold the
declarations, which are calls too); the probe of `tools/lint/gradle-deps/` reports, as
`DependencyProbeCall`, every call lint hands to `checkMethodCall` whose `parent` is `dependencies`
or `declarativeDependencies` or whose `parentParent` is `dependencies`, at its cookie, with its
arguments; `examples/ported/dependency_probe.rs` is its port. On every module but `undelivered/` and
the Groovy `legacy/`: no call missed, none extra, the same columns and messages (`calls/`'s
declarations, most of them forms the declarations' table says no to, are left to lint). In
`undelivered/`, lint has two calls greenlight does not hand over, the qualified one and the string
callee, and nothing else.

### Worked examples

**A Kotlin call, lint-shaped: "use the design system's component"**
(`examples/ported/design_system.rs`). The original reports Material's composables and a dialog
builder:

```kotlin
override fun getApplicableMethodNames() = listOf("Button", "OutlinedButton", "Text")

override fun visitMethodCall(context: JavaContext, node: UCallExpression, method: PsiMethod) {
    val facade = method.containingClass?.qualifiedName ?: return
    if (!facade.startsWith("androidx.compose.material3.")) return
    val ds = REPLACEMENTS[method.name] ?: return
    context.report(COMPOSABLE, node, context.getLocation(node),
        "Use `$ds` from the design system instead of Material's `${method.name}`")
}

override fun getApplicableConstructorTypes() =
    listOf("android.app.AlertDialog.Builder", "androidx.appcompat.app.AlertDialog.Builder")

override fun visitConstructor(context: JavaContext, node: UCallExpression, constructor: PsiMethod) {
    context.report(DIALOG, node, context.getCallLocation(node, includeReceiver = true, includeArguments = true),
        "Use `DsDialog` instead of `AlertDialog.Builder`")
}
```

```rust
fn applicable_method_names(&self) -> &'static [&'static str] {
    &["Button", "OutlinedButton", "Text"]
}

fn visit_method_call(&self, cx: &mut JavaContext, call: u32, method: &Method) {
    // A member's class, or for a top-level function its package (lint: the file facade in it).
    let in_material = match method.containing_class() {
        Some(class) => class.starts_with("androidx.compose.material3."),
        None => method.package().is_some_and(|p| format!("{p}.").starts_with("androidx.compose.material3.")),
    };
    if !in_material {
        return;
    }
    let Some((_, ds)) = REPLACEMENTS.iter().find(|(m, _)| *m == method.name) else { return };
    let at = cx.location(call);
    cx.report(&COMPOSABLE, at, format!("Use `{ds}` from the design system instead of Material's `{}`", method.name));
}

fn applicable_constructor_types(&self) -> &'static [&'static str] {
    &["android.app.AlertDialog.Builder", "androidx.appcompat.app.AlertDialog.Builder"]
}

fn visit_constructor(&self, cx: &mut JavaContext, call: u32, _constructor: &Method) {
    let at = cx.call_location(call, true);
    cx.report(&DIALOG, at, "Use `DsDialog` instead of `AlertDialog.Builder`");
}
```

The one change of substance: lint names a top-level function's file facade (`ButtonKt`) as its
class, greenlight its package, so the port asks the package for a top-level function and the
class for a member (`Toolbox().Text(…)` on a class of `androidx.compose.material3`, reported by
both). The design system's own `Text`, a member `Button` of another class and a call the resolver
cannot resolve are not reported, as in lint.

**A class and its annotations, detekt-shaped: "no `init` blocks in classes with an `@Inject`
constructor"** (`examples/ported/no_init_with_inject.rs`):

```kotlin
private val injectAnnotations: List<String> by config(listOf("javax.inject.Inject", "jakarta.inject.Inject"))

override fun visitClassInitializer(initializer: KtClassInitializer) {
    super.visitClassInitializer(initializer)
    val klass = initializer.containingClassOrObject as? KtClass ?: return
    val constructors = listOfNotNull(klass.primaryConstructor) + klass.secondaryConstructors
    val injected = constructors.any { ctor ->
        ctor.annotationEntries.any { entry ->
            bindingContext[BindingContext.ANNOTATION, entry]?.fqName?.asString() in injectAnnotations
        }
    }
    if (injected) {
        report(CodeSmell(issue, Entity.from(initializer),
            "`${klass.name}` has an `@Inject` constructor: move the work of its `init` block out of construction."))
    }
}
```

```rust
fn configure(&mut self, cfg: &RuleConfig) {
    self.inject_annotations = cfg.list("injectAnnotations", DEFAULT_ANNOTATIONS);
}

fn visit_class_initializer(&self, cx: &mut RuleContext, initializer: u32) {
    let f = cx.file();
    let Some(class) = f.tree.ancestor(initializer, &[K::Class, K::ObjectDeclaration]) else { return };
    if f.tree.k(class) != K::Class {
        return;
    }
    let constructors: Vec<u32> = f.tree.child(class, K::PrimaryConstructor).into_iter()
        .chain(psi::members(f, class).filter(|&m| f.tree.k(m) == K::SecondaryConstructor)).collect();
    let injected = constructors.iter().any(|&ctor| self.inject_annotations.iter().any(|a| cx.has_annotation(ctor, a) == Some(true)));
    if injected {
        let name = f.name(class).map(|n| String::from_utf8_lossy(n).into_owned()).unwrap_or_default();
        cx.report(Finding::new(Entity::from(initializer), format!("`{name}` has an `@Inject` constructor: move the work of its `init` block out of construction.")));
    }
}
```

`injectAnnotations` is read from `team-rules: NoInitBlockWithInject:` in the detekt-style
configuration, as detekt reads it. An `@Inject` of another package, an injected field, a class
without an injected constructor and an `object` are not reported.

**An XML attribute, lint-shaped: "use semantic theme colour tokens, not raw palette colours"**
(`examples/ported/semantic_colors.rs`):

```kotlin
override fun appliesTo(folderType: ResourceFolderType) = folderType in setOf(LAYOUT, DRAWABLE, VALUES, COLOR)

override fun getApplicableAttributes() = COLOR_ATTRIBUTES

override fun visitAttribute(context: XmlContext, attribute: Attr) {
    if (attribute.namespaceURI == TOOLS_URI) return
    val palette = paletteName(attribute.value) ?: return
    context.report(ISSUE, attribute, context.getValueLocation(attribute),
        "Use a semantic colour token (`?attr/…`) instead of the palette colour `@color/$palette`")
}

override fun getApplicableElements() = listOf(TAG_ITEM)

override fun visitElement(context: XmlContext, element: Element) {
    if (context.resourceFolderType != ResourceFolderType.VALUES) return
    val name = element.getAttribute(ATTR_NAME).substringAfter(':')
    if (name !in COLOR_ATTRIBUTES) return
    val palette = paletteName(element.textContent.trim()) ?: return
    context.report(ISSUE, element, context.getLocation(element), "Use a semantic colour token …")
}
```

```rust
fn applies_to(&self) -> &'static [XmlKind] {
    &[XmlKind::Layout, XmlKind::Drawable, XmlKind::Values, XmlKind::Color]
}

fn applicable_attributes(&self) -> &'static [&'static str] {
    COLOR_ATTRIBUTES
}

fn visit_attribute(&self, cx: &mut XmlContext, element: u32, attribute: &Attr) {
    let f = cx.file();
    if f.attr_ns_uri(element, attribute) == Some(TOOLS_URI) {
        return;
    }
    let value = f.value(attribute);
    let Some(palette) = palette_name(std::str::from_utf8(&value).unwrap_or("")) else { return };
    let at = cx.value_location(element, attribute);
    cx.report(&ISSUE, at, message(palette));
}

fn applicable_elements(&self) -> &'static [&'static str] {
    &["item"]
}

fn visit_element(&self, cx: &mut XmlContext, element: u32) {
    if cx.folder_type() != XmlKind::Values {
        return;
    }
    let f = cx.file();
    let name = f.attr_str(element, b"name").map(|n| String::from_utf8_lossy(n).into_owned()).unwrap_or_default();
    if !COLOR_ATTRIBUTES.contains(&name.rsplit(':').next().unwrap_or("")) {
        return;
    }
    let text = String::from_utf8_lossy(&f.text_content(element)).into_owned();
    let Some(palette) = palette_name(text.trim()) else { return };
    let at = cx.element_location(element);
    cx.report(&ISSUE, at, message(palette));
}
```

**A dependency declaration, lint-shaped: "this library is for the samples only"**
(`examples/ported/sample_only_dependency.rs`):

```kotlin
override fun checkDslPropertyAssignment(
    context: GradleContext, property: String, value: String, parent: String,
    parentParent: String?, propertyCookie: Any, valueCookie: Any, statementCookie: Any,
) {
    if (parent != "dependencies") return
    if (value !in SAMPLE_ONLY) return
    val root = context.client.getRootDir() ?: return
    val path = context.file.toRelativeString(root).replace(File.separatorChar, '/')
    if (path.startsWith("samples/")) return
    context.report(ISSUE, valueCookie, context.getLocation(valueCookie),
        "`$value` is for the samples only: declare it in a module under `samples/`")
}
```

```rust
fn wants_gradle_dependencies(&self) -> bool {
    true
}

fn check_dsl_property_assignment(&self, cx: &mut GradleContext, dep: &GradleDependency) {
    if dep.parent != "dependencies" || !SAMPLE_ONLY.contains(&dep.value) {
        return;
    }
    if dep.path.starts_with("samples/") {
        return;
    }
    let at = cx.value_location(dep);
    cx.report(&ISSUE, at, format!("`{}` is for the samples only: declare it in a module under `samples/`", dep.value));
}
```

On `tests/fixtures/ported-gradle` it reports `app`'s two declarations at their values, and not
`samples/demo`'s, not the one under `//noinspection SampleOnlyDependency`, not the one in
`constraints { }`, not the string coordinate (lint's `value` is then the string), and nothing of
the Groovy `legacy/build.gradle`.
### Scaffolding a port from Kotlin detector source

`lint_scaffold` is an offline developer tool (a cargo example: `greenlight check` never runs it and
it needs no JVM) that removes the repetitive part of a port. It reads a local Kotlin `IssueRegistry`
and detector sources and writes a reviewable inventory plus Rust starters for `greenlight::api::lint`:

```bash
cargo run --example lint_scaffold -- --out scaffold-out path/to/lint-checks/src/main/kotlin
```

Each path is a Kotlin file or a directory. Nothing is written into the scanned sources: `--out` may
not be a scanned directory (for a file path, the directory that holds it) or lie inside one, and the
tool then refuses and creates nothing; a directory above the scanned ones is allowed. It emits:

- `INVENTORY.md` and `inventory.json`: per issue the id, descriptions, category, priority, severity
  (`FATAL` becomes `Severity::Error`, as in the table above), enabled by default, detector, scope,
  overridden callbacks and where it is registered, with `file:line:column` throughout;
- one `<detector>.rs` per detector of a supported shape, a method visitor (`getApplicableMethodNames`,
  `visitMethodCall`) or an XML attribute visitor (`getApplicableAttributes`, `visitAttribute`): the
  `Issue` statics, `issues()` and the `applicable_*` lists filled from literals, and hook bodies that
  report nothing, each with the original Kotlin beside a `TODO(port)`.

Descriptions are copied as written (an explicit `.trimIndent()` or `.trimMargin()` is applied; lint
also trims on read, which greenlight's reports do not show). A value that is not a literal the tool
can read with certainty (a constant from another module, a function call) is listed under
**Unresolved** in the inventory and becomes a `compile_error!` naming the place in the starter, so a
guess cannot compile into a wrong value. A name is read only when Kotlin's own lookup (the enclosing
classes, the file's explicit imports, its package, then star imports) ends at one declaration in
the given sources; a constant that may come from a supertype, from an import the sources do not
contain, or from two equally ranked declarations is unresolved. Everything else is listed under
**Unsupported** and gets no Rust: Java and Groovy files (listed, never read), UAST handlers,
class-file and Gradle scanners, `applicableSuperClasses`, a delegated scanner (`: Scanner by x`), a
callback overridden twice, and so on. A quick fix (`LintFix`) is listed under Unsupported too, but
it does not hold the starter back: the starter is still written and reports without a fix.

An XML attribute starter's `applies_to` follows the detector's scopes: lint visits the manifest for a
scope that includes it (`Scope.MANIFEST`, `MANIFEST_SCOPE`) whatever `appliesTo` says, so the starter
adds `XmlKind::Manifest` (and lists it alone for a manifest-only scope); issues of one detector that
disagree about the manifest are unresolved. Where `appliesTo` is not overridden and the base class's
default is only a guess for greenlight's, that is a note in the inventory as well as a comment. An
argument that lint's `Issue.create` overload defaults (`category` `CORRECTNESS`, `priority` 5,
`severity` `WARNING`, read from lint-api's bytecode) and the source leaves out is carried and marked
as defaulted.

The output is a starting point: port the hook bodies by hand, review them, and activate the result
explicitly (`registry.checks.push(detector(…))` in a rule crate). The tool never registers anything,
never touches the lint hand-off and never disables the original detector. `tests/lint_scaffold.rs`
keeps a sample with several ids per detector, an unsupported shape and unresolved constants
(`tests/fixtures/lint-scaffold`), and `tests/lint_scaffold_starters.rs` compiles its golden starters
with warnings denied. Validate the finished port as below.

### Checking a port: parity for custom ids

A port is verified the way greenlight's own rules are: run the original once through the real tool,
keep its report, and compare.

1. Run the original jar on a fixture or on the project, for its ids only (section 4 has the
   commands): lint's XML report, or detekt's checkstyle report.
2. Compare, with the `greenlight` your rule crate builds (or `greenlight … --plugin LIB`):

   ```bash
   cargo run --release --example ported_greenlight -- parity tests/fixtures/ported --custom \
       --lint-report tests/fixtures/ported/lint-results.xml --examples
   cargo run --release --example ported_greenlight -- parity tests/fixtures/ported --custom \
       --detekt-report tests/fixtures/ported/detekt-results.xml --examples
   ```

   `--custom` compares the rules that are not greenlight's own and are on (those of `--rules`
   packs, `--plugin` libraries and the crate's `cli::run_with`): lint issues with the lint report,
   the others with the detekt report; `--only` narrows it further. The table shows, per id, the
   findings both report, those missed and the extras, with `--examples` for the places that
   differ; the exit status is 0 when nothing is missed and nothing is extra. Extras must be zero.
3. For a scaffolded port, use a real Android Lint XML report (lint's own `lint-results.xml`) of
   the original detector over two inputs: a file where it must report, the positive case, and a
   file where it must report nothing, the clean case. The positive case shows no missed finding;
   the clean case shows no extra, so an over-eager port fails there. Both can sit in one project:
   the clean file has no rows in the report, and every finding greenlight adds there is an extra.
   For the scaffolded detector `MyDetector` with ids `MyId` and `MyOtherId`, from the crate that
   registers the port:

   ```bash
   cargo run --release --example ported_greenlight -- parity path/to/project --custom \
       --lint-report path/to/lint-results.xml --only MyId,MyOtherId --examples
   ```
4. Keep the ids: the port's findings then match the original's baseline entries
   (`greenlight baseline --import lint-baseline.xml`), and the JVM run of section 4 can drop the
   ported ids.

The two reports in `tests/fixtures/ported` are written by hand from the original code (there is no
jar of it to run); with a real detector, use the real tool's report. A lint detector with a
`LintDetectorTest` suite has better fixtures already: its test cases, exported as below.

### Exporting lint-tests cases: parity from a detector's own tests

A detector's `LintDetectorTest` suite (`com.android.tools.lint:lint-tests`:
`lint().files(kotlin(…), xml(…)).run().expect(…)`) holds its regression cases: the positives,
the clean neighbours, the suppressions. An adapter in `tools/lint/test-export/adapter/` exports
each case as a directory `greenlight parity --custom` can run on, and
`tools/lint/parity-cases.sh` runs parity over them. Nothing is recreated by hand, and the
expected findings stay those of the original test run.

**How a case is captured.** The adapter's task is lint-tests' own `TestLintTask` with `run()`
extended; every DSL method behaves as before. When the export is on, a run:

- copies the projects lint analyses in the default test mode (`TestMode.DEFAULT`), through lint's
  own `listener(…)` hook, while lint-tests still has them on disk: exactly the files lint saw,
  with their relative paths, one directory per module, including what lint-tests adds (a default
  `AndroidManifest.xml`, `project.properties` for dependencies);
- writes lint's report of that run: `TestLintResult.checkXmlReport`, lint's own XmlReporter over
  the default mode's incidents, which are the ones `expect(…)` compares. Findings are never read
  from the `expect("…")` text, and a test's other assertions are unchanged;
- records whether the test then passed: for a `LintDetectorTest`, the outcome of the whole test
  (`runBare`: `setUp`, the test, `tearDown`), so a failing `tearDown` makes it `failed`. A case
  whose test failed, or did not finish, is exported but never compared.

Without the system property `greenlight.lintExport` the adapter does nothing: no copy, no report,
no file written, and the suite runs as lint-tests' own.

**Using it in a suite.** Add the two files of `tools/lint/test-export/adapter/greenlight/lintexport/`
to the test sources of the module holding the detectors (they need only lint-tests and JUnit 4,
both already there), then make one change:

- a `LintDetectorTest`: extend `greenlight.lintexport.GreenlightLintDetectorTest` instead (one
  line, or once in the suite's own base class). Its `lint()` is `LintDetectorTest.lint()` on the
  exporting task, and a `super.lint()` chain in an override keeps working.
- a JUnit 4 test that calls `TestLintTask.lint()` itself: call `GreenlightLintExport.lint()`
  instead, and add `@get:Rule val export = GreenlightLintExport.rule()`, which names the cases
  and records the outcome. Without the rule, cases are exported under `unknown/` with
  `"test": "unknown"` and never compared.

Then pass the export directory to the test task, only when asked for:

```kotlin
// build.gradle.kts of the module with the lint tests
tasks.test {
    val export = providers.gradleProperty("greenlightLintExport").orNull
    if (export != null) {
        val dir = file(export)
        systemProperty("greenlight.lintExport", dir.absolutePath)
        outputs.upToDateWhen { false }
        doFirst { delete(dir) } // an export is a whole run: no case of an earlier one lingers
    }
}
```

```bash
./gradlew :lint-checks:test -PgreenlightLintExport=build/greenlight-lint-export
```

Export when preparing or refreshing a port's fixtures, not on every build. Keep the export where
nothing scans it as source: under `build/` (greenlight reads no build output) or outside the
project. Commit it only if the port's own tests are to run on it, as fixtures under
`tests/fixtures/` (a fixture is then a copy, refreshed by exporting again). Normal `greenlight
check` runs never read it.

**Layout.** One directory per run of a lint task:

```
EXPORT_DIR/
  <test class, qualified>/<test method>[-<n>]/   -2, -3, … for a test's second and later runs;
                                                 a character outside A-Za-z0-9._$- in a name is ~<hex>~
    case.json          the manifest
    tree/              what lint analysed: one directory per module, by lint-tests' names
      app/             (a single files(…) project is named "app")
        AndroidManifest.xml
        src/test/pkg/test.kt
        …
    lint-results.xml   lint's XML report of the run; for a clean case, an <issues> with none
```

**Manifest** (`case.json`, written one key per line in this order):

| key | value |
| --- | --- |
| `format` | `1`, the version of this layout |
| `case` | the directory's name under `EXPORT_DIR`: `<class>/<method>[-<n>]` |
| `lintTests` | the lint-tests version that ran the case (from its jar's name), or `null` |
| `status` | `findings`, `clean` or `unsupported` (below) |
| `test` | `passed`, `failed`, `pending` (the test did not finish) or `unknown` (no outcome recorded) |
| `reasons` | why the case is `unsupported`, each `code: detail`; empty otherwise |
| `issues` | the ids the task checked (its `issues(…)` / `getIssues()`): what the case can verify |
| `findings` | lint's findings by id, `{"Id": count}`; `{}` when clean |
| `root` | the directory to run greenlight on, relative to the case: `tree/<module>` |
| `report` | `lint-results.xml`, or `null` when lint wrote none |
| `modules` | the module directories under `tree/` |
| `removableOptions` | (opt-in, when `greenlight.lintExport.validateOptions=true`) task options whose removal produced an identical reference rerun (same issue IDs, locations, messages and severities) |
| `retainedOptions` | (opt-in) task options whose removal failed or changed the reference findings, with why |
| `eligibleAfterOptionRemoval` | (opt-in) `true` when removing `removableOptions` leaves no other unsupported reason |
| `files` | every file under `tree/`, relative to it |

A case's statuses:

- `findings`: supported; lint reported at least one finding. `lint-results.xml` lists them.
- `clean`: supported; lint reported nothing. The report is there and empty, so a clean case is
  compared like any other (an extra finding fails it), and a case that was never exported has no
  directory at all: the two cannot be confused.
- `unsupported`: kept, with its tree and report when there are any, and never compared. `reasons`
  says why, one or more of:

| code | the case |
| --- | --- |
| `java-source` | has a `.java` file: greenlight does not parse Java, and will not |
| `groovy` | has a `.gradle` or `.groovy` file: greenlight does not parse Groovy, and will not |
| `gradle-model` | has a Gradle build file (`gradle(…)`, `kts(…)` build scripts): lint-tests builds a mocked Gradle model from it that greenlight does not have |
| `compiled` | has compiled or binary-library input: `compiled(…)`, `bytecode(…)`, `jar(…)`, `klib(…)`, a Maven library, `.class`/`.jar`/`.aar`/`.dex` files |
| `generated-stub` | has class stubs lint-tests generates |
| `binary`, `file-type` | has a binary file (`image(…)`, …) or a file of a type greenlight is not known to read as lint does |
| `classpath` | has a `.classpath` file |
| `multi-module` | has more than one project (`projects(…)` with dependencies): the tree keeps them, but greenlight's lint command-line layout is one module |
| `test-mode` | does not run `TestMode.DEFAULT` (`testModes(…)` without it, `skipTestModes(DEFAULT)`): the default mode's results are the ones exported |
| `incremental` | runs `incremental(…)` / `isolated(…)`: lint analysed one file, greenlight analyses the tree |
| `lint-config` | configures lint beyond the files: `baseline(…)`, `overrideConfig(…)`, `configureOption(…)`/`configureOptions(…)`, `customScope(…)`, `configureDriver(…)`, `variant(…)`, `vital(true)`; and every other setting that can change what lint reports, found by comparing the task with a fresh `TestLintTask` field by field: `allowCompilationErrors()`, `forceSymbolResolutionErrors()`, `sdkHome(…)`, `requireCompileSdk()`, `allowMissingSdk()`, `javaLanguageLevel(…)`, `kotlinLanguageLevel(…)`, `platforms(…)`, `desugaring(…)`, `customRules(…)`, `allowExceptions(…)`, `allowDuplicates()`, `allowKotlinClassStubs(…)`, `ignoreUnknownGradleConstructs()`, `useTestProjectImplementation(…)`, … (only settings that change what is checked or reported count: not `checkMessage(…)`, `textFormat(…)` and the like, which concern the test's own output) |
| `custom-client` | uses `clientFactory(…)` / `client(…)`: a client of the test's own may report differently |
| `multi-run` | uses `multi()`, whose runs are copies of the task the export does not see |
| `path-outside-root` | the report names a file outside `root` |
| `lint-error`, `no-capture`, `export-error` | lint threw, did not run in the default mode, or the export itself failed |

A `lint.xml` among a test's files is part of the tree, and greenlight reads it as lint did.

**Opt-in differential option validation (migration diagnostic).** By default, every non-default task setting (`allowMissingSdk()`, `allowCompilationErrors()`, `allowDuplicates()`, `reportFrom()`, …) marks the case `unsupported` and flags are never dropped silently. When migrating an existing suite, pass `-Dgreenlight.lintExport.validateOptions=true` (in the demo, `-PgreenlightLintExportValidateOptions=true` or `tools/lint/test-export/export.sh --validate-options`): for each unsupported case with changed task settings, the adapter runs a reference `TestLintTask` rerun in `TestMode.DEFAULT` with each candidate option reset to lint-tests' default and compares the XML findings across issue IDs, locations (file, line, column), messages, severities and duplicate counts. The case remains `unsupported` (never counted as a pass), and its manifest records `removableOptions`, `retainedOptions`, and `eligibleAfterOptionRemoval`. Pass `--diagnose` to `tools/lint/parity-cases.sh` to print the migration summary alongside the normal verdicts.

**Paths.** lint-tests writes a report's paths relative to the project it reports from; with one
module that is `tree/<module>`, the `root` greenlight runs on, so the report's file, line and
column are those greenlight reports on the tree, and the adapter checks that every path names a
file there. lint-tests' default project is lint's command-line layout (an `AndroidManifest.xml` at
the module's root, sources under `src/`): greenlight treats it as such, so `src/test/pkg/…` is an
ordinary source folder, as it is for lint. A finding the test suppresses (`@SuppressLint`,
`tools:ignore`, `//noinspection`) is in neither lint's report nor, if the port honours the same
suppression, greenlight's: the case checks the suppression by passing.

**Comparing.** With the greenlight that has the port (the binary your rule crate builds, a
`greenlight` with a plugin, or `cargo run` of an example):

```bash
tools/lint/parity-cases.sh EXPORT_DIR -- ./target/release/my_greenlight
# a plugin: options for greenlight go after --with, and are put after each subcommand it runs
tools/lint/parity-cases.sh EXPORT_DIR -- greenlight --with --plugin target/release/libmy_rules.so
# one migrated issue: only the cases whose test checks it, compared for it alone
tools/lint/parity-cases.sh --issue DesignSystemComposable EXPORT_DIR -- ./target/release/my_greenlight
# one case
tools/lint/parity-cases.sh --case '*DesignSystemDetectorTest/testMaterialButton' EXPORT_DIR -- ./target/release/my_greenlight
```

(`greenlight --plugin LIB parity …` is not a command: greenlight takes `--plugin` and `--rules`
after the subcommand, so the driver cannot put them in front. A `GREENLIGHT` with them in front
exits 2 with that hint.)

The script does not take parity's exit status on trust: parity compares only the rules the port
has, so for a port that lacks an issue it reports "0 rules compared" and exits 0. For each selected
case that is supported and whose test passed, it checks the export, then runs `greenlight` and reads
what it printed. A case is `PASS` only if **all** of this holds:

1. the manifest is whole: `root` (`tree/<module>`) and `report` are set and exist, no path leaves
   the case, and every file of `files` exists under `tree/`;
2. lint's report agrees with the manifest: it ends with its closing `</issues>`, its `<issue>`
   elements per id are exactly the manifest's `findings` counts, and a `clean` case has none;
3. the port has every issue id the case checks (the manifest's `issues` and `findings` ids; with
   `--issue`, that id alone) as an implemented rule (`GREENLIGHT rules --json`);
4. `GREENLIGHT check <root> --only IDS --stats` analysed at least as many files of the tree as the
   manifest lists under that root (`.kt`, `.kts`, `.xml`), with those rules on: a wrong or empty
   `root` cannot give a clean case a vacuous pass;
5. `GREENLIGHT parity <root> --custom --only IDS --lint-report <report> --json` reproduced every
   finding of the manifest: `matched` equals the manifest's total for those ids, with nothing
   missed and nothing extra, and each id with findings is in parity's table, implemented, and
   exact, so its columns, messages and severities equal lint's too (parity's own exit status
   ignores those).

The others are listed, never counted as passed:

| word | the case |
| --- | --- |
| `FAIL` | was compared and is not the same (with the reasons, and parity's table) |
| `NOT-PORTED` | the port has no rule for an id the case checks (a migrated detector run on the whole export, a misspelled id): nothing is compared |
| `UNSUPPORTED` | the export says greenlight cannot take it, with its reasons |
| `UNVERIFIED` | its test did not pass, so lint's findings are not the suite's |
| `ERROR` | the export is inconsistent (items 1 and 2 above) or greenlight's output cannot be read: nothing was compared |

Exit status: **0** when at least one case was compared and passed and no selected case is `FAIL`,
`NOT-PORTED` or `UNVERIFIED` (nor, with `--strict`, `UNSUPPORTED`); **1** when a selected case is
one of those, or none was compared (an `--issue` that no case checks, or that the port lacks, is
"no case compared"); **2** on a usage error (an unknown or empty option value, no `EXPORT_DIR`, no
greenlight command), an `ERROR` case, or when greenlight itself fails (`rules --json` too) or prints
what the script cannot read. Restrict a run to the ids the port has with `--issue ID`; there is no
other way to leave a case out.

**The demonstration.** `tools/lint/test-export/demo/` holds two detectors, the originals of
`examples/ported/design_system.rs` and `examples/ported/semantic_colors.rs`, with their lint-tests
suites. Together they have a case of each kind the issue asks for:

| case | what it shows |
| --- | --- |
| `DesignSystemDetectorTest/testMaterialButton`, `Junit4StyleTest/…` | Kotlin findings (the latter through `GreenlightLintExport.lint()` and `.rule()`, the JUnit 4 path) |
| `SemanticColorDetectorTest/testPaletteColours` | XML findings: `xml(…)` resources, a layout attribute and a `values` item |
| `…/testSuppressLint`, `…/testToolsIgnore` | a suppressed finding (`@SuppressLint`, `tools:ignore`): clean in both tools only if the port honours it. Each has a twin (`…TwinReports`) that suppresses another id, so the same code is reported: the port does report what the suppression hides |
| `…/testDesignSystemButtonIsClean`, `…/testDesignSystemTextIsClean` | a same-named unrelated method: the design system's own top-level `Button` and `Text`, the names and arguments of Material's, in another package. The broken port reports the `Button` call and fails the case; the `Text` twin is the same check for `Text`, which the broken port does not report at all, so only the `Button` case catches it |
| `…/testMaterialMemberCalls` | member calls on classes of Material's package declared in the sources: on a constructor call, an object, a typed local, an inferred one, a property and a companion. Reported by the good port (each location starts at the receiver, as lint's does); the broken port misses the `Text` ones |
| `…/testSemanticTokensAreClean`, `…/testSameNamedMemberMethodsAreClean` | clean cases. The member-method one (`toolkit.Button(…)`, `toolkit.Text(…)` on a class of `test.pkg`) is clean for the good port, which checks the method's class; the broken port, which does not, reports `toolkit.Button(…)` and fails it |
| `…/testJavaCaller` and `UnsupportedCasesTest/…` | exported, listed as unsupported, never compared (below) |

A call written with its full package name (`androidx.compose.material3.Button(…)`) is not a
case: the driver runs greenlight without a classpath, and without one greenlight does not resolve
it (docs/KNOWN-GAPS.md, "Ported detectors"), so the case would fail for every port, not for the
port's fault.

`tools/lint/test-export/export.sh` exports the demo (Gradle 8, a JDK 17, `ANDROID_HOME`;
lint-tests 32.6.0-alpha02, lint 9.6, the version of greenlight's lint oracles, fetched by Gradle
and checked against the sha256 sums of its `gradle/verification-metadata.xml`):

```bash
ANDROID_HOME=~/Library/Android/sdk tools/lint/test-export/export.sh
cargo build --release --example ported_greenlight
tools/lint/parity-cases.sh tools/lint/test-export/demo/build/greenlight-lint-export \
    -- ./target/release/examples/ported_greenlight
# one migrated issue id: only the cases whose test checks it, compared for it alone
tools/lint/parity-cases.sh --issue SemanticColorToken tools/lint/test-export/demo/build/greenlight-lint-export \
    -- ./target/release/examples/ported_greenlight
```

```
PASS         com.example.lint.DesignSystemDetectorTest/testDesignSystemButtonIsClean (clean)
…
UNSUPPORTED  com.example.lint.DesignSystemDetectorTest/testJavaCaller: ["java-source: app/src/test/pkg/Screen.java (greenlight does not parse Java)"]
…
28 cases: 12 compared, 12 passed, 0 failed, 16 unsupported, 0 unverified, 0 not ported, 0 errors
```

**A broken port fails.** `examples/broken_ported_greenlight.rs` is a greenlight whose design-system
port is deliberately wrong (it does not report `Text`, and does not check that a called `Button`
is Material's). It carries both of the detector's issues, so its cases are compared. Run through
the same driver it fails the positive cases on the missed `Text` findings (top-level and member
calls) and the clean cases calling the design system's own `Button` and another class's member
`Button` on the extra ones, and lists the four semantic-colour cases, whose
issue it does not have, as `NOT-PORTED`, not as passes: the script exits 1. It exists for the test
below: do not load or copy it.

**Keeping the comparison covered without the JVM.** `tests/fixtures/lint-tests-export` is a
committed export of the demo, and `tests/lint_tests_export.rs` runs the real driver over it in
`cargo test` for both ports: the good one passes every compared case, the broken one fails on a
missed and on an extra finding, a port that lacks an issue (the broken one has no
`SemanticColorToken`; an id misspelled in a copy of the export) is `NOT-PORTED`, never a pass, an
unsupported case is never counted as passed (alone it exits 1; `--strict` fails on it), `--issue`
selects one id's cases, `--with --plugin` runs the example plugin through the driver, and damaged
copies of the export (a cut, emptied or inconsistent report, a missing or wrong `root`, a missing
file, a changed message) are an `ERROR` or a `FAIL`, never a pass. Nothing there starts a JVM, and
`greenlight check` never reads the directory. The expected results are not written by hand:
refresh the directory from a real lint-tests run, on demand, with

```bash
ANDROID_HOME=~/Library/Android/sdk tools/lint/test-export/refresh-fixtures.sh
git diff tests/fixtures/lint-tests-export   # review, then cargo test --test lint_tests_export
```

**What the adapter itself guarantees** (`demo/src/test/kotlin/com/example/lint/AdapterTest.kt`, run by the demo's ordinary `gradle test`, which needs no export directory): the recorded outcome is the test's real one, a failing `tearDown` included; each setting of the task that changes lint's results makes the case `unsupported`, a fresh task none; no two cases share a directory: characters outside `A-Za-z0-9._$-` in a test name are encoded (`~hex~`), so `test[a b]` and `test[a_b]` differ, and a case whose directory another case (or a name differing only by case, or the second run of a test named like a first, `foo-2`) already holds throws an `IllegalStateException` that fails the test, rather than overwrite.

**What is unsupported.** Detection exists for each code of the table above; the demo exercises
these (`UnsupportedCasesTest` and the Java case: each is exported with its reason, and listed as
`UNSUPPORTED`, never as passed, by the driver):

| tested | not tested (detection written, no case triggers it) |
| --- | --- |
| `java-source`, `multi-module` (its tree keeps `tree/app` and `tree/lib`, and `modules` lists both), `path-outside-root`, `compiled` (`jar(…)`), `binary` (`image(…)`; the file also gets `file-type`), `test-mode` (a suite without `TestMode.DEFAULT`; lint-tests then runs no default mode, so `no-capture` comes with it), `lint-config` (`overrideConfig`, and the settings found by comparing the task: `allowMissingSdk`, `allowCompilationErrors`, `kotlinLanguageLevel`, `allowDuplicates`, `reportFrom`) | `groovy`, `gradle-model`, `generated-stub`, `classpath`, `incremental`, `custom-client`, `multi-run`, `lint-error`, `export-error`; the other `lint-config` calls (`baseline`, `configureOption`, …, and the remaining settings of the table) and `compiled` forms (`bytecode`, Maven libraries) |

Several modules are kept, not compared: comparing needs a root greenlight reads as several modules,
and the report's `../<module>/…` paths rewritten to it. Gradle-model cases and compiled inputs are
not supported either. Greenlight does not parse Java or Groovy, and a case with either stays
`unsupported`.
