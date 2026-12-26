# Running a project's detekt rules from their Kotlin source (`src/rulesrc/`)

Design of v0.3.0's source-rule execution (`docs/V030-PLAN.md` section 6, WP05-11, 13, 14), built
on v0.2.4's inventory. E0 (`v030/e0-interfaces`) froze the interfaces below in code; five work
packages fill them concurrently. This document is the contract: when the code and this document
disagree, fix one of them in the same change.

## 1. What it does

```toml
[detekt]
rule-sources = ["shared/detekt-rules"]   # Gradle module dir or a source root inside one
require-rule-sources = false             # true: exit 2 if an active source rule does not run
rule-sources-off = []                    # rule ids greenlight leaves to detekt
```

greenlight reads each module's `.kt` sources (v0.2.4: `discover`, `index`), finds its providers and
rules for both API generations (2.x `dev.detekt.api`, 1.x `io.gitlab.arturbosch.detekt.api`),
lowers them to an IR, admits or refuses each rule whole, compiles the module to bytecode,
and runs every admitted, configured-on
rule in-process over a view of greenlight's tree that is exact with the Kotlin compiler's PSI.
Each finding carries detekt's line, column, message and baseline signature.

Scope (binding for v0.3.0; it widens plan 6.3):

- **In:** `.kt` and `.kts` files checked; the main run and every `[[detekt.sets]]` run; both API
  generations (2.x verified on alpha.5 and alpha.7, 1.x on 1.23.8 behind its own gate).
- **Refused** (never run, always named): type-resolved rules, whitespace / comment / KDoc
  navigation, `AutoCorrectable` and PSI factories, published rule jars without sources.
- **Run until reached:** a PSI mutation (`delete`, `replace`, `addModifier`, a `modifiedText`
  write, …) is admitted and stops the rule where it runs. `autoCorrect` is `false` (detekt runs
  without `--auto-correct`: config probe `CfgAutoCorrect`, every release), so a fix behind
  `if (autoCorrect)` never runs and the rule reports exactly (`autocorrect-guarded`).

Never over-report:

1. A refused rule never runs.
2. A source rule skips a file with syntax errors (`PsiView::has_errors`: an error node in
   greenlight's tree, or a token the compiler rejects), and `check` notes once how many files
   were skipped so and the first by path (`Session::notes`).
3. A runtime stop (an exception the JVM would throw, a budget, an unsupported value met at run
   time) drops **all** findings of that rule for the whole run, every file and every
   `[[detekt.sets]]` run, and warns once.

Admission is decided over the call graph reachable from the rule's entry points, by name and
arity, narrowed by the receiver's class where lowering proves it (section 5.1). Values carry
their run-time PSI class and evaluation dispatches on it; a call is refused where Kotlin's static
dispatch could pick differently (`static-dispatch`). Strings and offsets are UTF-16, as on the
JVM.

## 2. Module layout and owners

| File | Owner | What |
|---|---|---|
| `mod.rs` | shared (P-detekt for status text) | `RuleSources`, `Status`, `attach`, renderers, `RuleSources::admit` |
| `spec.rs` | shared, additive only | v0.2.4 specs; E0 added `RefusalKind`, `Refusal`, `Admission`, `Stop`, `StopKind`, `Budget(s)`, `BUDGETS`, `ApiGen::{ALL, api_package, intellij_psi_package}` |
| `index.rs`, `discover.rs`, `handoff.rs` | v0.2.4 (P-lower may add) | source index, discovery (`discover_indexed` added in E0), hand-off |
| `ir.rs` | P-lower | arena IR, complete for the language subset; changes by section 11 only |
| `lower.rs`, `admit.rs`, `load.rs` | P-lower | lowering, admission (`LANGUAGE` rows), per-run loading |
| `allow.rs` | P-eval | the one builtin `Table`, `Row`, `Args`, `BuiltinFn`, `Host`, `BuiltinClass`, `HostClass`, `LangRow`, `tables()` |
| `bytecode.rs`, `value.rs`, `eval.rs` | P-eval | values (`KStr`, collections, closures, `Unwind`), `Interp`, `RuleVisitor` |
| `stdlib/**` | P-stdlib | Kotlin stdlib / JDK rows (`stdlib::register`) |
| `psi/**` | P-psi | `PsiView`, `Utf16Map`, classes, tokens, members, walker, `dump --psi-members`; `gen.rs` generated |
| `detekt/**`, `run.rs` | P-detekt | detekt API shim (both generations), engine integration |
| `tools/rulesrc/` | maintainers | oracle toolchain (pinned jars, member dump, probes, `oracle.sh`, `gen-rust.py`) |

Every rulesrc submodule may carry `#![allow(dead_code)]` while its package is in flight.

## 3. Data flow

```
[detekt] rule-sources
  attach(cfg, registry)                       every detekt run (main and [[detekt.sets]])
    cfg.rulesrc_session.loaded(cfg)           once per run (Session shared with the sets' configs)
      load::load(root, dirs)
        discover::discover_indexed            Inventory + ModuleIndex per module (one parse)
        lower::lower(gen, &index)             Lowered { program: Program (Send + Sync), class_ids }
        admit::admit_provider / admit_rule    Admission + Option<RuleEntry> per rule
    RuleSources::of(inventory, cfg, metas)    activation (v0.2.4)
    RuleSources::admit(&loaded)               if run::EXECUTION: Runs | NotRun(refusal message)
    run::register(cfg, registry, ..)          an Origin::Custom meta per rule (interned: leaked once per
                                              distinct value), a SourceRule per running rule; returns each
                                              rule's merged config -> cfg.rule_source_configs
  engine worker, per file                     SourceRule::file(f, sink)  (.kt and .kts)
    psi::view_for(f, gen)                     PsiView, cached per thread; skip if has_errors()
    eval::Interp::compiled(program, gen, Some(FileCx), module.code.clone())
    Interp::instantiate(entry, config)        fresh instance per file (detekt's semantics)
    detekt::run_rule(interp, rule)            preVisit / visit (psi::visit::accept) / postVisit
    Interp::shared_check()                    a global/object/enum changed: stop; read one that could
                                              change: Session::record_mutable_read (section 6.1)
    run::to_raw(cx, rule, reported)           Raw { off (bytes), node (k_anchor), msg, sig } -> Sink
    on Unwind::Stop                           nothing reported; Session::record_stop(set, id, file, stop)
  Engine::run                                 Session::begin_run(); main run; sets merged;
                                              run::drop_stopped(cfg, metas, findings) (Session::settle first)
  cli check                                   prints cfg.warnings, then Session::warnings()
```

Findings then go through everything detekt findings go through: `@Suppress`, `includes` /
`excludes`, `ignoreAnnotated`, severity, the baseline, `[import]`, every report format.

## 4. Frozen interfaces

"Frozen": other packages compile against the signature today. A package may add items to files
it owns and rows to the table; it changes a frozen signature only by section 11.

### 4.1 Hooks in shared files (E0, done)

- `config.rs`: `Config::rulesrc_session: rulesrc::run::Session`; `detekt_set_config` copies
  `rule_sources`, `rule_sources_off`, `require_rule_sources` and the session handle.
- `engine.rs`: `Engine::new` calls `rulesrc::attach` (v0.2.4); `Engine::run` calls
  `Session::begin_run` first and `run::drop_stopped` after the sets are merged.
- `cli.rs`: `check` prints `Session::warnings()` after `cfg.warnings`; `dump --psi-members FILE`
  prints `psi::dump::psi_members(&f, ApiGen::V2)` (E0: exit 2, "not in this release").

### 4.2 Specs (`spec.rs`)

`RefusalKind` (ids in section 5) with `id()` and `reason()`; `Refusal { kind, construct, loc, via }`
with `message()` (what `rules --sources` prints) and `blocker()` (the inventory column);
`Admission::{Admitted, Refused(Refusal)}`; `Stop { kind, detail, at }`,
`StopKind::{Exception(&'static str), Budget(Budget), Unsupported}`, `Budgets`, `BUDGETS`.
`RefusalKind::NotImplemented` is E0's stub refusal; its reason is `NOT_IN_THIS_RELEASE`.

### 4.3 IR (`ir.rs`)

An arena (`Program { gen, files, syms, exprs, funs, classes, globals, refusals }`) of `u32` ids,
immutable and `Send + Sync` once lowered. Expressions: literals, templates, locals (slots with
depth for closures), `Let` / destructuring / local functions, assignment and compound assignment,
`Get` / `Field` / `Global` / `Object` / `EnumEntry` / `Constant(RowId)`, `Call { callee, recv,
safe, args, type_args }` with `Callee::{Fun, Ext, Method(Sym), Builtin(RowId), Ctor, Invoke}`,
lambdas, callable references, `If`, `When` (subject, guards), `For`, `While` / `do-while`,
`Break` / `Continue` / `Return` with targets (non-local included), `Throw`, binary / logic / unary,
elvis, `!!`, `is`, `as` / `as?`, index. `Body::Refused(RefusalId)` marks what lowering refused.
`RuleEntry { class, factory, visits: [(VisitMethod, FunId)], hooks: [(FileHook, FunId)] }` is what
admission hands to P-detekt. `try` / `catch` has no node: it is refused (`try-catch`).

### Module bytecode

After admission, `load.rs` builds one immutable instruction stream and an entry offset for
each expression in `bytecode.rs`. All workers share the code. Each rule still gets fresh
state for each Kotlin file. Literals, variables, operators, branches, returns and throws use
accumulator instructions. Short-circuit and Elvis branches skip unused operands. Blocks
and tail branches jump to an existing entry, so nested expressions sharing a child do not
duplicate its instructions. Native instructions retain the immutable operands of calls,
property access, loops and other complex operations in the lowered program. Their nested
expressions run through the same evaluator.

The evaluator charges one step per source expression and preserves the source position of
a stop. Refused constructs remain unreachable when their branch is skipped. Bytecode is
private to the running process. There is no generated JVM class, persistent format or new
permission to run code outside the builtin table.

### 4.4 Values (`value.rs`)

`Value::{Unit, Null, Bool, Int(i32), Long, Double, Char(u16), Str(KStr), Psi(PsiId),
ElementType, Class(ClassRef), Obj, List, Set, Map, Pair, Triple, Range, Seq, Fun, Host}`. `KStr`
has UTF-16 semantics (ASCII fast path). Collections keep insertion order. `HostValue` is the trait
of P-psi's and P-detekt's host objects. `Unwind::{Stop, Return, Break, Continue}`; `Res<T>`.
Values are `Rc`-based and never cross threads; one `Interp` per rule per file.

### 4.5 The builtin table (`allow.rs`)

ONE table type drives admission, evaluation and `--source-subset`:

```rust
pub type BuiltinFn = fn(&mut dyn Host, Args<'_>) -> Result<Value, Unwind>;
pub struct Row { source, owner: Owner, name, kind: MemberKind, arity: Arity, params, extension,
                 import, gens: Gens, status: RowStatus, evidence: Evidence, inline, f: BuiltinFn,
                 data: u32, doc }
```

`Owner::{Class(ClassRef), TopLevel(pkg)}`; `RowStatus::{Verified, Unverified, Refused(RefusalKind)}`;
`Source::{Stdlib, Psi, Detekt}`. `Table::global()` registers, in order, `stdlib::register`,
`psi::members::register`, `psi::tokens::register`, `detekt::register`. Lookups: `named`,
`member(class, name, args, gen, is_sub)` (most specific owner), `top_level`. `Host` is what rows
call back (`invoke`, `invoke_with_receiver`, `call_member`, `get_member`, `equals`, `hash`,
`to_kstring`, `compare`, `class_of`, `is_instance`, `is_subclass`, `class_name`, `tick`, `stop`,
`accept`, `default_visit`, `gen`, `file`, `budgets`). Language constructs are `LangRow`s in
`admit::LANGUAGE`. `--source-subset` prints, per table, admitted rows (and pending / refused).

### 4.6 PSI view (`psi/`)

`PsiId = u32` (document order, `KtFile` = 0, leaves included). `PsiView::build(f, gen)`:
structure from `rules::ktlint::psi_ast` (E0 real), `has_errors`, `class(n) -> PsiClass`,
`element_type(n) -> ElementType`, `parent / first_child / last_child / next_sibling /
prev_sibling / all_children / children`, `byte_range`, `text_range` (UTF-16, no BOM), `text`,
`k_node / of_k_node / k_anchor` (the K-tree node for `Raw::node`). `Utf16Map` converts offsets.
`view_for(f, gen)` caches per thread by `FileKey`. `FileCx { f, view }` is what rows see.
`classes.rs`: `PsiClass(u16)` into `gen::CLASSES` (194 classes, both generations, per-generation
ancestors and `accept`), `by_name`, `by_fq` (shaded 1.x IntelliJ prefix accepted),
`is_subclass(gen, a, b)`, `accept_of(gen, c)`. `tokens.rs`: `ElementType(u16)` into
`ELEMENT_TYPES` (index 0 `UNKNOWN`; E0 seed), `Holder`, `by_field`, `token_set`, constant rows.
`members.rs`: `MemberValue`, `PsiMember { owner, name, kind, gens, verified, dump, get }`,
`MEMBERS`, `to_value`, `register`.

### 4.7 Visitor walk (`psi/visit.rs`)

`VisitMethod(u16)` per generation (`VISITORS_V1`: 117, `VISITORS_V2`: 122; index 0 is
`visitElement`), `VisitorInfo { name, param, param_class, default: Default, hand }`,
`Default::{AcceptChildren, Nothing, Delegate(u16)}`. `accept(view, gen, node, host)`,
`dispatch`, `default_visit`: Java's virtual dispatch exactly (override, else default body;
`visitElement` = `acceptChildren`; an override that does not call `super` prunes). E0 implements
it over the view; P-psi proves it once classes are typed. `VisitorHost { call_override, tick }`
is implemented by `eval::RuleVisitor`.

