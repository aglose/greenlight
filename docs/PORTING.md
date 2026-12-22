# Porting a rule to greenlight

A greenlight rule reports what the detekt rule or Android lint issue of the same id reports: the same
findings, on the same lines and columns. A port is done when `greenlight parity` says so, on real code.

## The shape of a rule

One file per rule, `src/rules/detekt/<rule_id_in_snake_case>.rs`, already generated with the rule's
id, rule set, default-on flag and default excludes. To implement it:

- set `IMPLEMENTED` to `true`;
- give `Rule` fields for its options, read them in `configure` with the same keys and defaults as
  the original (`cfg.int("allowedLines", 60)`, `cfg.bool(…)`, `cfg.str(…)`, `cfg.list(…)`), and
  make `Default` call `configure(&RuleConfig::empty())` so the defaults live in one place;
- name the node kinds it wants in `kinds()`, and do the work in `node(f, n, out)`, which is called
  once for every node of those kinds; or implement `file(f, out)` for a rule about lines, comments
  or the file as a whole;
- report with `out.node(f, n, msg)` (at the node's first token), `out.name(f, decl, msg)` (at a
  declaration's name), `out.tok(f, n, tok, msg)` or `out.at(n, byte_offset, msg)`.

`src/rules/detekt/magic_number.rs` is the worked example. Read it first.

Rules hold no per-file state: one instance serves every thread at once (`&self`). Anything a rule
needs to remember within a file it recomputes from the tree, which is cheap (see below).

Suppression is not the rule's business. `@Suppress("RuleId")`, detekt's `ignoreAnnotated` and
`ignoreFunction`, and per-rule `excludes`/`includes` are applied by the engine to whatever a rule
reports, using the node passed to `out`: pass the node the original passes to `Entity.from` /
`Entity.atName`, because that is the node whose ancestors are searched for annotations.

## The tree

`f.tree` is the file's syntax tree as flat arrays in pre-order. A node is a `u32` index.

    f.tree.k(n)                 its kind (K::Fun, K::Call, …)
    f.tree.parent_of(n)         Option<u32>
    f.tree.children(n)          iterator over direct children, in source order
    f.tree.child(n, K::X)       first direct child of a kind
    f.tree.first_child(n) / last_child(n)
    f.tree.descendants(n)       a Range<u32>: every node inside n, in source order
    f.tree.end[n]               one past n's last descendant (the next sibling, if any)
    f.tree.ancestor(n, &[K::A, K::B])   nearest enclosing node of one of these kinds
    f.text(n) / f.text_str(n)   its source text (bytes / &str), exactly as written
    f.span(n)                   (start, end) byte offsets
    f.start_line(n) / f.end_line(n)     1-based lines
    f.tok_range(n)              its tokens, as a range of token indices
    f.tok(i)                    a token: .kind (T::Plus, T::Ident, …), .start, .end, .soft(), .nl_before()
    f.tok_text(i)               a token's text
    f.own_token(n, T::X)        first token of a kind that is n's own (not inside a child)
    f.name(decl)                a declaration's name, without backticks (None if anonymous)
    f.name_node(decl)           its K::Name node
    f.has_modifier(decl, Soft::Private)   a modifier keyword on a declaration
    f.annotations(decl)         its K::AnnotationEntry nodes;  f.annotation_name(entry) -> b"Composable"
    f.has_annotation(decl, &[b"Composable"])
    f.op(n) / f.op_kind(n) / f.op_text(n)   the operator of a Binary/Prefix/Postfix/IsExpr/BinaryWithType
    f.lexed.comments            every comment: .start, .end, .kind (Line, Block, KDoc)
    f.lexed.line_starts         byte offset of each line; f.lexed.line_of(offset)
    f.lexed.line_col(src, off)  1-based line and column as detekt and lint count them: the column
                                in UTF-16 code units (an emoji is two), a byte-order mark not counted

A subtree is a contiguous slice, so "count the `if`s in this function" is a loop over
`f.tree.descendants(fun)` comparing one-byte kinds. Prefer that to recursion.

`src/rules/psi.rs` (in the prelude) has the questions rules keep asking, named as PSI names them:
`is_local`, `is_top_level`, `is_script_member`, `script_block`, `non_strict_parent`,
`strict_parent`, `is_override`, `value_params`, `receiver_type`, `return_type`, `declared_type`,
`body_block`, `body_expression`, `initializer`, `is_expression`, `is_interface`, `is_enum`,
`is_companion`, `members`, `statements`, `callee_name`, `value_args`, `arg_expression`,
`is_named_arg`, `qualified_parts`, `deparenthesize`, `line_span`, `plain_string`,
`psi_child_count`, `is_call_element`; and for comments (see below) `psi_start`, `comment_binder`,
`trailing_binder_at`, `trailing_end`, `innermost_at`, `psi_kdoc`, `doc_comment`, `kdoc_owner`,
`free_kdocs`. `crate::kotlin::kdoc` reads inside a doc comment.

## How the tree maps to the Kotlin compiler's PSI

The kinds are the compiler's element types under shorter names, nested the same way, so a rule
written against PSI ports line by line. `greenlight dump File.kt` prints a file's tree; use it.

| PSI | greenlight |
| --- | --- |
| `KtFile` | `K::File` (children: `FileAnnotationList`?, `PackageDirective`?, `ImportList`?, declarations) |
| `KtScript` > `KtBlockExpression` | `K::Script` > `K::Block`: a `.kts` parsed with `KtWorkspace::parse_script` (after its package and imports) |
| `KtScriptInitializer` | `K::ScriptInitializer`: an expression statement at a script's top level |
| `KtClass` (class or interface) | `K::Class`; `is_interface(f, n)`, `is_enum(f, n)`, `f.has_modifier(n, Soft::Data)` |
| `KtObjectDeclaration` | `K::ObjectDeclaration` (also the node inside an `ObjectLiteral`, as in PSI) |
| `KtNamedFunction` (named, or anonymous `fun (…)`) | `K::Fun` |
| `KtProperty` | `K::Property`; `is_local(f, n)` |
| `KtDestructuringDeclaration` / `…Entry` | `K::DestructuringDeclaration` / `K::DestructuringEntry` |
| `KtTypeAlias` | `K::TypeAlias` |
| `KtPrimaryConstructor` / `KtSecondaryConstructor` | `K::PrimaryConstructor` / `K::SecondaryConstructor` |
| `KtClassInitializer` | `K::ClassInitializer` (child: `Block`) |
| `KtEnumEntry` | `K::EnumEntry` (children: `ModifierList`?, `Name`, `ValueArgumentList`?, `ClassBody`?); its tokens run to the `,` after it and the `;` that ends the entries, as in PSI |
| `KtPropertyAccessor` | `K::PropertyAccessor`; getter or setter by `f.own_token`'s soft keyword (`Soft::Get`/`Soft::Set`) |
| `KtPropertyDelegate` | `K::PropertyDelegate` |
| `KtClassBody` | `K::ClassBody` (children: declarations, and `CompanionBlock`s, which are not declarations) |
| `COMPANION_BLOCK` (`companion { … }`, a Kotlin 2.3 preview) | `K::CompanionBlock` (children: `ModifierList`, `ClassBody`) |
| `KtContractEffectList` / `KtContractEffect` (`fun f() contract [ … ]`) | `K::ContractEffectList` / `K::ContractEffect` |
| `KtModifierList` | `K::ModifierList` (children: annotation entries; the modifier keywords are its own tokens) |
| `KtAnnotationEntry` / `KtAnnotation` (`@[…]`) | `K::AnnotationEntry` / `K::Annotation`; an entry's type arguments are inside its user type (`@Gen<Int>`: `TypeReference > UserType > [NameRef, TypeArgumentList]`). `f.annotations(decl)` is `annotationEntries` (the modifier list's own entries and those of its `@[…]`), `f.annotation_name(entry)` the `shortName` |
| `KtParameterList` / `KtParameter` | `K::ValueParameterList` / `K::ValueParameter` (functions, constructors, lambdas, `catch`, `for`, setters, function types) |
| `KtTypeParameterList` / `KtTypeParameter` | `K::TypeParameterList` / `K::TypeParameter` |
| `KtTypeConstraintList` / `KtTypeConstraint` | `K::TypeConstraintList` / `K::TypeConstraint` |
| `KtSuperTypeList`, `KtSuperTypeCallEntry`, `KtSuperTypeEntry`, `KtDelegatedSuperTypeEntry` | the same names |
| `KtTypeReference`, `KtUserType`, `KtNullableType`, `KtFunctionType`, `KtDynamicType` | the same names. A function type holds its context receivers; its receiver is `FunctionTypeReceiver > TypeReference`; a nullable receiver keeps its `?` (`fun String?.f()`: `TypeReference "String?" > NullableType`) |
| `KtTypeArgumentList` / `KtTypeProjection` | the same names |
| `KtBlockExpression` | `K::Block` |
| `KtIfExpression` | `K::If` (children: `Condition`, `Then`, `Else`?, each wrapping one expression, as PSI's container nodes do; the `Condition` is the expression without the parentheses, which are the `if`'s own tokens; a `Then` takes a `;` before `else`) |
| `KtWhenExpression` / `KtWhenEntry` | `K::When` (children: subject?, entries) / `K::WhenEntry` (children: conditions, `WhenGuard`?, body) |
| `KtWhenConditionWithExpression` / `…InRange` / `…IsPattern` | `K::WhenConditionExpr` / `K::WhenConditionInRange` (an `OperationRef` for `in`/`!in`, then the expression) / `K::WhenConditionIsPattern`; an `else` entry has no condition child; a `;` after an entry is not in it |
| `KtForExpression` | `K::For` (children: `ValueParameter`, `LoopRange`, `Body`) |
| `KtWhileExpression` / `KtDoWhileExpression` | `K::While` (`Condition`, `Body`) / `K::DoWhile` (`Body`, `Condition`; no `Body` when `while` follows `do` directly) |
| `KtTryExpression`, `KtCatchClause`, `KtFinallySection` | `K::Try` (children: `Block`, `Catch`…, `Finally`?), `K::Catch` (`ValueParameterList`, `Block`), `K::Finally` (`Block`) |
| `KtReturnExpression`, `KtThrowExpression`, `KtBreakExpression`, `KtContinueExpression` | `K::Return`, `K::Throw`, `K::Break`, `K::Continue` (a label is a `LabelQualifier` child) |
| `KtBinaryExpression` | `K::Binary` (children: left, `OperationRef`, right) |
| `KtBinaryExpressionWithTypeRHS` (`as`, `as?`) | `K::BinaryWithType` (expr, `OperationRef`, `TypeReference`) |
| `KtIsExpression` | `K::IsExpr` (expr, `OperationRef`, `TypeReference`) |
| `KtPrefixExpression` / `KtPostfixExpression` | `K::Prefix` (`OperationRef`, expr) / `K::Postfix` (expr, `OperationRef`) |
| `KtOperationReferenceExpression` | `K::OperationRef`; use `f.op_kind(n)` / `f.op_text(n)` on the parent |
| `KtCallExpression` | `K::Call` (children: callee, `TypeArgumentList`?, `ValueArgumentList`?, `LambdaArgument`…) |
| `KtDotQualifiedExpression` / `KtSafeQualifiedExpression` | `K::DotQualified` / `K::SafeQualified` (receiver, selector) |
| `KtArrayAccessExpression` | `K::ArrayAccess` (array, `Indices`) |
| `KtValueArgumentList` / `KtValueArgument` / `KtValueArgumentName` | the same names; a `ValueArgumentName` holds a `NameRef` |
| `KtLambdaArgument` | `K::LambdaArgument` (it is a `KtValueArgument` too: treat it as one where PSI would) |
| `KtLambdaExpression` > `KtFunctionLiteral` | `K::Lambda` > `K::FunctionLiteral` (children: `ValueParameterList`?, `Block`). As the body of a branch or loop, braces without parameters are a `Block`, even behind annotations and one label (`x -> @Composable { … }` is `Annotated > Block`); lambda parameters take no modifiers or annotations (a list with one is not a parameter list) |
| `KtParenthesizedExpression` | `K::Parenthesized` |
| `KtStringTemplateExpression` | `K::StringTemplate`; entries `LiteralStringEntry`, `EscapeStringEntry`, `ShortTemplateEntry` (`$x`, holding a `NameRef`, or `This` for `$this`), `LongTemplateEntry` (`${…}`). As the compiler's lexer cuts them, a raw string has a literal entry per line and per line break, and a backslash or a lone `"` in it is an entry of its own (`plain_string` joins them) |
| `KtConstantExpression` | `K::IntConst`, `K::FloatConst`, `K::BoolConst`, `K::CharConst`, `K::Null` |
| `KtNameReferenceExpression` (`KtSimpleNameExpression`) | `K::NameRef` |
| `KtThisExpression` / `KtSuperExpression` | `K::This` / `K::Super` |
| `KtObjectLiteralExpression` | `K::ObjectLiteral` (child: `ObjectDeclaration`) |
| `KtCallableReferenceExpression` / `KtClassLiteralExpression` | `K::CallableRef` / `K::ClassLiteral` |
| `KtLabeledExpression` / `KtAnnotatedExpression` | `K::Labeled` / `K::Annotated` |
| `KtCollectionLiteralExpression` | `K::CollectionLiteral` |
| `KtImportDirective`, `KtPackageDirective` | `K::ImportDirective`, `K::PackageDirective`: read their text; an alias is a `Name` child |