### 4.8 detekt shim (`detekt/`)

`ReportAt::{Element, Name, LineCol, PackageOrFirstDecl}`, `Reported { id, at, signature,
message }`, `ConfigNode { root: Arc<Yaml>, path }` (`node`, `sub`, `get`), `RuleBase` (the host
part of an instance, `HostValue` of class `Rule`), `run_rule(interp, rule) -> Res<Vec<Reported>>`,
`register(table)`. Added by P-detekt (additive): `config_value(node) -> Value` (the `Config` an
instance is made with), `run_rule_on(&mut dyn Host, rule)` (`run_rule` over any host).

What the evaluator must do for the rows (also at the top of `detekt/rows.rs`):

- a host superclass constructor row (`Rule(config, description)` as the superclass call) is
  called with `Args::recv = Some(the Obj under construction)`; it stores the `RuleBase` in
  `Obj::base` and also returns it as `Value::Host`;
- a delegate's `getValue` row is called with `[thisRef, the property's name as Value::Str]`; the
  delegate (`ConfigProperty`) is memoised per instance by the row;
- rows read the instance through `Args::recv` (an `Obj` whose `base` is a `RuleBase`);
- `run_rule` calls `visitCondition` (1.x only), `preVisit`, `visit`, `postVisit` through
  `Host::call_member` by name, so a project override is found first; the defaults are rows of
  `HostClass::Rule`; `super.visitX` defaults are `Host::default_visit` (the evaluator's).

### 4.9 Runner (`run.rs`)

`EXECUTION: bool` (E0 `false`), `Session` (`loaded`, `begin_run`, `record_stop`, `is_stopped`,
`any_stopped`, `warn`, `warnings`), `leak_meta` / `is_source_meta`, `register(cfg, registry,
sources, loaded)`, `drop_stopped(cfg, metas, findings)`, `SourceRule: KtRule`, `to_raw(cx, rule,
reported) -> Option<Raw>`. Added by P-detekt (additive): `to_raw_checked` (the reason a finding
cannot be placed), `detekt_semantics(meta)` (a detekt or source meta: `@Suppress` argument
reading), `origin_is(meta, origin)` (a detekt baseline entry covers source rules), `SourceRule`
gained `gen` and `config`. A stop is recorded per file and the rule goes on with the other files
(the warning names the smallest path); a file with syntax errors is skipped and recorded
(`record_syntax_skipped`: one note for the run, the count and the smallest path); a `CodeSmell` of
another issue id is a stop.

### 4.10 Loading (`load.rs`, `lower.rs`, `admit.rs`)

`load(root, dirs) -> Loaded { inventory, modules: [LoadedModule { lowered, code, sets: [SetLoad {
provider, rules: [RuleLoad { admission, entry }] }] }] }`, indexed like the inventory
(`Loaded::rule(m, s, r)`). `lower(gen, &ModuleIndex) -> Lowered { program, class_ids }`.
`admit_rule(p, table, class, gen) -> (Admission, Option<RuleEntry>)`, `admit_provider`,
`entry_points`, `LANGUAGE`.

## 5. Admission and refusals

Admission walks the call graph from the entry points (constructor and initialisers, overridden
visitor methods, `visit`, `preVisit`, `postVisit`, `visitCondition`, identity members; a
provider's `ruleSetId` and `instance`) through project functions, lambdas, accessors and rows,
by name and arity. The first construct not allowed refuses the rule; the message names it with
the path from the entry point (`via`).

| id (`RefusalKind::id`) | Refuses |
|---|---|
| `typed` | `bindingContext`, `@RequiresFullAnalysis` / `RequiresTypeResolution`, the Analysis API beyond the subset of section 18, `compilerResources` |
| `comment-navigation` | white space, comment and KDoc members and visitor methods |
| `psi-mutation` | `AutoCorrectable`, `CorrectableCodeSmell`, PSI factories (a mutation itself is a run-time stop) |
| `nested-visitor` | a second visitor object walking a subtree |
| `regex-captures` | capture groups of `Regex` results |
| `try-catch` | `try` / `catch` / `finally` |
| `io-env` | files, environment, system properties, time, randomness |
| `concurrency`, `coroutines` | threads, locks, atomics; `suspend`, builders |
| `reflection` | `::class` beyond names, `KClass` APIs |
| `hash-order` | iteration order of `HashMap` / `HashSet` that would show |
| `psi-toString` | `toString()` of a PSI element |
| `static-dispatch` | where Kotlin's static choice could differ from run-time dispatch |
| `unknown-member:X`, `unknown-hook:X`, `unknown-class:X` | not in the tables (or not `Verified`) |
| `syntax:X` | Kotlin syntax lowering does not cover |
| `shared-state` | state mutated across files (top-level, objects, companions) |
| `provider`, `reaches`, `identity`, `syntax-error` | provider refused; helper refused; id not read; a file of the module with syntax errors |
| `not-implemented` | E0 stub: every rule until P-lower admits |

### 5.1 Receiver classes

Lowering records in `Program::static_class` the class of an expression where Kotlin's typing
proves every value of it is null or an instance of that class: declared types of parameters,
properties and locals (a `val`'s from its initialiser), `this`, constructor calls, `as` / `as?`,
`!!`, elvis, string literals, project functions' and properties' declared types, PSI members'
declared return types (`lower_types.rs`, generated by `tools/rulesrc/gen-return-types.py` from
the pinned jars, alpha.7 and 1.23.8 agreeing), psiUtil's generic lookups
(`getStrictParentOfType<T>()`: `T`), the stdlib's element- and receiver-preserving functions
(`first()`, `filter {}`, `trim()`, `also {}`), and smart casts of stable locals (`if` / `&&` /
`||` conditions, `if (x !is T) return`, `when` `is` branches). A collection's element class is
kept (`for`, `forEach { it }`, `[i]`) unless the module has a generic cast (`as List<KtX>`).

Admission then considers only the rows and project members a value of that class could reach:
its class's and supertypes', and those of classes that may overlap it (a subclass, or an
interface a subclass could implement: `admit::may_overlap`). An unknown class falls back to
every row of the name. `Any`, `Comparable`, `Function` and the like, `Array` / `CharRange` (the
evaluator's `List` / `IntRange`), and detekt classes the module extends are not narrowed. The
static-dispatch check (`Rows::has_member`) uses the same overlap, so a static class wider than
Kotlin's never hides a member. `super.f()` reaches the superclass's member only (not the
overrides of sibling subclasses). Evaluation still dispatches on the run-time class; a member
with no row there is an `Unsupported` stop, and so is a row it finds that is not `Verified`
(section 16): a class inferred too narrowly can never run an unproven row.

## 6. Runtime stops

`StopKind::Exception(name)` (what the JVM would throw: detekt fails the run there),
`Budget(Steps | Depth | Size)` (`BUDGETS`: 50M steps, depth 512, size 10M per rule per file),
`Unsupported` (a member with no row on the value's run-time class; a row reached at run time
that is not `Verified`; a language construct whose `LANGUAGE` row is not `Verified`; a PSI
mutation). On a stop
the file's findings of that rule are discarded, the stop is recorded,
and `drop_stopped` removes every finding of the rule from the whole run. The CLI warns once per
rule (the stop of the smallest file path). With `require-rule-sources = true` a stop exits 2
(P-detekt).

### 6.1 State detekt keeps from one file to the next (`shared.rs`)

detekt runs every file in one JVM: top-level properties, objects (companions included) and enum
entries are initialised once and keep whatever a rule does to them. greenlight gives every rule a
fresh `Interp` on every file, so they start over. The two agree exactly when no file leaves them
different from how they started, and greenlight checks that at run time:

- When a root (`Root::Global`, `Object`, `Enum`) finishes initialising, `Interp` snapshots the graph
  reachable from it (`Snapshot`): references by identity (`Value::same`, the `Rc`s kept alive),
  primitives and strings by value, collections with their read-only flag, length and items, object
  fields, closure frames, sequences, and host values through `HostValue::shared_state` (a
  `StringBuilder`'s content, a `Rule`'s findings, ...). A `lazy` is compared with the value it held
  when it completed (`Host::lazy_done`), so its first use in a file is not a change.
- At the end of each file (`Interp::shared_check`), every root is snapshotted again. If anything
  differs, the rule stops with `changes <what>, which detekt keeps from one file to the next`. A
  change undone before the file ends (add, then remove) is not one.
- A root that *could* change (a mutable collection, a `var` or `lateinit` field, a closure frame
  with slots, a `StringBuilder`, a lazy holding any of these) is recorded as read
  (`Session::record_mutable_read`). After the run, `Session::settle` stops such a rule too if
  another rule stopped (greenlight did not see all of what that rule did) or if an active rule
  exists that detekt runs and greenlight does not (refused, `rule-sources-off`, or a native port):
  either may change the state in detekt unseen. The message names the root and the other rule.

Read-only state (`setOf`, `mapOf`, `listOf`, `associate*`, `groupBy`, `eachCount`, a `by lazy`
`Regex`, `const`s, objects of `val`s) is neither a change nor a mutable read, so rules that keep
their tables at the top level keep running. A rule's own fields are per instance (one instance per
file in both tools while the rule does not leak itself into a root), so they are not roots.
Measured on the corpus (old and new binaries, every module's rules on, over Element X and over
`tests/fixtures`): no admitted rule changes or newly stops.

## 7. Configuration

A source rule is `Origin::Custom` (as a pack's rule): v0.2.4's Custom branch of
`Config::rule_state` already reads `active`, `excludes` / `includes`, `aliases`,
`ignoreAnnotated` and `severity`. For a source rule it reads them from the same YAML the rule's
`Config` reads (`Config::rule_source_configs`, from `run::register`): the project's configuration
over the module's own `config/config.yml` when detekt merges that in, so excludes, includes,
aliases and severity the module bundles apply as in detekt. Activation follows `PROBE-FINDINGS.md` (off unless `active:
true`; the module's `config/config.yml` only with build-upon-default or no config). Options are
read by the rule through the shim's `Config` over `ConfigNode`. Baseline import matches only
`Origin::Detekt` today (`baseline_import.rs` lines 670, 674, 1193): P-detekt widens those checks to
source metas (`run::is_source_meta`).

## 8. Threading and caching

`Loaded` is read once per run (the `Session`) and shared by every worker (`Arc`, no `Rc`).
`SourceRule::file` builds a fresh `Interp` and instance per file. `view_for` caches the view per
thread. Nothing evaluated crosses a file.

## 9. Outputs and exactness

Line and column are detekt's (`TextLocation`, UTF-16, 1-based); `to_raw` converts with
`Utf16Map::to_byte` and anchors `Raw::node` with `PsiView::k_anchor` (suppression, signature).
Messages are the rule's strings. Signatures: 1.x `Rule:File.kt$sig`, 2.x `Rule:File.kt:sig`
(computed post hoc from `Finding.node` / `sig`, `src/signature.rs`). Proof: section 10's goldens;
CI runs no JVM.

## 10. WORK-PACKAGE CONTRACT

Rules for every package:

- Edit only the files you own (below). Shared files (`spec.rs`, `ir.rs`, `config.rs`,
  `engine.rs`, `cli.rs`, `mod.rs`) only where your entry says, additively.
- Keep green: `RUSTFLAGS="-D warnings" cargo build`, `RUST_MIN_STACK=8388608 cargo test --lib
  rulesrc`, `cargo test --test cli --test fixtures --test rule_sources`.
- A row is `Verified` only with its evidence committed. A failing row is removed or set back to
  `Unverified`, never patched around.
- Goldens come from the oracle commands (maintainers, offline; jars pinned in
  `tools/rulesrc/jars.sha256`, fetched by `tools/rulesrc/fetch.sh --all`). Never hand-edit one.

### P-psi (WP05-07): the PSI view

- **Owns:** `src/rulesrc/psi/**`, `tools/rulesrc/gen-rust.py`, `tools/rulesrc/GenTables.kt`
  (element-type and token-set dump), `tests/rulesrc_psi.rs` (new), `tests/fixtures/rulesrc/walk/**`
  (new). May add, additively, a K-id map to `src/rules/ktlint/psi_ast.rs` (no change to existing
  behaviour; ktlint tests stay green).
- **Implements:** `PsiView` classes / types / `children` / `k_of` / `of_k` / synthetic elements;
  `ELEMENT_TYPES` / `TOKEN_SETS` generated; `MEMBERS` and rows with arguments (psiUtil,
  `PsiTreeUtil`, `KtPsiUtil`, `hasModifier`, `getStrictParentOfType<T>`...); hand `accept` for
  `PsiCommentImpl` (`visitComment`), `LeafPsiElement`, `PsiWhiteSpaceImpl`; `psi_members` dump.
- **Consumes:** `allow::{Row, Table, Host, Args}`, `value::Value`, `spec::ApiGen`.
- **Acceptance:** `tests/rulesrc_psi.rs` runs `dump --psi-members` on each `tests/parser/*.kt`
  that has a `tests/rulesrc/members/*.members` golden: every structure line (`#id Class
  start..end parent children hash text`) equal for all 19 files (gate G1), every member line
  greenlight prints equal to the golden's, coverage (members printed / in golden) reported;
  1.x: `--api 1` against goldens made with `members-dump.sh --version 1.23.8`; walk order:
  `tests/fixtures/rulesrc/walk/<case>/` replayed from the probe rules' visit logs.
- **Oracle:** `tools/rulesrc/members-dump.sh --corpus` (and `--version 1.23.8 FILE`,
  `--diff-versions FILE`), `tools/rulesrc/gen-tables.sh`, then `python3 -I tools/rulesrc/gen-rust.py`
  (`--check` in CI-like runs).
- **Checklist:** (1) K-id map and `k_anchor`; (2) element types per leaf and composite, generated
  tables; (3) classes per element (KtClass vs interface, named vs anonymous functions, wrappers);
  (4) `children` and synthetic elements; (5) dump structure lines = G1; (6) members, most used
  first (`text`, `parent`, `name`, `nameIdentifier`, `calleeExpression`, `valueArguments`...);
  (7) psiUtil / tokens rows with probes; (8) walker proof and hand `accept`s.
- **May not touch:** `allow.rs` types, `eval.rs`, `value.rs`, `ir.rs`, `detekt/`, `run.rs`.

### P-lower (WP08): lowering and admission

- **Owns:** `lower.rs`, `admit.rs`, `load.rs`, `ir.rs` (variants only by section 11),
  `tests/fixtures/rulesrc/admit/**` (new: per vendored module an `expected-admission.txt`),
  `tests/fixtures/rulesrc/lang/**` (new). May add functions to `index.rs` / `discover.rs`.
- **Implements:** `lower` (symbol table, Kotlin name resolution, IR for the language subset,
  precise refusals), `admit_rule` / `admit_provider` / `entry_points`, `LANGUAGE` rows,
  `load` (class lookup, `syntax-error` for a class with no program class).
- **Consumes:** `allow::Table` (rows by name / arity / status), `psi::{classes, visit::by_name}`,
  `spec::{Refusal, RefusalKind, Admission}`, `index::ModuleIndex`.
- **Acceptance:** the admitted / refused split of `tests/fixtures/rulesrc/aws-toolkit-jetbrains`,
  `detekt-custom-rule-template` and every vendored module is a committed golden
  (`expected-admission.txt`: `set > id: admitted` or the refusal message), stable across runs;
  every refusal id of section 5 has a fixture; the corpus partition (gate G2) recorded in
  `tools/rulesrc/CORPUS-INVENTORY.md`; no rule outside the subset is admitted.
- **Checklist:** (1) declarations and symbol table; (2) expressions of the subset; (3) name
  resolution order and `static-dispatch`; (4) entry points and graph walk; (5) row checks;
  (6) goldens.
- **May not touch:** `allow.rs` types, `eval.rs`, `value.rs`, `psi/`, `detekt/`, `run.rs`,
  `stdlib/`.

### P-eval (WP09): the evaluator

- **Owns:** `eval.rs`, `value.rs`, `allow.rs` (types and `Table`), `tests/rulesrc/conformance/lang/**`
  (new).
- **Implements:** `Interp` (`instantiate`, `construct`, `call_fun`, `object`, `global`, every
  `Host` method), `RuleVisitor::call_override` (from `RuleEntry::visits` and the instance's
  class), dispatch on run-time class, closures, non-local control flow, wrapping `Int`, budgets.
- **Consumes:** `ir::Program`, `allow::Table`, `psi::{visit, FileCx}`.
- **Acceptance:** unit tests over hand-built `Program`s for every `Expr` variant; conformance
  cases `tests/rulesrc/conformance/lang/*.kt` with outputs written once by the real Kotlin runtime
  (`kotlinc` script, committed beside them); budget and stop tests.
- **Checklist:** (1) expressions and frames; (2) calls, classes, objects, globals; (3) lambdas
  and non-local control flow; (4) host bridging (`Obj::base`, host overrides); (5) visitor.
- **May not touch:** `lower.rs`, `admit.rs`, `psi/`, `stdlib/`, `detekt/`, `run.rs`.

### P-stdlib (WP10): Kotlin stdlib rows

- **Owns:** `src/rulesrc/stdlib/**`, `tests/rulesrc/conformance/stdlib/**` (new). May add
  `BuiltinClass` variants (announce here; nobody matches it exhaustively). Added so far:
  `Grouping` (`groupingBy { }.eachCount()`).
- **Implements:** strings, chars, numbers, ranges, collections, sequences, scope functions,
  `buildString` / `StringBuilder`, `Regex` (no captures), exceptions as stops.
- **Consumes:** `allow::{Row, Table, Host, Args}`, `value::*`.
- **Acceptance:** each row `Verified` only with conformance outputs from the real Kotlin runtime
  (`tests/rulesrc/conformance/stdlib/<group>.kt` + `.out`); `rules --source-subset` lists them.
- **Checklist:** in corpus frequency order (`CORPUS-INVENTORY.md`).
- **May not touch:** everything outside `stdlib/` and its fixtures.

### P-detekt (WP11, WP14): detekt API and engine integration

- **Owns:** `src/rulesrc/detekt/**`, `run.rs`, status / warning text in `mod.rs`
  (`RuleSources::admit`, renderers), `tests.rs`, `tests/rule_sources.rs` expectations,
  `tests/rulesrc.rs` (new e2e harness), `tests/fixtures/rulesrc/**` e2e cases (`<case>/rules`,
  `src`, `detekt.yml`, `expected.xml`, `baseline.xml` per version), the `Origin::Detekt` checks of
  `baseline_import.rs` (widen to source metas), session warnings in `cli.rs` `parity`.
- **Implements:** detekt API rows for both generations (`Rule`, `Config`, `Entity`, `Finding` /
  `CodeSmell`, `Issue`, `RuleSet`, `RuleSetId`, `RuleName`, `Location`, `Severity`, `Debt`,
  `config(...)` delegates), `run_rule`, `register` (a meta per rule in every run, `SourceRule`
  per running rule), `SourceRule::file`, `to_raw`, strict mode on stops, then `EXECUTION = true`.
- **Consumes:** everything above.
- **Acceptance:** `tests/rulesrc.rs` runs `greenlight check` on each e2e fixture and compares
  with `expected.xml` made by real detekt (`tools/rulesrc/oracle.sh --version V <fixture>`), zero
  extra and zero missing for admitted rules, refused rules absent; the probes
  (`tests/fixtures/rulesrc/_probe/<version>/expected*.xml`, `tools/rulesrc/run-probes.sh`);
  `[[detekt.sets]]` and `.kts` cases; a stop case drops every finding and warns once; baselines
  of both signature forms; G3 zero extra on Element X and HomeSafe.
- **Checklist:** (1) `register` and metas; (2) 2.x shim and `to_raw` on the template module;
  (3) e2e harness; (4) sets and scripts; (5) 1.x shim behind its own gate; (6) flip `EXECUTION`
  and update `tests.rs` / `tests/rule_sources.rs`.
- **May not touch:** `psi/`, `eval.rs`, `value.rs`, `lower.rs`, `admit.rs`, `stdlib/`.

## 11. Changing a frozen interface

Propose the change here (section and signature) in the same commit that makes it, keep every
other package compiling (add, deprecate, then remove), and say so in the commit message. IR
variants: P-lower adds them with the matching `eval.rs` arm stubbed to `Stop::unsupported`.

### 11.1 P-psi's changes (additive)

- `psi/visit.rs` (4.7): `overridable(gen, m)` (a rule can override `m`: `KtVisitorVoid` declares
  it with one parameter; `gen::OVERRIDABLE_V1/V2`) and `reachable(gen, m)` (a two-argument call,
  from `accept` or a default body, reaches the override: `KtVisitorVoid` declares the `(T, Void)`
  bridge; `gen::REACHABLE_V1/V2`). `dispatch` calls `call_override` only when `reachable`: never
  for `visitTypeElement`, `visitImportAlias`, 1.x `visitContextReceiverList`, 2.x
  `visitStringInterpolationPrefix` (lowering should refuse an override of a method that is not
  `overridable`). 2.x `KtContextReceiverList.accept` runs `visitContextParameterList` then
  `visitContextReceiverList`; 2.x `visitBinaryExpression`'s default body flattens a string
  concatenation (`flatten_string_concatenation`) instead of going on to `visitExpression`.
- `psi/view.rs` (4.6): `PsiView::untyped(f, gen)` (E0's bare tree, for walker tests),
  `is_typed()`. `has_errors` follows the generation's compiler (`build::rejects`: 2.x accepts
  `companion { }`), and is also set where a 1.x tree is not modelled (a `$$` string with a `$`
  in it; a doc comment with a code fence on its last line: `kdoc::v1_lexable`).
- `psi/members.rs` (4.6): `MemberValue::ImportPath { fq, all_under, alias }`; `PSI_UTIL` (psiUtil
  extensions without arguments, registered `extension: true`, imported from
  `org.jetbrains.kotlin.psi.psiUtil`); `to_value` makes `FqName` / `Name` / `ImportPath` /
  `TextRange` host values (`psi/names.rs`). New modules: `psi/build.rs`, `psi/doc.rs`,
  `psi/query.rs`, `psi/psiutil.rs`, `psi/names.rs`.
- `psi/tokens.rs` (4.6): `PROVEN`, `proven`, `composite`, `kt`, `keyword`, `token_set_in`,
  `ElementType::{exists_in, debug}`, `TokenSetValue`; generated `ELEMENT_TYPES` (all of `KtTokens`,
  `KtNodeTypes`, `KtStubElementTypes`, `KDocTokens`, `KDocElementTypes`, `TokenType`),
  `ELEMENT_TYPE_GENS`, `ELEMENT_TYPE_ALIASES`, `TOKEN_SETS`, `TOKEN_SETS_V1`.
- `rules/ktlint/psi_ast.rs`: `build_traced(f) -> Traced { ast, k_of, tok_of }` (the K node and
  token of each node); `build` unchanged.
- `cli.rs`: `greenlight dump --psi-members [--api 1|2] FILE` (2 by default).
- `tools/rulesrc/`: `PsiWalk.kt`, `gen-walk-visitor.py`, `psi-walk.sh` (the walk oracle:
  `walk-v1`, every element with type, class and range, then every visitor call of a
  `KtTreeVisitorVoid` overriding every method); `GenTables.kt` writes `element-types.txt`.
### 11.1 Additive changes made by P-lower (WP08)

- `lower.rs`: `Lowered` gains `providers: Vec<ProviderLow { class, factories: [(ClassId,
  Result<Factory, Refusal>)] }>` (how each provider makes each rule: `::R`, `{ c -> R(c) }`,
  1.x `R(config)` are `Factory::Ctor`; `{ c -> R(c, x) }` and 1.x `R(config, x)` a
  `Factory::Fun`; a factory reading the provider's state is refused `provider`) and
  `class_in_bad_file: Vec<bool>`; `Lowered::factory(provider, rule)`. New functions
  `lower_with(gen, idx, rows: &dyn admit::Rows)`, `lower_in(gen, idx, rows, foreign)` (`foreign`:
  packages only other modules of the load declare; a name imported from one is refused
  `unknown-class` / `unknown-member`), `render(&Program)` / `expr_text` (the IR as
  text, for goldens), `NO_FUN` (the loop owner of frames with no function). The evaluator
  conventions lowering follows are in `lower.rs`'s module docs.
- `admit.rs`: the `Rows` trait (the table as lowering and admission see it) with `TableRows`
  (the real `allow::Table`) and `AssumeRows` (the language-only partition: every row present and
  `Verified`); `admit_rule_with(p, rows, class, gen, factory)`, `admit_provider_with`,
  `known_refusal(name)` (names refused on purpose when no row covers them), `is_sub` (library
  hierarchies), `is_rule_class`, `expr_children`. `admit_rule` / `admit_provider` keep their
  signatures (`Factory::Ctor`, the real table).
- `load.rs`: `load_with(root, dirs, rows)` (each module lowered with `lower_in`, the other
  modules' packages foreign). A rule's own refusal comes first, then `identity`,
  then `provider` (the provider's refusal, `via` its class).
- Refusal kinds: a helper's refusal keeps its own kind with the path in `via`
  (`try-catch … via visitClass > failureMessage`), so `reaches` is not produced; nor is
  `not-implemented` (E0's stub).
- `LANGUAGE` lists the subset's constructs; admission does not gate on them (lowering refuses
  what is outside the subset). Which are `Verified`: section 14.

## 12. Changes to v0.2.4's interfaces in E0

- `allow.rs`: four per-kind tables (`LangRow`, `PsiMemberRow`, `StdRow`, `ApiRow`) replaced by
  one `Row` / `Table` with function pointers; `LangRow` kept for `admit::LANGUAGE`.
- `eval.rs`: the `Host` / `Evaluator` traits replaced by `allow::Host` and the concrete `Interp`.
- `psi.rs` (traits `PsiView` / `PsiClasses`) replaced by the concrete `psi/` module over
  `psi_ast`.
- `ir.rs`: the tree draft replaced by the arena IR; `value.rs` rewritten (`KStr`, `Rc` values).
- `spec.rs`: additive only. `discover.rs`: `discover_indexed` / `discover_module_indexed` added.
- `attach` runs for `[[detekt.sets]]` too (no warnings there); `Config::detekt_set_config` copies
  the rule-source settings and session.
- `rules --source-subset` prints admitted rows plus `(N pending, M refused)`; the "not in this
  release" line went with `EXECUTION` (section 14).

## 13. Additions by P-eval (additive; no frozen signature changed)

- `eval.rs`: `Interp::with_table(&'static Table)` (a table other than `allow::tables()`, for
  tests), `Interp::visit_override(class, VisitMethod) -> Option<FunId>` (what `RuleVisitor` calls; found from the instance's class lineage, so nested visitor objects work too), and
  `eval::children(&Expr)` (an expression's direct children, for walkers).
- `value.rs`: `EntryVal` (map entries, `BuiltinClass::MapEntry`), `IndexedVal` (`withIndex`),
  `LazyVal` (`lazy { }`; the evaluator reads it natively for `by lazy`), `ThrowableVal`
  (exception constructors: `throw` stops with its name and message), `host_as`, `check_size`
  (the size budget), `SetVal` / `MapVal` `index_of` / `add` / `get` / `put` / `remove` / `of`
  (insertion order, `equals` / `hashCode` through the `Host`), `IntRange::{EMPTY, is_empty,
  contains, iter}`, `SeqIter` (pulls a `SeqVal` one element at a time), `java_double_to_string`.
- Conventions rows rely on: a host class's constructor is a `MemberKind::Constructor` row owned
  by `Class(Host(h))` that gets the project instance as `Args::recv` and may return the
  `Obj::base`; a delegate other than `LazyVal` is read through its `getValue(thisRef, name)` row
  and written through `setValue(thisRef, name, value)`; an extension row that accepts a null
  receiver is called through `Callee::Builtin(row)`.

## 14. Integration (v0.3.0): execution on, conventions reconciled

- `run::EXECUTION` is `true`: `RuleSources::load` loads and admits through the session
  (`cfg.rulesrc_session.loaded`), and every admitted, configured-on rule runs. `rules --sources`
  says `runs` or `not run: <first blocker>`; the footer, the hand-off header
  (`--not-running --format detekt-yml`), `--rule-sources` / `--source-subset` help and the
  `greenlight init` comment say what is not run rather than "not in this release".
- Engine: a source rule's tool paths are detekt's (`engine::tool_slot` gives a source meta slot
  0), so detekt's `excludes` and the files a `[[detekt.sets]]` run takes apply to it as they do to
  detekt's own rules.
- One builtin hierarchy: `stdlib::is_builtin_subclass` (used by `eval::builtin_sub` and
  `admit::is_sub`); `Enum` is `Comparable`, `RegexOption` an `Enum`. `EntryVal`, `IndexedVal`
  and `LazyVal` are `value.rs`'s only (`stdlib` re-exports them); `EntryVal` / `IndexedVal` print
  and compare their primitive parts.
- Lowering: a bare call `f(…)` reaches a local only if the local is invocable (a local function,
  a `Function` value, a class with `invoke`, or an unknown type); otherwise the name resolves
  outward (`config("x")` beside a constructor parameter `config: Config`). Enum statics
  (`entries`, `values()`, `valueOf(x)`) are lowered unless the enum declares the name. A
  `'\uXXXX'` char literal is its UTF-16 unit; a string's `😀` pair is one code point
  and a lone surrogate escape is refused (`syntax:string escape`). An anonymous function
  (`fun(x: Int) = …`) is refused (`syntax:anonymous function`) instead of being dropped.
- Evaluator: a lambda's implicit `it` with no argument leaves the slot unset (Kotlin's
  `() -> T`); `Host::fun_params` lets `Map.forEach { k, v -> }` be Java's
  `forEach(BiConsumer)` (key, value) while `{ e -> }` / `{ (k, v) -> }` get one entry.
- `LANGUAGE`: a row is `Verified` (`Evidence::Conformance`) exactly when a program of
  `tests/rulesrc/conformance/lang/` runs it through the real lowering and evaluator and prints
  what the JVM printed (`lang_conformance.rs`: `<case>.kt` lowered with `TableRows`, `main` run,
  compared with the committed `<case>.out` from `gen.sh`). `classes`, `equality`, `functions`
  and `stops` hold constructs outside the subset; the test asserts each one's exact refusal and
  runs its `_subset` variant. `collections` covers rows decided by name on an untyped receiver
  and `Map.forEach`.
- Rows added or proven: PSI `javaClass` / `::class.java` / `.kotlin` / `simpleName`
  (Project and PSI classes; another class stops), `KtFile.isScript()`, `KtProperty.isMember`
  (a class body or a script's top level), `KtValueArgument.asElement()`,
  `KtFile.virtualFilePath`, `TokenSet.contains`, `IElementType.toString()`,
  `TextRange.isEmpty()`; detekt `RuleSetId.value`, 1.x `Rule.ruleId` (`issue.id`), `Issue.id`,
  `Issue.description`. `KtFile.name` is the absolute path under 1.x and `virtualFilePath` has
  1.23's extra leading `/` (`PROBE-FINDINGS.md` 5). The member goldens gained `isScript`,
  `isMember` and `asElement` (oracle-regenerated, additions only).
- Admission shows a rule's blocker whatever its status (on, off, or not registered).
- Tests: `tests/rulesrc.rs` runs every case (no `#[ignore]`) and the probe goldens of
  `tests/fixtures/rulesrc/_probe/<version>/` (visit order, one instance per file, entities,
  options, default activation with and without `build-upon-default-config`, no configuration,
  and the configuration probe with `--all-rules`), only the module's rules on, as
  `--disable-default-rulesets` ran them.

## 15. Receiver classes and autocorrect (v0.3.0, E3; additive)

- `ir.rs`: `Program::static_class: HashMap<ExprId, ClassRef>` (lowering's proven class of an
  expression, section 5.1). Admission reads it; evaluation ignores it.
- `lower.rs`: static types (`ETy`: class and collection element) from declared types,
  `lower_types.rs` (generated, `tools/rulesrc/gen-return-types.py`), stdlib results and smart
  casts. A `val` local's lowering type is its initialiser's (a `var`'s only its declared one).
- `admit.rs`: `may_overlap(gen, a, b)` (one is a subclass of the other, or a class could be
  both); `TableRows::member_rows` and `has_member` use it. `mutation_stop(name, recv)`: the
  PSI-changing members (`delete`, `replace`, `add` on a PSI receiver; `addAfter`, `addBefore`,
  `addModifier`, `removeModifier`, `setName`, `rawReplace`, `replaceWithText`, `modifiedText`
  writes) admit with no row and stop where they run. `super.f()` is non-virtual (the
  superclass's member only). `known_refusal` no longer lists `autoCorrect`.
- `detekt/rows.rs`: `Rule.autoCorrect` is `Verified` and `false` (config probe `CfgAutoCorrect`
  and `CfgAutoCorrectFromSet`, all three releases: `autoCorrect: true` on the rule or its set
  still reads `false` without `--auto-correct`). `AutoCorrectable` and `CorrectableCodeSmell`
  stay refused.
- Tests: the e2e case `autocorrect-guarded` (a Faire-shaped `AutoCorrectRule` base with pending
  text fixes and a `modifiedText` write, and a rule with a PSI `delete()` behind
  `if (autoCorrect)`; oracle goldens on alpha.5 and alpha.7);
  `a_psi_change_is_admitted_and_stops_the_rule_where_it_runs`; admission tests for narrowing,
  smart casts, mutation stops and `super`.
## 15. Cross-module helpers (v0.3.0)

A rule module often keeps shared code in a sibling module (`implementation(project(":shared"))`).
Each module is still lowered on its own, but its **index now holds helper files beside its own**
(`ModuleIndex::extend`; the module's files come first, so every index already handed out stays
valid), so a name imported from a helper resolves like one of the module's:

- **Where the helpers come from** (`discover::add_helpers`, one pass after discovery):
  1. a module listed in `rule-sources` that provides no rule set, beside one that does (v0.2.4's
     helper-code rule, now followed through to lowering);
  2. what the module's build script (`build.gradle.kts` / `build.gradle`, the nearest above a source
     root) depends on inside the checked root (`modules::helpers_of`): `implementation` / `api` /
     `compileOnly` / `compileOnlyApi` (and a multiplatform `commonMainImplementation`) on
     `project(":a:b")`, `project(path = ":a")`, `project(mapOf("path" to ":a"))`, Groovy
     `project(':a')`, `projects.a.b`; a source directory the build adds outside the module
     (`kotlin.srcDir("../shared/src/main/kotlin")`, `"$rootDir/x"`); the helpers' own such
     dependencies (depth 6, 24 directories). A project path is a directory under the nearest
     `settings.gradle(.kts)` above the script (else the root), unless the settings file moves it
     (`project(":a").projectDir = file("x")`), and must hold a build script or `src`.
  Never followed: external coordinates and catalog aliases, `files(…)`, test / runtime-only
  configurations, included-build substitutions, anything that resolves outside the root (also
  through a symlink), the root itself, a directory that holds the module or sits inside it. What
  could not be followed is a `note:` of the module.
- **What is registered**: only the module's own files' providers and rules. The inventory is read
  again over everything (`discover::inventory_of_own`) so that a rule whose base class lives in a
  helper is a rule, and a provider may register a helper's rule class; a helper's provider, rule
  set and rule are not the module's. `SourceModule.files` counts the module's own files.
- **What is said**: each module's `notes` carry `reads <dir> as helper code, which it depends on
  (<config>(project(":x")) in <script>)`; `greenlight init` writes the same under the
  `rule-sources` line (nothing to list: the helper is read from the build script). A helper's
  syntax errors are the module's `problems`.
- **Foreign packages** (v0.3.0 `lower_in`'s `foreign`) are unchanged: another rule module's packages
  not in the module's index stay `unknown-class` / `unknown-member`.
- Tests: `tests/rulesrc.rs` case `helper-module` (oracle goldens, the helper compiled with the
  rules for the oracle: `helpers = shared` in `case.txt`), the shadowing and outside-the-root
  probes, `tests/rule_sources.rs` (`rules --sources`, `init`), `lang/ok-helper-module-beside-the-rules`.

## 16. Run-time safety, `analyze`, extension overloads (v0.3.0, E4)

- **Only proven code runs** (`eval.rs`). Admission narrows by the receiver class lowering
  infers, but evaluation dispatches on the run-time class; if the two ever disagreed, a row
  admission never checked could run. So `Interp::call_row` (every row call: members,
  properties, top-level functions, constructors, constants, operators) stops `Unsupported` on
  a row that is `Unverified` ("`Owner.name` is not verified (pending)") or `Refused`, and
  `Interp::eval` stops on an expression whose construct (`admit::construct_of`: the IR
  variants and call kinds that map to one `LANGUAGE` row, `admit::CONSTRUCTS`) is not
  `Verified` (`admit::construct_verified`). Unit tests: `eval_tests` (`pendingThing`),
  `admit` (`every_construct_the_evaluator_checks_has_its_language_row`).
- **Every `LANGUAGE` row is `Verified`.** The rows that were pending are run by
  `tests/rulesrc/conformance/lang/declarations.kt` (package, import aliases and a star import,
  members imported from an object and a companion, abstract and sealed classes, a nested class,
  top-level functions and properties, `const val`, extension functions and properties, member
  extensions, lambdas with a receiver, class literals, templates, raw strings and escapes, infix
  calls; output from `kotlinc` 2.2, `gen.sh`), and `throw` by `stops.kt`, now lowered whole
  (`lang_conformance.rs` adds a test constructor row for its `IllegalStateException("boom")`, as
  it does `println`; the global table still has no exception constructor, so no rule reaches a
  `throw` with a value). `by config` is the detekt row `config`. A nested object read as
  `Outer.Obj` is refused at lowering (`unknown-member`).
- **`analyze`** (`lower.rs` `typed_name`): the Analysis API's `analyze(element) { … }` is refused
  `typed` unless the module declares an `analyze` of its own and the file imports no `analyze`
  from outside the module nor star-imports `org.jetbrains.kotlin.analysis.*`; then the name
  resolves as any other (appKODE's `analyzer.analyze(function)` on a project class), and one
  that reaches nothing of the project is still `typed` (`admit::known_refusal`). Since v0.3.1
  the Analysis API's `analyze` is a row (section 18), admitted in a rule that implements
  `RequiresAnalysisApi`.
- **Extension overloads on a proven receiver class** (`lower.rs` `order_exts`). Two project
  extensions of one name on related receiver types (`KtModifierListOwner.hasAnnotationNamed`,
  `KtTypeReference.hasAnnotationNamed`) were `static-dispatch` wherever they met. Where the
  receiver's static class is a PSI or project class lowering proves, a candidate on a class no
  subclass of it can be is dropped (neither Kotlin nor the evaluator can pick it); the rest must
  be supertypes of it, on non-null receivers, in a chain, and none on an unresolved type: then
  Kotlin picks the most specific and the evaluator, trying the most specific first on a value
  that is an instance of every one, picks the same. Anything else stays `static-dispatch`.
- **A member extension of an implicit receiver of unknown class** (`with(obj) { x.f() }`, `apply`
  and `run` lambdas, whose receiver lowering does not type) beats a top-level extension and the
  library members Kotlin would otherwise reach; lowering took `x.f()` / `x.p` for those. Where
  such a receiver is in scope and some project class declares a member extension of the name,
  the call or read is `static-dispatch` (found by `declarations.kt`: `with(Exts) { 6.twice() }`
  lowered to a library member of `Int` and stopped at run time).
- **Rows** (oracle evidence): `CharSequence.getOrNull(Int)` (`strings.kt` conformance, UTF-16
  units), `TextRange.contains(Int)` (`start <= offset < end`) and `contains(TextRange)` (the
  member dump's `textRange.contains` / `textRange.containsRange` on every element),
  `KtWhileExpressionBase.condition` (member dump `condition` on `while` and `do-while`); member
  goldens regenerated with `members-dump.sh`, additions only.
- **2.x KDoc**: a line of a code span without a leading asterisk lexes to `BAD_CHARACTER` tokens
  (line breaks included) that the compiler keeps as leaves of the `KDOC_SECTION` and accepts;
  the 2.x view now models them instead of skipping the file (`psi/doc.rs`; 2.x walk golden
  `walk/v1_kdoc_fences/v1_kdoc_fences.walk`). 1.x still skips such a file.
- **appKODE after E4.** `analyze` and `hasAnnotationNamed` no longer block its 18 shared-helper
  rules (the 16 marked `@RequiresTypeResolution` / `RequiresAnalysisApi` stay `typed`). The next blocker on
  this branch is the row `KtNullableType.annotationEntries` (`ComposePsiPredicates.kt:51`,
  `isComposableSlot`). Adding it would admit nothing: behind it, admission walks the call graph
  by name and arity, so `analyzer.analyze(function)` reaches every project `analyze(1)`,
  including `ConditionCouldBeLiftedAnalyzer.analyze`, whose `object : KtTreeVisitorVoid()` is
  `nested-visitor` (the language-only partition: 21 rules). Narrowing that walk to the
  receiver's proven class, and the nested visitor itself, are left for a later round.

## 17. Review fixes (v0.3.0, F)

- **State kept across files** (`shared.rs`, section 6.1): a rule that changes a global, object or
  enum stops. A rule that reads one that could change stops when another rule stopped or a rule
  greenlight does not run is on. E2e: `shared-state` (2.x) and `shared-state-v1` (1.x), with the
  `stops = ...` key of `case.txt`.
- **A module's bundled config** in `rule_state` (section 7). E2e: `bundled-config`,
  `bundled-config-v1`.
- **`isPublic` of locals.** psiUtil's `isPublic` is false for a declaration `KtPsiUtil.isLocal`
  calls local, whatever its modifier. `members.rs` now transcribes
  `KtPsiUtil.getEnclosingElementForLocalDeclaration` in full, and `g_is_public` applies it.
  `isPrivate`, `isProtected` and `visibilityModifierType` read only the modifier and were already
  right. `MembersDump.kt` used to print a visibility check under `isPublic`; it now prints
  psiUtil's `isPublic`, and the psiutil dump row prints `KtPsiUtil.isLocal` for every
  declaration. In the regenerated goldens (`tests/rulesrc/members`, `walk/*.members*`), only
  `isPublic` lines changed (334, all true to false), each on a declaration whose golden `isLocal`
  is true: `KtProperty` 94, `KtFunctionLiteral` 86, `KtParameter` 76,
  `KtDestructuringDeclarationEntry` 28, `KtPropertyAccessor` 22, `KtDestructuringDeclaration` 14,
  `KtNamedFunction` 6, `KtObjectDeclaration` 4, `KtClass` 2, `KtPrimaryConstructor` 2. New walk
  case `walk/locals_visibility`. E2e: `is-public-local`, `is-public-local-v1`. A 1.x baseline signs
  a constructor with its text (`signature.rs`, `legacy_entity_signature`).
- **`[[detekt.sets]]` merge by rule set.** `engine::merge_run` matches a source rule by origin,
  id and rule set (`same_rule`), so `Rv > Foo` and `Other > Foo` stay two rules: severity is
  right, and `drop_stopped` drops only the stopped one. A unit test in `engine.rs`, and the e2e
  case `sets-same-id`.
- **Source metas** are interned by value (`leak_meta`): each distinct meta leaks once per process,
  not once per rule per engine and per set run. `is_source_meta` returns false for any origin but
  `Custom` without taking a lock; for `Custom` it looks the address up in a `HashSet` behind an
  `RwLock`.
- Partition after these fixes: 170 of 325 admitted, as before. They change no admission.

## 18. Typed source rules: an Analysis API subset (v0.3.1)

A 2.x rule that implements `dev.detekt.api.RequiresAnalysisApi` is no longer refused for that
alone. It is admitted when everything it reaches is in the tables, and the Analysis API part of
the tables is this subset (`detekt/analysis.rs`, `types.rs`):

| Construct | Row |
|---|---|
| `analyze(element) { … }` (imported from `org.jetbrains.kotlin.analysis.api`) | top-level, `inline`; the block's receiver is a `KaSession` |
| `KtDeclarationWithReturnType.returnType` | session member extension, gives a `KaType` |
| `KtDeclaration.returnType` (the deprecated overload) | session member extension: casts to `KtDeclarationWithReturnType` and answers as the row above; any other declaration (a class, an object) throws `ClassCastException` in detekt, a stop here. A receiver statically a `KtDeclarationWithReturnType` binds to the row above |
| `KaType.isBooleanType`, `isStringType`, `isIntType`, `isUnitType`, `isMarkedNullable` | session member extensions |
| `KaType.isClassType(ClassId)` | session member extension |
| `KtParameter.symbol` | session member extension, gives a `KaVariableSymbol` that stands for the parameter's node; a function type's parameter (`(x: Int) -> Unit`) throws `KotlinIllegalArgumentExceptionWithAttachments` in detekt, a stop here. Only `KtParameter`'s overload of `KaSymbolProvider.symbol` has a row: a receiver statically a `KtDeclaration`, a function, a property, a class is refused |
| `KaVariableSymbol.name` (`KaNamedSymbol`) | member: the name as written without backticks; a lambda's `_` is `<unused var>`, a destructuring lambda or `for` parameter `<destruct>` (probe); any other unnamed one is unknown |
| `mainReference` (imported from `org.jetbrains.kotlin.idea.references`) | extension of `KtElement`: a name expression's `KtSimpleNameReference` (every overload dispatches there for one, javap); another element's is unknown |
| `KtReference.resolveToSymbol()` | session member extension: the symbol of what a name in a value position (an argument, an operand, a receiver, an initializer, a condition, a `when` subject or condition, a `for` range, an index, a string template's entry, a returned, thrown or default value; an assignment's target only for a local `var`) resolves to, by `Sem::resolve_value` (Kotlin's scopes, the innermost declaration wins), where the probe proves it: a function's, a secondary constructor's, a lambda's, a setter's, a `for` or `catch` parameter, a context parameter, a local `val` / `var` or `when` subject, a destructuring entry, a primary constructor's plain parameter from an initializer. Anything else (a property, a constructor's `val` / `var` parameter, which detekt resolves to its property, `it`, a function, a class, a library or top-level declaration, a name that does not resolve, where detekt may give `null`) is unknown at the call, so a rule's `?: return` never runs on a guess |
| `KtElement.resolveToCall()` | session member extension, gives a `KaCallInfo`: answered for a name expression where `resolveToSymbol()` of it is answered (the probe shows a `KaSuccessCallInfo` of a `KaVariableAccessCall` there, a read or a write, whose `symbol` is `==` to that one), through the same resolver question; and for a `KtCallExpression`, a qualified expression whose selector is one, and the callee name of such a call, where `call_args::resolve` resolves the call to one function or constructor, stably, not through Java, not an implicit `invoke`, with every argument mapped and the candidates agreeing on every argument's parameter name (a function call, section 11.11). Anything else (a callee of `fn()` of a function-typed value, which is a variable access; an implicit `invoke`, Java, an overload the resolver cannot pick, a call that does not compile, where detekt may give an error call info with or without one candidate; a type, a package or import segment, a class used as a value, a callable reference, a label, where detekt gives `null` or not, depending on resolution; a property, `it`, an unresolved name, an error) is unknown at the call, and so is any other element |
| `KaCallInfo.successfulVariableAccessCall()` (imported from `org.jetbrains.kotlin.analysis.api.resolution`) | extension: the call info's variable access (`(this as? KaSuccessCallInfo)?.call as? KaVariableAccessCall`, javap) |
| `KaVariableAccessCall.symbol` (imported from the same package, `KaCallKt`) | extension: a symbol (`KaSymbolVal`) of the declaration accessed: its `name` and `==` as `resolveToSymbol()`'s, `==` to a parameter's `KtParameter.symbol` |
| `KaCallInfo.singleFunctionCallOrNull()` (imported from `org.jetbrains.kotlin.analysis.api.resolution`) | extension: the function call above (`calls.singleOrNull { it is KaFunctionCall }`, javap), `null` for a variable access |
| `KaFunctionCall.argumentMapping`, `valueArgumentMapping` | members (`argumentMapping` is deprecated and returns `valueArgumentMapping`, javap): a read-only `Map` from each argument's expression (`getArgumentExpression()`: a parenthesized or labeled expression kept, a lambda, a spread's name, a named argument's value) to a `KaVariableSignature`, in written order; every vararg argument to the vararg parameter, a default to nothing |
| `KaVariableSignature.name`, `symbol` | members: the parameter's name; its symbol: a `KaVariableSymbol` of the callee's `KtParameter` (`==` by node, as `KtParameter.symbol`'s) where the callee is declared in the file, else one `==` only to the same call's same parameter and to no parameter of the file (another file's, a library's); `==` of any other is unknown at the comparison |
| `KaFunctionCall.symbol` (imported, `KaCallKt`), `KaFunctionSymbol.valueParameters` | extension and member: the callee's parameters, as the signatures' symbols; unknown where the candidates' parameter names differ |
| `==` of two symbols | the same declaration node, never the same name; a symbol from a session that has ended stops |
| `ClassId(FqName, Name)`, `ClassId.topLevel(FqName)`, `ClassId.fromString(String)` | constructor and statics; equal and hashed by value |
| `FqName(String)`, `Name.identifier(String)` | `psi/names.rs` |
| `isOverride()`, `isConstant()` (`dev.detekt.psi`) | `psi/psiutil.rs`, `hasModifier(OVERRIDE_KEYWORD / CONST_KEYWORD)` as detekt's bytecode does |

Every row is `Verified` with probe evidence: the typed probe (`tools/rulesrc/probe/typed2`,
`PROBE-FINDINGS.md` section 11; goldens `tests/fixtures/rulesrc/_probe/<version>/typed/`, alpha.5
and alpha.7 report the same findings), for the symbol rows the symbol probe
(`probe/typed2-symbol`, `typed2-symbol-explore`, section 11.9, `PROBES=symbol`), and for the call
rows the call probe (`probe/typed2-call`, `typed2-call-explore`, section 11.10, `PROBES=call`), and
for the function call rows the mapping probe (`probe/typed2-mapping`, `typed2-mapping-explore`,
section 11.11, `PROBES=mapping`). The 2-argument `by config(default) { transform }` row is
`Verified` too (probe `ProbeOptionsTransform`, goldens `_probe/<version>/transform/`).

**What stays refused (`typed`), with the construct named.** Any other member of the session:
lowering knows every member and member extension name of `KaSession` and its components in
alpha.5 and alpha.7 (`detekt/ka_names.rs`, generated by `tools/rulesrc/gen-ka-names.sh` from the
detekt-cli jars) and refuses such a name where a session is an implicit receiver
(`KaSession.expressionType`, `KaSession.symbol` on anything but a `KtParameter`,
`KaSession.resolveToSymbols(…)`, `KaSession.isPrimitive`, `KaSession.resolveToCall(…)` on a
receiver that is not statically a `KtElement` or with an implicit one, ...). Any member of a call
info, a variable access, a function call, a function symbol or a signature but the rows above, and
an imported extension among them where the file does not import it
(`KaCallInfo.successfulFunctionCallOrNull(…)`, which differs from `singleFunctionCallOrNull()`
only on a call that does not compile, `KaVariableAccessCall.partiallyAppliedSymbol`,
`KaFunctionCall.combinedArgumentMapping`, `KaFunctionCall.partiallyAppliedSymbol`,
`KaFunctionSymbol.name` (no `KaNamedSymbol`), `KaCallInfo.successfulVariableAccessCall(…)` or
`KaCallInfo.singleFunctionCallOrNull(…)` without its import, ...). Any member of a `KaType` or
`KaSession` value outside a session, `analyze` or a session row in a rule that does not
implement `RequiresAnalysisApi` ("... in a rule that does not implement RequiresAnalysisApi"),
any member of a symbol or a reference but the rows above (`psi`, `resolve()`, ...; a symbol's
`returnType` is `KaSession.returnType`), symbol classes in a type or a cast
(`org.jetbrains.kotlin.analysis.api.symbols`), `bindingContext`, `compilerResources`, 1.x's
`@RequiresTypeResolution`, and `==` / `hashCode` / string templates of a `KaType`, `KaSession`,
`KtReference`, `KaCallInfo`, `KaVariableAccessCall`, `KaFunctionCall`, `KaFunctionSymbol`,
`KaVariableSignature`, and `hashCode` / string templates of a symbol (a run-time stop). The session rows are member
extensions (`Row::implicit`): `Table::member` and `top_level` never return them, so a name such as
`returnType` on a receiver outside a session resolves as it did before.

**Types.** `types.rs` answers a declaration's type from what is written, never from inference it
cannot reproduce:

- a parameter's written type (function, constructor, lambda, `catch`, `for`, context receivers;
  `vararg` as Kotlin's array class);
- a property's written type, else its literal initialiser (`true`, `1`, `1L`, `"s"`, `'c'`,
  `1.0`, `null`), else the inferred types detekt's `BooleanPropertyNaming` port already proves,
  where an inferred `Boolean` is answered only when its value can be no platform type (below);
- a function's written return type, `Unit` for a block body or none, else its literal or inferred
  expression body.

A written name is resolved by `Sem` (`type_of_ref_builtins`): with no classpath, only the Kotlin
built-ins and their `java.lang` boxes (`sem::ASSUMED_BUILTINS`) resolve; anything else is
unknown. Platform and flexible types, and type aliases of Java classes, are unknown. The
resolver binds a Java member's type parameter without its platform flag
(`AtomicReference(true).get()` is `Boolean!` to the compiler, a `kotlin.Boolean` to `Sem`), so an
inferred `Boolean` is answered only where nothing in its value expression can make it a platform
type (`types::not_flexible`): a literal, `==` / `<` / `&&` / `is` / `in`, `!x`, `!!`, `as`, an
elvis whose right side is not flexible, branches none of which is, and calls and names of Kotlin
declarations whose type is written and names no type parameter (or, in the file, whose own value
is not flexible); a Java member only where an annotation the compiler enforces gives its type.
Anything else (a Java member, a result typed by a type parameter such as `run { }` or `first()`,
an index, a delegate) is unknown. Each
predicate answers only what is certain: an unknown type, and `isStringType` / `isIntType` /
`isUnitType` / `isMarkedNullable` / `isClassType` of a type greenlight inferred (detekt may infer
a different one), stop `TypeUnknown`. A type parameter is no class (`isBooleanType` false;
`isMarkedNullable` follows the `?`).

**Withholding.** A `TypeUnknown` stop inside a visitor hook makes the rule report nothing for that
node (`Interp::withheld_visit`): its findings from the hook are dropped, the children's completed
findings are kept, and the rule goes on. That is only sound when the rest of the hook, which
detekt runs and greenlight skips, cannot change what a later visit, an enclosing hook or the file
hook reads: so a node is withheld alone only when the rule and the visitor hold nothing that one
visit can change and another read back (`Snapshot::carries`: no `var` or `lateinit` field, no
mutable collection, no closure frame, no builder; the rule's own findings and a `by config`
option's cache do not count) and nothing they hold changed before the stop, and, at the end of
the file, when no global, object or enum the rule reached is a `var` or carries such state
(`Interp::roots_carry`). Otherwise the file is withheld (all the rule's findings in it), and
when the rule changed state other files read (section 6.1) the stop is a real stop; a
`TypeUnknown` outside a hook withholds the file. A rule that withheld anything and reads shared
state that could change stops after the run (`Session::settle`), and so does any other rule that
reads such state: the withheld code may have changed it in detekt. The code greenlight skips may
also throw in detekt, which then fails the run and writes no report: a rule that reaches a
construct that throws by design (`throw`, `!!`, an index, `error`, `check`, `require`,
`checkNotNull`, `requireNotNull`, `TODO`; `RuleEntry::throws`, found by admission's walk) does not
withhold at all, it stops (every finding of the rule dropped, one warning). Never a guess. `Session` records what was withheld (rule, file, node count) and `check` prints one note
per rule (`rule sources: S > R reports nothing for N declarations and M whole files ...`).
`greenlight baseline` (and `--update`) refuses to rewrite an existing baseline that holds an entry of
such a rule in a file where it withheld something which no finding of the run matches (one it may
have withheld; the rewrite would drop it). Entries the run reproduces are rewritten as usual, so a
baseline greenlight wrote can be written again; `--prune` keeps those entries (they are not
judged), and `--import` only adds to the baseline.

**Where they run.** Typed source rules run in the engine's typed pass (`sem_file`), on `.kt` and
`.kts` files, and are gated as detekt's own typed rules are (`KtRule::requires_detekt_types`):
`[detekt] type-resolution = "off"` turns them off (as detekt's light mode, whose golden
`expected-light.xml` is empty), `auto` runs them only with a classpath, `full` always. A rule that
implements `RequiresAnalysisApi` but calls nothing of the subset is gated the same way.

**Symbols** (issue 172). A symbol is a declaration node of the file and the session that made it
(`KaSymbolVal`); `Types::parameter_symbol` and `Types::reference_symbol` (`types.rs`) answer
beside `return_type`. A symbol read after its session ended stops (detekt still answers there,
the probe shows; greenlight does not guess what it may give), and so does `name` of one the
probe does not name. Tests: `symbol_rules_report_what_detekt_reports_where_greenlight_knows_the_declaration`
(`probe/typed2-symbol` over `probe/typed-symbol-src` with no classpath and with detekt's, and over
`probe/typed-symbol-broken-src`: no finding detekt does not report, misses only where withheld,
and a list of findings that need the declaration's identity, same-named parameters, a local
`val`, a lambda, a nested function and a `for` variable in nested scopes, that must be reported),
`a_parameter_symbol_name_matches_detekt_full_analysis` (the issue's case, `parameter-symbol`,
`flags = --analysis-mode full`), `a_parameter_symbol_stops_where_detekt_throws_and_after_its_session`,
`tests/rule_sources.rs`'s `a_rule_reading_a_parameter_symbol_runs_and_reports_what_detekt_reports`,
and the unit tests `types.rs` (`a_name_resolves_to_its_innermost_declaration_never_to_another_of_the_same_name`,
`a_parameter_symbol_is_named_as_the_probe_shows`) and `admit.rs`
(`a_parameter_symbol_and_a_resolved_reference_are_admitted_and_nothing_else_of_them`).

**Tests.** `tests/rulesrc.rs`:
`typed_rules_report_what_detekt_reports_where_greenlight_knows_the_type` (alpha.5 and alpha.7:
no finding detekt does not report, misses only where withheld, at least 656 of the 831 golden
findings, every probe rule reports, notes printed, detekt's baseline imported and diffed with no
new finding; light mode empty; over the broken sources only a subset, never a guess on an
unresolved name; over `probe/typed-state-src` the rules of `probe/typed2-state`, which carry a
`var` from one visit to the next or to the file hook, withhold the whole file and add nothing,
golden `expected-state.xml`; with `GREENLIGHT_TEST_CLASSPATH`, greenlight with detekt's classpath
over `typed-src` and over `probe/typed-platform-src`, inferred types through Java members, golden
`expected-platform.xml`: no finding more than detekt),
`a_config_delegate_with_a_transform_reads_what_detekt_reads`,
`a_baseline_is_rewritten_where_a_typed_rule_withheld_unless_entries_would_be_lost`,
`a_typed_rule_that_may_throw_past_a_withheld_node_stops`. Unit
tests: `types.rs` (`builtin_assumptions_stay_out_of_the_worker_cache`), `detekt/analysis.rs`,
`admit.rs`
(`the_analysis_api_subset_is_admitted_in_a_typed_rule_and_nothing_else_of_it`,
`an_imported_extension_row_competes_with_a_project_extension_only_where_imported`), and the
end-to-end `a_modules_own_is_override_binds_unless_detekts_is_imported` in `tests/rulesrc.rs`.

**`isOverride` / `isConstant` beside a project extension.** detekt's are top-level extensions of
`dev.detekt.psi`, which Kotlin sees only in a file that imports them (explicitly or by a star
import of the package). A file that does not sees only the project's own extension of the name,
which binds as before (apk-analyzer's `MutableFlowExposure`). Where both are seen, the candidates
of the best scope level win, in Kotlin's order: a member extension of an implicit receiver, then
explicit imports, then the file's package, then star imports. Both at the same level, or an
implicit-receiver call (`isOverride()` with no receiver) beside an imported row, is
`static-dispatch`.

**Corpus partition** (`tools/rulesrc/CORPUS-PARTITION.md`): 170 of 325 rules admitted, the same
rules as v0.3.0. 56 rules stay `typed` (69 before): the 13 others now pass the Analysis API gate
and are refused at their next blocker, an unknown member (66 rules, 53 before). The language-only
ceiling is 205 (199 before).

**Left out.** A constructor parameter of a class extending `kotlin.Enum` or `kotlin.Annotation`
with no classpath (Sem cannot complete the supertypes) and `catch (e: Exception)` (not a built-in)
are withheld; an inferred `Boolean` through a Java member, even one the compiler types as a
plain `Boolean` (a Java `boolean` result, `ArrayList.get`, `Optional.get`), is withheld; code
skipped by a withholding that throws other than by design (a failing `as`, `first()` on an empty
list, a stdlib call's own exception) is not seen, so where detekt would fail the run there,
greenlight still reports the rule's other findings; `ClassId.toString()` is not modelled (stops); a
symbol, a call info or a variable access used after its session, and `resolveToSymbol()` or
`resolveToCall()` of a name that resolves to a property, `it`, a library or top-level declaration,
of a callee, a type or a package segment, stop or are withheld where detekt answers; `isOverride` / `isConstant` beside a
project extension of the same name at the same scope level is `static-dispatch` (above).