The parser follows the compiler's (`KotlinParsing`, `KotlinExpressionParsing`) decision for
decision, error recovery included: on HomeSafe, Element X (6,029 `.kt` and `.kts` files) and the
1,525 fixture files, greenlight's tree prints the same as the compiler's (with the differences below
applied), apart from where the compiler's recovery from errors places empty error markers. The
evidence is `tools/psidump` (the compiler's own parser, from detekt's jar, printing its tree in
`greenlight dump`'s format) and the corpus in `tests/parser/` (`cargo test --test parser`), one small
file per case, each with the compiler's tree beside it.

Where greenlight's tree differs from PSI, and what to do about it:

- **Names are nodes.** A declaration's name is a `K::Name` child; in PSI it is a leaf, not a
  child. When a rule counts PSI children (`element.children.size`), use `psi_child_count(f, n)`.
- **Leaves are tokens, not nodes.** Keywords, punctuation and whitespace are not in the tree.
  Find a keyword with `f.own_token(n, T::Val)`; walk tokens with `f.tok_range(n)`. The tokens
  are the compiler's lexer's, with these differences: `?.` is one token (`T::SafeAccess`) except
  where a type ends in it (a nullable receiver, `A?.(B) -> C`), where the parser splits it into
  `?` and `.` as the compiler reads it; `!!`, `?:`, `as?`, `!in` and `!is` are one token each (a
  prefix `!!x` is split into two `!`). A `$name` template is a `T::ShortTemplate` (`$`) and the
  name; `;;` is `T::DoubleSemi`; a character that is no token (a no-break space, a lone `$`, an
  empty pair of backticks) and `$name` outside a string are `T::Unknown`.
- **Comments are not in the tree** but are bound to declarations in PSI, by the parser's comment
  binders: a declaration's text starts at the comments bound to it, and `Entity.from(declaration)`
  therefore reports there. `psi_start(f, n)` is that offset (`out.at(n, psi_start(f, n), msg)`)
  for any node: declarations at the top level, in a class body or a block, enum entries and
  accessors take their doc comment, or else the plain comments directly above; a parameter
  (of a function, constructor, `catch` or function type), a local variable, a script's top-level
  property and a `when` subject take only a doc comment; a lambda's, `for`'s or setter's
  parameter, a primary constructor, a type parameter and an object literal's object take none;
  and nothing is bound when an enclosing node starts at the same token, or an empty one (an empty
  branch, an error) sits there (`comment_binder`, `trailing_binder_at` for the plain comments
  after a declaration on its line). `Entity.atName(decl)` is `out.name(f, decl, msg)`. For "the
  last child is a comment"-style checks, look in `f.lexed.comments` by offset.
- **The entity also names the finding in a baseline**, by the signature of the element it was
  made from, and two entities at the same place can be named differently. Say which one the
  original has: `Entity.atName(decl)` is `out.name` (named by the declaration);
  `Entity.from(decl.nameIdentifier)` is `out.name_leaf` (named by the identifier, after the
  classes around it); `Entity.from(leaf)` for a keyword or operator is `out.tok` (named by the
  leaf); `Entity.from(leaf, element)` is `out.at(element, offset, msg)` (reported at the leaf,
  named by the element); `Entity.from(element, other)` for two nodes is `out.node(f, element, msg)`
  followed by `out.sig_node(other)`. The report cannot tell these apart; detekt's baseline for
  the fixture can (`--create-baseline`, see PORTING-TYPES.md).
- **A doc comment is an element in PSI** (a `KDoc`, which `children` and descendant walks see),
  a plain comment a leaf. A bound one is the first child of its declaration (`psi_kdoc`; the
  declaration's `docComment` is `doc_comment`, which also finds one written inside its header),
  any other is a child of the node around it (`free_kdocs`); `psi_child_count` counts it.
  detekt's visitor descends into it too: a link's name (`[foo]`) is a `KDocName`, a
  `KtElement`. `crate::kotlin::kdoc` reads a doc comment as the compiler's KDoc lexer and parser
  do: tokens, tags (name, subject), sections, links.
- `KtSecondaryConstructor` always has a `KtConstructorDelegationCall` in PSI, empty when the
  source has none; here `ConstructorDelegationCall` exists only when written.
- `KtFile` always has a package directive and an import list in PSI, empty when absent; here
  they exist only when written. A package directive's children are its modifier list, if any,
  and errors: read its name from its tokens.
- An annotation entry's callee is `KtConstructorCalleeExpression > KtTypeReference` in PSI; here
  the `TypeReference` is the entry's direct child. Likewise a `SuperTypeCallEntry`.
- An enum entry's arguments hang off `KtInitializerList > KtSuperTypeCallEntry` in PSI; here the
  `ValueArgumentList` is the entry's direct child.
- `this`/`super` have an inner name reference in PSI; here they are leaves (plus a
  `LabelQualifier` child for `this@Outer`, and a `TypeReference` for `super<Base>`). A label is
  a `LabelQualifier` leaf (PSI has a `LABEL` inside).
- `context(…)` is `K::ContextReceiverList` (PSI's `CONTEXT_PARAMETER_LIST`, also known as
  `CONTEXT_RECEIVER_LIST`); a context parameter is a `ValueParameter` in it, a context receiver
  just its `TypeReference` (without PSI's `CONTEXT_RECEIVER` around it).
- A `.kts` file is `KtScript > KtBlockExpression` in PSI, and so here when it is parsed with
  `KtWorkspace::parse_script` (`f.script`): its expression statements are `ScriptInitializer`s,
  and its declarations are neither local nor top-level (`is_script_member`; `is_local` and
  `is_top_level` answer as PSI's `isLocal` / `isTopLevel`). Parsed with `parse`, as a `.kt`
  file, a statement at the top level is not Kotlin: the compiler makes an error of each of its
  tokens; here it is read as an expression inside an `Error`.
- `isLocal`, `isTopLevel`, `isOverride()` and friends are functions in `psi.rs`, not node kinds.

detekt reads every file with its line breaks converted to `\n` (`\r\n` and a lone `\r`): what a
rule quotes from the source must not contain `\r`.

If the tree is wrong for some code (not merely different from PSI in a way listed above), that is
a parser bug: say so in your report, with the smallest source that shows it. Do not work around
it in a rule.

## Checking a port

Build, then compare with what detekt itself reported on real code:

    cargo build --release
    ./target/release/greenlight parity <project> --all-rules --only RuleA,RuleB \
        --include '<globs the oracle was run on>' --detekt-report <oracle.xml> --examples

The table lists, per rule, the findings both tools made, the ones only detekt made (`missed`) and
the ones only greenlight made (`extra`), with examples of each as `file:line:col`. `col ok` counts the
matches that also agree on the column. The goal is `missed = 0`, `extra = 0`, and `col ok = both`.

Read the original's source for every branch, including its helper functions and the options it
honours; then read the examples that differ and find out why. Typical causes: an option's default,
which node the finding is reported at (name, declaration start including comments, a keyword), a
PSI class that covers more node kinds than its name suggests (`KtNamedFunction` is also an
anonymous function; `KtValueArgument` is also a lambda argument; `KtObjectDeclaration` is also the
inside of an object literal; `KtCallElement` is also an annotation entry and a supertype call), or
a count that includes or excludes a nested element.

Reproduce the original exactly, quirks included, and say in a comment what the quirk is. A rule
that reports what detekt "should" report is a different rule.

A rule the code under test never triggers proves nothing. For those, write small Kotlin files that
do trigger it (the original's own tests are the best source of cases), run detekt's CLI on them to
get an oracle, and compare the same way.

### The commands

The project oracles (detekt 2.0.0-alpha.7, every rule on, default options, no type resolution):

    # The project oracles are not in the repository. Set GREENLIGHT_ORACLES to the directory that
    # holds them (scripts/verify.sh lists the files). Without them, check the port with fixtures.
    S=$GREENLIGHT_ORACLES
    # HomeSafe: 1,273 files, 32,059 findings
    ./target/debug/greenlight parity "$HOMESAFE" --all-rules \
        --include '*/src/**/*.kt,features/*/src/**/*.kt' \
        --detekt-report $S/oracle/homesafe-detekt-all.xml --only RuleA,RuleB --examples
    # Element X: 4,400 files, 25,266 findings
    ./target/debug/greenlight parity "$ELEMENT_X" --all-rules \
        --exclude 'tools/**,**/build/**' \
        --detekt-report $S/oracle/elementx-detekt-all.xml --only RuleA,RuleB --examples

Both source trees are read-only: never write into them.

A fixture, for a rule (or a branch of one) the projects never trigger. Keep it in the crate, with
detekt's own report beside it:

    # detekt itself: fetched once and checksum-verified, then kept in target/. JAVA_HOME is a JDK 21.
    DETEKT=$(tools/rulesrc/fetch.sh 2.0.0-alpha.7)
    mkdir -p tests/fixtures/detekt/RuleA && cd tests/fixtures/detekt/RuleA
    # write Cases.kt (and more files if the rule is about files); config.yml only if a
    # non-default option is under test
    "$JAVA_HOME/bin/java" -jar "$DETEKT" --input "$PWD" --all-rules --base-path "$PWD" \
        --report checkstyle:"$PWD/expected.xml" --fail-on-severity Never      # add: --config config.yml

    # from the crate root
    ./target/debug/greenlight parity tests/fixtures/detekt/RuleA --all-rules --only RuleA \
        --detekt-report tests/fixtures/detekt/RuleA/expected.xml --examples   # add: --detekt-config …/config.yml

The table also counts matching messages (`msg ok`): port the message text exactly, including
what detekt interpolates into it.

detekt's own tests for a rule are in the detekt source next to the rule
(`…/src/test/kotlin/…/<Rule>Spec.kt`): the best source of cases, both the ones that must report
and the ones that must not.

`cargo build` (the dev profile) is all a port needs.
