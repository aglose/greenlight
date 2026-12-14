//! The helpers compose-rules (io.nlopez.compose.rules 0.6.8) shares between its rules, for the
//! `compose_*` rule files: `io.nlopez.compose.core.util` (what counts as a composable, a preview,
//! a content emitter, a modifier parameter, a lambda type, …) and the detekt flavour's option
//! reading (`DetektComposeKtConfig`), its reporting (`DetektRule`) and the parts of the compiler's
//! PSI utilities they call (`KtPsiUtil.isLocal`, `isPublic`, `visibilityModifierType`).
//!
//! Source: https://github.com/mrmans0n/compose-rules/tree/v0.6.8, under
//! rules/common/src/main/kotlin/io/nlopez/compose/core/ and rules/detekt/.

use crate::rules::prelude::*;

pub(crate) fn contains(hay: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || crate::classpath::contains(hay, needle)
}

// --- Options (DetektComposeKtConfig) -------------------------------------------------------------

/// `DetektComposeKtConfig.getList` / `getSet`: a YAML list as it is, or a string split at `,` and
/// `;`, each part trimmed, empty parts dropped; nothing when absent.
pub(crate) fn cfg_set(cfg: &RuleConfig, key: &str) -> Vec<String> {
    if !cfg.has(key) {
        return Vec::new();
    }
    // `str` answers its default for a list, which a string option cannot hold.
    let marker = "\u{0}<list>";
    let s = cfg.str(key, marker);
    if s != marker {
        return s.split([',', ';']).map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
    }
    cfg.list(key, &[])
}

pub(crate) fn in_set(set: &[String], name: &[u8]) -> bool {
    set.iter().any(|s| s.as_bytes() == name)
}

// --- Annotations (KtAnnotateds.kt, Previews.kt) --------------------------------------------------

/// `KtAnnotated.annotationEntries`: the entries of the node's (first) modifier list, those inside
/// `@[…]` groups included, in source order.
pub(crate) fn annotation_entries<'a>(f: &'a KtFile, owner: u32) -> impl Iterator<Item = u32> + 'a {
    let list = f.tree.child(owner, K::ModifierList);
    list.into_iter().flat_map(move |l| f.tree.children(l)).flat_map(move |c| {
        let (direct, group) = match f.tree.k(c) {
            K::AnnotationEntry => (Some(c), None),
            K::Annotation => (None, Some(c)),
            _ => (None, None),
        };
        direct.into_iter().chain(group.into_iter().flat_map(move |g| f.tree.children(g).filter(move |&e| f.tree.k(e) == K::AnnotationEntry)))
    })
}

/// `KtAnnotationEntry.calleeExpression?.text`: the annotation's type as written, type arguments
/// included (no use-site target, no arguments).
pub(crate) fn annotation_callee_text<'a>(f: &KtFile<'a>, entry: u32) -> &'a [u8] {
    f.tree.child(entry, K::TypeReference).map_or(b"", |t| f.text(t))
}

/// `KtAnnotated.isComposable`: an annotation whose callee text is exactly `Composable`.
pub(crate) fn is_composable(f: &KtFile, owner: u32) -> bool {
    annotation_entries(f, owner).any(|e| annotation_callee_text(f, e) == b"Composable")
}

/// `KtAnnotated.isAnnotatedWith(names)`: an annotation whose callee text is one of the names.
pub(crate) fn is_annotated_with(f: &KtFile, owner: u32, names: &[String]) -> bool {
    !names.is_empty() && annotation_entries(f, owner).any(|e| in_set(names, annotation_callee_text(f, e)))
}

/// `KtAnnotated.isPreview`: an annotation whose callee text contains `Preview`.
pub(crate) fn is_preview(f: &KtFile, owner: u32) -> bool {
    annotation_entries(f, owner).any(|e| contains(annotation_callee_text(f, e), b"Preview"))
}

/// `KtAnnotated.hasPreviewWrapper`: an annotation whose callee text contains `PreviewWrapper`.
pub(crate) fn has_preview_wrapper(f: &KtFile, owner: u32) -> bool {
    annotation_entries(f, owner).any(|e| contains(annotation_callee_text(f, e), b"PreviewWrapper"))
}

// --- Functions (KtFunctions.kt) ------------------------------------------------------------------

/// Whether a node kind is a `KtFunction`: a named or anonymous `fun`, a constructor, or the
/// function literal of a lambda.
pub(crate) fn is_function_kind(k: K) -> bool {
    matches!(k, K::Fun | K::PrimaryConstructor | K::SecondaryConstructor | K::FunctionLiteral)
}

/// A `KtFunction` that is `@Composable` (what `DetektRule` hands to `visitComposable`). A function
/// literal has no modifier list, so it never is.
pub(crate) fn is_composable_function(f: &KtFile, n: u32) -> bool {
    matches!(f.tree.k(n), K::Fun | K::PrimaryConstructor | K::SecondaryConstructor) && is_composable(f, n)
}

/// `DetektRule`'s emitter reports a `KtNamedDeclaration` with `Entity.atName`: at its name, or,
/// without one (a constructor, an anonymous function, a destructured parameter), where the
/// compiler's tree starts it, at the comments its parser binds to it.
pub(crate) fn report_at_name(f: &KtFile, decl: u32, out: &mut Sink, msg: impl Into<String>) {
    let off = match f.name_node(decl) {
        Some(nm) => f.span(nm).0,
        None => psi_start(f, decl),
    };
    out.at(decl, off, msg);
}

/// `KtFunction.name`: a function's name; a constructor's is its class's.
pub(crate) fn fun_name<'a>(f: &KtFile<'a>, n: u32) -> Option<&'a [u8]> {
    match f.tree.k(n) {
        K::PrimaryConstructor | K::SecondaryConstructor => {
            let class = f.tree.ancestor(n, &[K::Class, K::ObjectDeclaration, K::EnumEntry])?;
            f.name(class)
        }
        _ => f.name(n),
    }
}

/// `KtNamedDeclaration.nameAsSafeName.asString()` for a function: its name, a constructor's
/// class name, or `<no name provided>`.
pub(crate) fn safe_name<'a>(f: &KtFile<'a>, decl: u32) -> &'a [u8] {
    fun_name(f, decl).unwrap_or(b"<no name provided>")
}

/// `KtFunction.typeReference`: a named function's declared return type.
pub(crate) fn fun_type_reference(f: &KtFile, n: u32) -> Option<u32> {
    if f.tree.k(n) == K::Fun {
        return_type(f, n)
    } else {
        None
    }
}

/// `KtFunction.returnsValue`: a declared return type other than the text `Unit`.
pub(crate) fn returns_value(f: &KtFile, n: u32) -> bool {
    fun_type_reference(f, n).map_or(false, |t| f.text(t) != b"Unit")
}

/// `KtFunction.hasBlockBody()`: a named function without `=` (so also one without any body); a
/// constructor with a body.
pub(crate) fn has_block_body(f: &KtFile, n: u32) -> bool {
    match f.tree.k(n) {
        K::Fun => f.own_token(n, T::Eq).is_none(),
        K::SecondaryConstructor => f.tree.child(n, K::Block).is_some(),
        _ => false,
    }
}

/// `KtDeclarationWithBody.bodyBlockExpression`.
pub(crate) fn fun_body_block(f: &KtFile, n: u32) -> Option<u32> {
    match f.tree.k(n) {
        K::Fun | K::SecondaryConstructor | K::FunctionLiteral | K::PropertyAccessor => f.tree.child(n, K::Block),
        _ => None,
    }
}

/// `KtFunction.bodyExpression`.
pub(crate) fn fun_body_expression(f: &KtFile, n: u32) -> Option<u32> {
    match f.tree.k(n) {
        K::Fun => body_expression(f, n),
        K::SecondaryConstructor | K::FunctionLiteral => f.tree.child(n, K::Block),
        _ => None,
    }
}

/// `KtFunction.hasReceiverType`.
pub(crate) fn has_receiver_type(f: &KtFile, n: u32) -> bool {
    f.tree.k(n) == K::Fun && receiver_type(f, n).is_some()
}

/// `KtFunction.definedInInterface`: a member of an interface's body.
pub(crate) fn defined_in_interface(f: &KtFile, fun: u32) -> bool {
    let Some(body) = f.tree.parent_of(fun).filter(|&p| f.tree.k(p) == K::ClassBody) else { return false };
    f.tree.parent_of(body).map_or(false, |c| f.tree.k(c) == K::Class && is_interface(f, c))
}

/// `KtNamedFunction.isNested`: inside another named function.
pub(crate) fn is_nested(f: &KtFile, fun: u32) -> bool {
    f.tree.ancestor(fun, &[K::Fun]).is_some()
}

/// `KtNamedFunction.hasAnyContextArguments`: context receivers or parameters, or a text that
/// starts with `context(`.
pub(crate) fn has_any_context_arguments(f: &KtFile, fun: u32) -> bool {
    let Some(list) = f.tree.child(fun, K::ModifierList) else { return false };
    let Some(ctx) = f.tree.child(list, K::ContextReceiverList) else { return false };
    f.tree.first_child(ctx).is_some() || (psi_start(f, fun) == f.span(fun).0 && f.span(ctx).0 == f.span(fun).0)
}

// --- Parameters (KtParameters.kt, KtCallableDeclarations.kt) -------------------------------------

/// `KtParameter.typeReference?.text`.
pub(crate) fn param_type_text<'a>(f: &KtFile<'a>, param: u32) -> Option<&'a [u8]> {
    declared_type(f, param).map(|t| f.text(t))
}

/// `KtParameter.name` (unquoted), or the names of a destructured parameter's entries.
pub(crate) fn param_names<'a>(f: &'a KtFile, param: u32) -> impl Iterator<Item = &'a [u8]> + 'a {
    let own = f.name(param);
    let entries = if own.is_none() { f.tree.child(param, K::DestructuringDeclaration) } else { None };
    own.into_iter().chain(entries.into_iter().flat_map(move |d| f.tree.children(d).filter_map(move |e| f.name(e))))
}

/// `KtParameter.hasDefaultValue()`.
pub(crate) fn has_default_value(f: &KtFile, param: u32) -> bool {
    f.own_token(param, T::Eq).is_some()
}

/// `KtParameter.defaultValue`.
pub(crate) fn default_value(f: &KtFile, param: u32) -> Option<u32> {
    let eq = f.own_token(param, T::Eq)?;
    f.tree.children(param).find(|&c| f.tree.tok_start[c as usize] > eq && is_expression(f.tree.k(c)))
}

/// A parameter's PSI text: from the doc comment the parser binds to it, if any.
pub(crate) fn param_text<'a>(f: &KtFile<'a>, param: u32) -> &'a [u8] {
    &f.src[psi_start(f, param) as usize..f.span(param).1 as usize]
}

// --- Calls (KtCallExpressions.kt) ----------------------------------------------------------------

/// `KtCallExpression.calleeExpression`: the call's first child.
pub(crate) fn callee(f: &KtFile, call: u32) -> Option<u32> {
    let c = f.tree.first_child(call)?;
    if matches!(f.tree.k(c), K::ValueArgumentList | K::LambdaArgument | K::TypeArgumentList) {
        None
    } else {
        Some(c)
    }
}

/// `KtCallExpression.calleeExpression?.text`.
pub(crate) fn callee_text<'a>(f: &KtFile<'a>, call: u32) -> Option<&'a [u8]> {
    callee(f, call).map(|c| f.text(c))
}

/// `calleeExpression?.text?.first()?.isUpperCase()`: whether the first UTF-16 unit of the callee
/// text is upper case. A character outside the Basic Multilingual Plane (`𝐀`) starts with a high
/// surrogate, which never is.
pub(crate) fn callee_starts_upper(f: &KtFile, call: u32) -> bool {
    let first = callee_text(f, call).and_then(|t| std::str::from_utf8(t).ok()).and_then(|s| s.chars().next());
    first.map_or(false, |c| c.len_utf16() == 1 && java::is_upper_case(c))
}

/// `KtCallExpression.valueArguments`: the arguments in parentheses, then the trailing lambdas.
pub(crate) fn call_args<'a>(f: &'a KtFile, call: u32) -> impl Iterator<Item = u32> + 'a {
    value_args(f, call).chain(f.tree.children(call).filter(move |&c| f.tree.k(c) == K::LambdaArgument))
}

/// `KtValueArgument.getArgumentExpression()` (a lambda argument's is its expression, label or
/// annotations included).
pub(crate) fn arg_expr(f: &KtFile, arg: u32) -> Option<u32> {
    if f.tree.k(arg) == K::LambdaArgument {
        f.tree.first_child(arg)
    } else {
        arg_expression(f, arg)
    }
}

/// `getArgumentName()?.text`.
pub(crate) fn arg_name<'a>(f: &KtFile<'a>, arg: u32) -> Option<&'a [u8]> {
    f.tree.child(arg, K::ValueArgumentName).map(|n| f.text(n))
}

/// `KtLambdaArgument.getLambdaExpression()`: the lambda, through labels and annotations.
pub(crate) fn lambda_of_argument(f: &KtFile, arg: u32) -> Option<u32> {
    let mut e = f.tree.first_child(arg)?;
    loop {
        match f.tree.k(e) {
            K::Lambda => return Some(e),
            K::Labeled | K::Annotated => e = f.tree.last_child(e)?,
            _ => return None,
        }
    }
}

/// `KtLambdaExpression.bodyExpression`: the block of its function literal.
pub(crate) fn lambda_body(f: &KtFile, lambda: u32) -> Option<u32> {
    let lit = f.tree.child(lambda, K::FunctionLiteral)?;
    f.tree.child(lit, K::Block)
}

/// `lambdaArguments.singleOrNull()?.getLambdaExpression()?.bodyExpression`.
pub(crate) fn single_lambda_body(f: &KtFile, call: u32) -> Option<u32> {
    let mut args = f.tree.children(call).filter(|&c| f.tree.k(c) == K::LambdaArgument);
    let first = args.next()?;
    if args.next().is_some() {
        return None;
    }
    lambda_of_argument(f, first).and_then(|l| lambda_body(f, l))
}

/// Whether a node is a `KtReferenceExpression` (a simple name, a call, an array access, a
/// collection literal or an operation reference).
pub(crate) fn is_reference(k: K) -> bool {
    matches!(k, K::NameRef | K::Call | K::ArrayAccess | K::CollectionLiteral | K::OperationRef)
}

/// `KtDotQualifiedExpression.rootExpression`: the receiver at the start of a `.` chain.
pub(crate) fn root_expression(f: &KtFile, dot: u32) -> u32 {
    let mut cur = f.tree.first_child(dot).unwrap_or(dot);
    while f.tree.k(cur) == K::DotQualified {
        match f.tree.first_child(cur) {
            Some(r) => cur = r,
            None => break,
        }
    }
    cur
}

/// The selector of a `.`/`?.` expression.
pub(crate) fn selector(f: &KtFile, q: u32) -> Option<u32> {
    qualified_parts(f, q).map(|(_, s)| s)
}

/// Kotlin's scope functions, as compose-rules lists them (`KotlinScopeFunctions`).
pub(crate) fn is_scope_function(name: &[u8]) -> bool {
    matches!(name, b"with" | b"apply" | b"run" | b"also" | b"let")
}

/// The expression a `Then` / `Else` / `Body` container holds.
pub(crate) fn contained(f: &KtFile, parent: u32, kind: K) -> Option<u32> {
    let c = f.tree.child(parent, kind)?;
    f.tree.first_child(c).filter(|&e| is_expression(f.tree.k(e)))
}

/// `KtWhenEntry.expression`: its first expression child (conditions and guards are not
/// expressions).
pub(crate) fn when_entry_expression(f: &KtFile, entry: u32) -> Option<u32> {
    f.tree.children(entry).find(|&c| is_expression(f.tree.k(c)))
}

/// `KtCallExpression.findShadowingRedeclarations(name, stopAt).any()`: walking back from the call
/// (itself and its earlier siblings, then its parent and the parent's earlier siblings, …, until
/// `stop`), whether some `KtDeclarationWithInitializer` (a property, or a destructuring
/// declaration's entries) declares `name`. Which comes first does not matter for `any()`.
pub(crate) fn is_shadowed(f: &KtFile, call: u32, name: &[u8], stop: u32) -> bool {
    let declares = |n: u32| match f.tree.k(n) {
        K::Property | K::DestructuringEntry => f.name(n) == Some(name),
        K::DestructuringDeclaration => f.tree.children(n).any(|e| f.tree.k(e) == K::DestructuringEntry && f.name(e) == Some(name)),
        _ => false,
    };
    let mut cur = call;
    loop {
        if cur == stop {
            return false;
        }
        if declares(cur) {
            return true;
        }
        let Some(parent) = f.tree.parent_of(cur) else { return false };
        for c in f.tree.children(parent) {
            if c >= cur {
                break;
            }
            if declares(c) {
                return true;
            }
        }
        cur = parent;
    }
}

/// The breadth-first order of `findAllChildrenByClass`: by depth in the compiler's tree, then by
/// position. An enum entry's arguments sit two levels deeper there than here
/// (`KtInitializerList > KtSuperTypeCallEntry > KtValueArgumentList`).
pub(crate) fn bfs_key(f: &KtFile, n: u32) -> (u32, u32) {
    let mut d = 0;
    let mut cur = n;
    while let Some(p) = f.tree.parent_of(cur) {
        d += if f.tree.k(cur) == K::ValueArgumentList && f.tree.k(p) == K::EnumEntry { 3 } else { 1 };
        cur = p;
    }
    (d, n)
}

// --- Modifiers (Modifiers.kt, KtCallExpressions.kt) ----------------------------------------------

/// `modifierTypeNames(config)`: `Modifier`, `GlanceModifier` and the `customModifiers` option.
pub(crate) fn modifier_type_names(cfg: &RuleConfig) -> Vec<String> {
    let mut v = vec!["Modifier".to_string(), "GlanceModifier".to_string()];
    v.extend(cfg_set(cfg, "customModifiers"));
    v
}

/// `KtCallableDeclaration.isModifier(config)`: its type is written as one of the modifier types.
pub(crate) fn is_modifier_param(f: &KtFile, param: u32, types: &[String]) -> bool {
    param_type_text(f, param).map_or(false, |t| in_set(types, t))
}

/// `KtFunction.modifierParameter(config)`: the one named `modifier`, else the first.
pub(crate) fn modifier_parameter(f: &KtFile, fun: u32, types: &[String]) -> Option<u32> {
    let mut first = None;
    for p in value_params(f, fun) {
        if is_modifier_param(f, p, types) {
            if f.name(p) == Some(b"modifier") {
                return Some(p);
            }
            first = first.or(Some(p));
        }
    }
    first
}

/// `KtCallableDeclaration.isModifierReceiver(config)`: its receiver type is a modifier type.
pub(crate) fn is_modifier_receiver(f: &KtFile, fun: u32, types: &[String]) -> bool {
    f.tree.k(fun) == K::Fun && receiver_type(f, fun).map_or(false, |r| in_set(types, f.text(r)))
}

/// Which compose-rules release's modifier helpers (`Modifiers.kt`, `KtCallExpressions.kt`) and
/// `ModifierReused` / `ModifierNotUsedAtRoot` to follow, from `[detekt] compose-rules-version`.
/// Established from the compose-rules history (github.com/mrmans0n/compose-rules):
///
/// - `V062`: up to 0.6.2. A chain rooted at `Modifier` (`Modifier.then(modifier)`) is no use of
///   the parameter; a call is skipped when *any* name it uses is a parameter of a lambda or
///   function between it and the composable (`isAnyShadowed`); `obtainAllModifierNames` looks
///   for aliases in nested blocks with every name, shadowed or not; `ModifierNotUsedAtRoot`
///   reports the first argument using a modifier and knows no shadowing.
/// - `V063`: 0.6.3 to 0.6.7. Commit f4fd8eed (#659, first released in 0.6.3): `.then(…)`
///   arguments of a chain rooted at a modifier type are scanned; a call is skipped only when
///   *every* name it uses is shadowed (`isFullyShadowed`), in `ModifierReused`'s backwards walk
///   too; nested blocks look for aliases only of the names not shadowed there;
///   `ModifierNotUsedAtRoot` drops fully shadowed calls and reports the first argument whose
///   modifier is not shadowed.
/// - `Latest`: 0.6.8 on. Commit 72a84176 (#711, first released in 0.6.8): arguments are
///   deparenthesized (`(modifier)` is a use) in `argumentsUsingModifiers`,
///   `parametersBeingUsedFrom` and the `.then(…)` scans. Nothing in these changed in 0.6.9 and
///   0.6.10.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum ModifierEra {
    V062,
    V063,
    Latest,
}

impl ModifierEra {
    pub(crate) fn of(cfg: &RuleConfig) -> ModifierEra {
        use crate::config::ComposeRulesVersion as V;
        let v = cfg.compose_rules_version;
        if v < V(0, 6, 3) {
            ModifierEra::V062
        } else if v < V(0, 6, 8) {
            ModifierEra::V063
        } else {
            ModifierEra::Latest
        }
    }

    /// An argument's expression as the release looks at it.
    fn arg(self, f: &KtFile, e: u32) -> u32 {
        if self == ModifierEra::Latest {
            deparenthesize(f, e)
        } else {
            e
        }
    }
}

/// compose-rules' `KtDotQualifiedExpression.hasModifierAsChainArgument`: a `then(…)` in the chain
/// whose argument is one of the names, or a chain rooted at one.
fn has_modifier_as_chain_argument(f: &KtFile, dot: u32, names: &[&[u8]], era: ModifierEra) -> bool {
    let mut cur = Some(dot);
    while let Some(d) = cur {
        if let Some(sel) = selector(f, d).filter(|&s| f.tree.k(s) == K::Call) {
            if callee_text(f, sel) == Some(b"then") {
                for arg in call_args(f, sel) {
                    let Some(e) = arg_expr(f, arg) else { continue };
                    let e = era.arg(f, e);
                    match f.tree.k(e) {
                        k if is_reference(k) => {
                            if names.contains(&f.text(e)) {
                                return true;
                            }
                        }
                        K::DotQualified => {
                            if names.contains(&f.text(root_expression(f, e))) {
                                return true;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        cur = f.tree.first_child(d).filter(|&r| f.tree.k(r) == K::DotQualified);
    }
    false
}

/// `KtCallExpression.argumentsUsingModifiers(names, modifierTypeNames)`.
pub(crate) fn arguments_using_modifiers(f: &KtFile, call: u32, names: &[&[u8]], types: &[String]) -> Vec<u32> {
    arguments_using_modifiers_in(f, call, names, types, ModifierEra::Latest)
}

/// `arguments_using_modifiers` as the release `era` has it.
pub(crate) fn arguments_using_modifiers_in(f: &KtFile, call: u32, names: &[&[u8]], types: &[String], era: ModifierEra) -> Vec<u32> {
    call_args(f, call).filter(|&a| argument_uses_modifiers(f, a, names, types, era)).collect()
}

pub(crate) fn argument_uses_modifiers(f: &KtFile, arg: u32, names: &[&[u8]], types: &[String], era: ModifierEra) -> bool {
    let Some(e) = arg_expr(f, arg) else { return false };
    let e = era.arg(f, e);
    match f.tree.k(e) {
        k if is_reference(k) => names.contains(&f.text(e)),
        K::DotQualified => {
            let root = f.text(root_expression(f, e));
            names.contains(&root) || (era >= ModifierEra::V063 && in_set(types, root) && has_modifier_as_chain_argument(f, e, names, era))
        }
        _ => false,
    }
}

/// `KtCallExpression.isUsingModifiers(names, modifierTypeNames)`, as the release `era` has it.
pub(crate) fn is_using_modifiers(f: &KtFile, call: u32, names: &[&[u8]], types: &[String], era: ModifierEra) -> bool {
    call_args(f, call).any(|a| argument_uses_modifiers(f, a, names, types, era))
}

/// `KtCallExpression.parametersBeingUsedFrom(names, modifierTypeNames)`.
pub(crate) fn parameters_being_used_from<'a>(f: &KtFile<'a>, call: u32, names: &[&[u8]], types: &[String], era: ModifierEra) -> Vec<&'a [u8]> {
    let mut out: Vec<&'a [u8]> = Vec::new();
    let mut add = |s: &'a [u8]| {
        if !out.contains(&s) {
            out.push(s);
        }
    };
    for arg in call_args(f, call) {
        let Some(e) = arg_expr(f, arg) else { continue };
        let e = era.arg(f, e);
        match f.tree.k(e) {
            k if is_reference(k) => {
                if names.contains(&f.text(e)) {
                    add(f.text(e));
                }
            }
            K::DotQualified => {
                let root = f.text(root_expression(f, e));
                if names.contains(&root) {
                    add(root);
                }
                if era >= ModifierEra::V063 && (names.contains(&root) || in_set(types, root)) {
                    let mut cur = Some(e);
                    while let Some(d) = cur {
                        if let Some(sel) = selector(f, d).filter(|&s| f.tree.k(s) == K::Call) {
                            if callee_text(f, sel) == Some(b"then") {
                                for a2 in call_args(f, sel) {
                                    let Some(x) = arg_expr(f, a2) else { continue };
                                    let x = era.arg(f, x);
                                    match f.tree.k(x) {
                                        k if is_reference(k) => {
                                            if names.contains(&f.text(x)) {
                                                add(f.text(x));
                                            }
                                        }
                                        K::DotQualified => {
                                            let r = f.text(root_expression(f, x));
                                            if names.contains(&r) {
                                                add(r);
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            }
                        }
                        cur = f.tree.first_child(d).filter(|&r| f.tree.k(r) == K::DotQualified);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// `KtCallExpression.isFullyShadowed(names, origin, modifierTypeNames)`: every name the call uses
/// is a parameter of a function or lambda between the call and `origin`. Up to 0.6.2 it was
/// `isAnyShadowed`: any of them (`ModifierEra`).
pub(crate) fn is_fully_shadowed(f: &KtFile, call: u32, names: &[&[u8]], origin: u32, types: &[String], era: ModifierEra) -> bool {
    let current = parameters_being_used_from(f, call, names, types, era);
    if current.is_empty() {
        return false;
    }
    let shadowed = |name: &&[u8]| {
        let mut p = f.tree.parent_of(call);
        while let Some(a) = p {
            if a == origin {
                break;
            }
            if is_function_kind(f.tree.k(a)) && value_params(f, a).any(|vp| param_names(f, vp).any(|n| n == *name)) {
                return true;
            }
            p = f.tree.parent_of(a);
        }
        false
    };
    if era == ModifierEra::V062 {
        current.iter().any(shadowed)
    } else {
        current.iter().all(shadowed)
    }
}

/// `KtBlockExpression.findModifierManipulations(contains)`: the names of the local properties
/// (direct statements of the block) with a `KtReferenceExpression` inside whose parent is neither
/// a call (a callee) nor a `ValueArgumentName`, and whose text is one of the names.
fn find_modifier_manipulations<'a>(f: &KtFile<'a>, block: u32, pred: impl Fn(&[u8]) -> bool, out: &mut Vec<&'a [u8]>) {
    let mut found: Vec<&'a [u8]> = Vec::new();
    for st in f.tree.children(block) {
        if f.tree.k(st) != K::Property {
            continue;
        }
        let uses = f.tree.descendants(st).any(|c| {
            is_reference(f.tree.k(c))
                && !matches!(f.tree.parent_of(c).map(|p| f.tree.k(p)), Some(K::Call) | Some(K::ValueArgumentName))
                && pred(f.text(c))
        });
        if uses {
            if let Some(nn) = f.name_node(st) {
                found.push(f.text(nn));
            }
        }
    }
    for n in found {
        if !out.contains(&n) {
            out.push(n);
        }
    }
}

/// `KtBlockExpression.obtainAllModifierNames(initialName)`: the name and every local property
/// derived from it, followed until nothing new appears. A nested block (a lambda, a branch, a
/// local function) only follows the names its enclosing functions' parameters do not shadow.
pub(crate) fn obtain_all_modifier_names<'a>(f: &KtFile<'a>, root: u32, initial: &'a [u8]) -> Vec<&'a [u8]> {
    obtain_all_modifier_names_in(f, root, initial, ModifierEra::Latest)
}

/// `obtain_all_modifier_names` as the release `era` has it: up to 0.6.2 a nested block is
/// searched with every name, shadowed there or not.
pub(crate) fn obtain_all_modifier_names_in<'a>(f: &KtFile<'a>, root: u32, initial: &'a [u8], era: ModifierEra) -> Vec<&'a [u8]> {
    let mut names: Vec<&'a [u8]> = vec![initial];
    loop {
        let last = names.len();
        let snapshot = names.clone();
        find_modifier_manipulations(f, root, |t| snapshot.contains(&t), &mut names);
        // The root block itself is visited again by the original with a subset of the names,
        // which adds nothing; only the nested blocks matter.
        for b in f.tree.descendants(root) {
            if f.tree.k(b) != K::Block {
                continue;
            }
            let mut accessible: Vec<&'a [u8]> = names.clone();
            let mut p = if era == ModifierEra::V062 { None } else { f.tree.parent_of(b) };
            while let Some(a) = p {
                if a == root {
                    break;
                }
                if is_function_kind(f.tree.k(a)) {
                    for vp in value_params(f, a) {
                        for pn in param_names(f, vp) {
                            accessible.retain(|x| *x != pn);
                        }
                    }
                }
                p = f.tree.parent_of(a);
            }
            if accessible.is_empty() {
                continue;
            }
            find_modifier_manipulations(f, b, |t| accessible.contains(&t), &mut names);
        }
        if names.len() == last {
            return names;
        }
    }
}

// --- Content emitters (Composables.kt) -----------------------------------------------------------

/// `ComposableEmittersList`, sorted.
const EMITTERS: &[&[u8]] = &[
    b"AssistChip",
    b"BasicTextField",
    b"BottomDrawer",
    b"BottomNavigation",
    b"BottomNavigationContent",
    b"BottomNavigationSurface",
    b"Box",
    b"Button",
    b"Canvas",
    b"Card",
    b"Checkbox",
    b"CircularProgressIndicator",
    b"ClickableText",
    b"Column",
    b"DatePickerDialog",
    b"Divider",
    b"DockedSearchBar",
    b"DropdownMenu",
    b"DropdownMenuItem",
    b"ElevatedAssistChip",
    b"ElevatedFilterChip",
    b"ElevatedSuggestionChip",
    b"ExposedDropdownMenuBox",
    b"ExtendedFloatingActionButton",
    b"FilterChip",
    b"FloatingActionButton",
    b"FlowColumn",
    b"FlowRow",
    b"HorizontalDivider",
    b"HorizontalPager",
    b"HorizontalPagerIndicator",
    b"Icon",
    b"IconButton",
    b"IconToggleButton",
    b"Image",
    b"InputChip",
    b"InputField",
    b"Layout",
    b"LazyColumn",
    b"LazyRow",
    b"LazyVerticalGrid",
    b"LeadingIconTab",
    b"LinearProgressIndicator",
    b"ListItem",
    b"ModalBottomSheet",
    b"ModalBottomSheetLayout",
    b"ModalDrawer",
    b"NavigationBar",
    b"NavigationBarItem",
    b"NavigationRail",
    b"NavigationRailItem",
    b"OutlinedButton",
    b"OutlinedTextField",
    b"PlainTooltip",
    b"RadioButton",
    b"RichTooltip",
    b"Row",
    b"Scaffold",
    b"ScrollableTabRow",
    b"SearchBar",
    b"Slider",
    b"SnackbarHost",
    b"Spacer",
    b"SuggestionChip",
    b"Surface",
    b"SwipeRefresh",
    b"SwipeRefreshIndicator",
    b"SwipeToDismiss",
    b"Switch",
    b"Tab",
    b"TabRow",
    b"Text",
    b"TextButton",
    b"TopAppBar",
    b"TopAppBarContent",
    b"TopAppBarSurface",
    b"VerticalDivider",
    b"VerticalPager",
    b"VerticalPagerIndicator",
    b"WebView",
];

/// `ComposableNonEmittersList`: composables that emit into their own window.
const NON_EMITTERS: &[&[u8]] = &[b"AlertDialog", b"DatePickerDialog", b"Dialog", b"DropdownMenu", b"ModalBottomSheet", b"ModalBottomSheetLayout", b"Popup"];

/// What a rule's `contentEmitters` / `contentEmittersDenylist` options add to compose-rules' lists.
#[derive(Default)]
pub(crate) struct Emitters {
    pub extra: Vec<String>,
    pub deny: Vec<String>,
}

impl Emitters {
    pub(crate) fn from_config(cfg: &RuleConfig) -> Emitters {
        Emitters { extra: cfg_set(cfg, "contentEmitters"), deny: cfg_set(cfg, "contentEmittersDenylist") }
    }

    /// `KtCallExpression.isInContentEmittersDenylist`.
    pub(crate) fn is_denylisted(&self, f: &KtFile, call: u32) -> bool {
        let Some(name) = callee_text(f, call) else { return false };
        NON_EMITTERS.contains(&name) || in_set(&self.deny, name)
    }

    /// `KtCallExpression.emitsContent`.
    pub(crate) fn call_emits_content(&self, f: &KtFile, call: u32) -> bool {
        let Some(name) = callee_text(f, call) else { return false };
        if NON_EMITTERS.contains(&name) || in_set(&self.deny, name) {
            return false;
        }
        EMITTERS.binary_search(&name).is_ok() || in_set(&self.extra, name) || contains_composables_with_modifiers(f, call)
    }

    /// `KtFunction.emitsContent`: a composable with a content-emitting call anywhere inside it,
    /// not looking inside denylisted calls.
    pub(crate) fn function_emits_content(&self, f: &KtFile, fun: u32) -> bool {
        if !is_composable(f, fun) {
            return false;
        }
        let mut n = fun + 1;
        let end = f.tree.end[fun as usize];
        while n < end {
            if f.tree.k(n) == K::Call {
                if self.is_denylisted(f, n) {
                    n = f.tree.end[n as usize];
                    continue;
                }
                if self.call_emits_content(f, n) {
                    return true;
                }
            }
            n += 1;
        }
        false
    }
}

/// A `modifier = …` argument, or an argument that is a `Modifier.…` chain.
fn contains_composables_with_modifiers(f: &KtFile, call: u32) -> bool {
    call_args(f, call).any(|a| arg_name(f, a) == Some(b"modifier"))
        || call_args(f, call).any(|a| arg_expr(f, a).map_or(false, |e| f.tree.k(e) == K::DotQualified && f.text(root_expression(f, e)) == b"Modifier"))
}

/// `uiEmitterCount`'s running state.
struct EmitterCount<'r> {
    emitters: &'r Emitters,
    origin: u32,
    total: i64,
    block_started: i64,
}

impl EmitterCount<'_> {
    /// `uiEmitterCount`'s recursive `emitterCount`.
    fn count(&mut self, f: &KtFile, cur: Option<u32>) -> i64 {
        let Some(c) = cur else { return 0 };
        let tree = f.tree;
        match tree.k(c) {
            K::Fun => {
                if c != self.origin && is_composable(f, c) && is_nested(f, c) {
                    0
                } else {
                    self.count(f, fun_body_block(f, c))
                }
            }
            // The other `KtDeclarationWithBody`s.
            K::PrimaryConstructor | K::SecondaryConstructor | K::FunctionLiteral | K::PropertyAccessor => self.count(f, fun_body_block(f, c)),
            K::Block => {
                self.block_started = self.total;
                let mut sum = 0;
                for s in tree.children(c) {
                    sum += self.count(f, Some(s));
                }
                sum
            }
            K::Call => {
                if self.emitters.call_emits_content(f, c) {
                    self.total += 1;
                    1
                } else if callee_text(f, c).map_or(false, is_scope_function) {
                    self.count(f, single_lambda_body(f, c))
                } else {
                    0
                }
            }
            K::For | K::While | K::DoWhile => {
                let n = self.count(f, contained(f, c, K::Body));
                if n > 0 {
                    self.total += 1;
                    n + 1
                } else {
                    0
                }
            }
            K::SafeQualified => {
                let body = selector(f, c)
                    .filter(|&s| tree.k(s) == K::Call && callee_text(f, s).map_or(false, is_scope_function))
                    .and_then(|s| single_lambda_body(f, s));
                self.count(f, body)
            }
            K::Binary => {
                if f.op_kind(c) == T::Elvis {
                    let l = self.count(f, tree.first_child(c));
                    let r = self.count(f, tree.last_child(c));
                    l.max(r)
                } else {
                    0
                }
            }
            K::If => {
                let a = self.count(f, contained(f, c, K::Then));
                let b = self.count(f, contained(f, c, K::Else));
                a.max(b)
            }
            K::When => {
                let mut best: Option<i64> = None;
                for e in tree.children(c).filter(|&e| tree.k(e) == K::WhenEntry) {
                    let v = self.count(f, when_entry_expression(f, e));
                    best = Some(best.map_or(v, |b| b.max(v)));
                }
                best.unwrap_or(0)
            }
            K::Return => {
                // An unlabeled return right after the only emitter of a block that started with
                // nothing emitted cancels that emitter (an early return). The block start is not
                // restored on leaving a nested block, as in the original.
                if tree.child(c, K::LabelQualifier).is_none() && self.total - self.block_started == 1 && self.block_started == 0 {
                    -1
                } else {
                    0
                }
            }
            _ => 0,
        }
    }
}

/// `KtExpression.uiEmitterCount(config)` of a function, never below zero.
pub(crate) fn ui_emitter_count(f: &KtFile, emitters: &Emitters, fun: u32) -> i64 {
    EmitterCount { emitters, origin: fun, total: 0, block_started: 0 }.count(f, Some(fun)).max(0)
}

/// `KtFunction.indirectUiEmitterCount(mapping)`: the body's own call statements that emit, or
/// that call a function of the mapping (by name; of several with one name the last wins) whose
/// count is above zero.
fn indirect_ui_emitter_count(f: &KtFile, emitters: &Emitters, fun: u32, mapping: &[(u32, i64)]) -> i64 {
    let Some(body) = fun_body_block(f, fun) else { return 0 };
    let mut n = 0;
    for s in f.tree.children(body) {
        if f.tree.k(s) != K::Call {
            continue;
        }
        if emitters.call_emits_content(f, s) {
            n += 1;
            continue;
        }
        let Some(name) = callee_text(f, s) else { continue };
        if mapping.iter().rev().find(|&&(g, _)| fun_name(f, g) == Some(name)).map_or(false, |&(_, v)| v > 0) {
            n += 1;
        }
    }
    n
}

/// `refineComposableToEmissionCountMapping`: each pass replaces every count with the function's
/// `indirectUiEmitterCount`, until nothing changes. Where the counts cycle the original never
/// stops; a cap keeps greenlight from hanging where detekt would.
pub(crate) fn refine_emission_counts(f: &KtFile, emitters: &Emitters, mapping: &mut Vec<(u32, i64)>) {
    for _ in 0..10_000 {
        let next: Vec<(u32, i64)> = mapping.iter().map(|&(g, _)| (g, indirect_ui_emitter_count(f, emitters, g, mapping))).collect();
        if next == *mapping {
            return;
        }
        *mapping = next;
    }
}

// --- Lambda types (Lambdas.kt) -------------------------------------------------------------------

/// `KtTypeReference.typeElement` / `KtNullableType.innerType`: the type element among the
/// children (after any modifier list).
pub(crate) fn type_element(f: &KtFile, typeref: u32) -> Option<u32> {
    f.tree
        .children(typeref)
        .find(|&c| matches!(f.tree.k(c), K::UserType | K::NullableType | K::FunctionType | K::DynamicType | K::IntersectionType))
}

/// `KtSimpleNameExpression.getReferencedName()`: the identifier without backticks.
pub(crate) fn unquote(t: &[u8]) -> &[u8] {
    if t.len() >= 2 && t[0] == b'`' && t[t.len() - 1] == b'`' {
        &t[1..t.len() - 1]
    } else {
        t
    }
}

/// `KtUserType.referencedName`: its own name (not its qualifier's), without backticks.
pub(crate) fn user_type_name<'a>(f: &KtFile<'a>, ut: u32) -> Option<&'a [u8]> {
    f.tree.children(ut).find(|&c| f.tree.k(c) == K::NameRef).map(|r| unquote(f.text(r)))
}

/// Names compose-rules treats as lambda types in a file (`KtFile.lambdaTypes`) and as
/// composable lambda types (`KtFile.composableLambdaTypes`).
pub(crate) struct LambdaTypes<'a> {
    pub lambda: Vec<&'a [u8]>,
    pub composable: Vec<&'a [u8]>,
}

impl<'a> LambdaTypes<'a> {
    /// No lambda types: for a question about a function type, which needs none.
    pub(crate) const EMPTY: LambdaTypes<'static> = LambdaTypes { lambda: Vec::new(), composable: Vec::new() };

    pub(crate) fn of(f: &KtFile<'a>, treat_as_lambda: &'a [String], treat_as_composable_lambda: &'a [String]) -> LambdaTypes<'a> {
        let mut lambda: Vec<&'a [u8]> = treat_as_lambda.iter().map(|s| s.as_bytes()).collect();
        let mut composable: Vec<&'a [u8]> = treat_as_composable_lambda.iter().map(|s| s.as_bytes()).collect();
        // Type aliases are added one by one, in the breadth-first order of
        // `findAllChildrenByClass`, each checked against the names added before it.
        let mut aliases: Vec<(u32, u32)> = Vec::new();
        for n in 0..f.tree.len() {
            match f.tree.k(n) {
                K::Class if is_interface(f, n) && f.tree.child(n, K::ModifierList).map_or(false, |l| f.own_token(l, T::Fun).is_some()) => {
                    let Some(name) = f.name(n) else { continue };
                    lambda.push(name);
                    // The first function without a body (the SAM) is @Composable.
                    let sam = members(f, n).find(|&m| f.tree.k(m) == K::Fun && body_expression(f, m).is_none());
                    if sam.map_or(false, |m| is_composable(f, m)) {
                        composable.push(name);
                    }
                }
                K::TypeAlias => aliases.push(bfs_key(f, n)),
                _ => {}
            }
        }
        aliases.sort_unstable();
        for &(_, a) in &aliases {
            let (Some(name), Some(tr)) = (f.name(a), f.tree.child(a, K::TypeReference)) else { continue };
            if is_lambda(f, tr, &lambda) {
                lambda.push(name);
            }
        }
        for &(_, a) in &aliases {
            let (Some(name), Some(tr)) = (f.name(a), f.tree.child(a, K::TypeReference)) else { continue };
            let yes = match type_element(f, tr) {
                None => false,
                Some(el) => match f.tree.k(el) {
                    K::FunctionType => is_composable(f, tr),
                    // `innerType?.name` is always null (a type element has no name), so only the
                    // first half of compose-rules' condition can hold.
                    K::NullableType => is_composable(f, tr) && type_element(f, el).map_or(false, |i| f.tree.k(i) == K::FunctionType),
                    K::UserType => user_type_name(f, el).map_or(false, |r| composable.contains(&r)),
                    _ => false,
                },
            };
            if yes {
                composable.push(name);
            }
        }
        LambdaTypes { lambda, composable }
    }
}

/// `KtTypeElement.isLambda(treatAsLambdaTypes)`.
pub(crate) fn is_lambda_element(f: &KtFile, el: u32, set: &[&[u8]]) -> bool {
    match f.tree.k(el) {
        K::FunctionType => true,
        K::NullableType => type_element(f, el).map_or(false, |i| is_lambda_element(f, i, set)),
        K::UserType => user_type_name(f, el).map_or(false, |r| set.contains(&r)),
        _ => false,
    }
}

/// `KtTypeReference.isLambda(treatAsLambdaTypes)`.
pub(crate) fn is_lambda(f: &KtFile, typeref: u32, set: &[&[u8]]) -> bool {
    type_element(f, typeref).map_or(false, |el| is_lambda_element(f, el, set))
}

/// `KtTypeReference.isComposableLambda`.
pub(crate) fn is_composable_lambda(f: &KtFile, typeref: u32, lt: &LambdaTypes) -> bool {
    let Some(el) = type_element(f, typeref) else { return false };
    match f.tree.k(el) {
        K::FunctionType => is_composable(f, typeref),
        K::NullableType => {
            (is_composable(f, typeref) && is_lambda_element(f, el, &lt.lambda))
                || type_element(f, el).map_or(false, |i| f.tree.k(i) == K::UserType && user_type_name(f, i).map_or(false, |r| lt.composable.contains(&r)))
        }
        K::UserType => {
            let r = user_type_name(f, el);
            (is_composable(f, typeref) && r.map_or(false, |r| lt.lambda.contains(&r))) || r.map_or(false, |r| lt.composable.contains(&r))
        }
        _ => false,
    }
}

/// `KtTypeReference.isComposableUiEmitterLambda`: as `isComposableLambda`, but a function type
/// must also return `Unit` (as written).
pub(crate) fn is_composable_ui_emitter_lambda(f: &KtFile, typeref: u32, lt: &LambdaTypes) -> bool {
    let Some(el) = type_element(f, typeref) else { return false };
    if f.tree.k(el) == K::FunctionType {
        return is_composable(f, typeref) && f.tree.last_child(el).map_or(false, |r| f.tree.k(r) == K::TypeReference && f.text(r) == b"Unit");
    }
    is_composable_lambda(f, typeref, lt)
}

// --- Declarations (KtPsiUtil, psiUtils) ----------------------------------------------------------

/// `KtPsiUtil.isLocal(declaration)` for a class, object, function, constructor or property:
/// `getEnclosingElementForLocalDeclaration` finds an enclosing block, parameter, value argument,
/// initializer, or a top-level or member declaration around it. The top level of a script is not
/// local, nor is anything reached through it.
pub(crate) fn is_local_declaration(f: &KtFile, decl: u32) -> bool {
    let tree = f.tree;
    let parent_kind = |n: u32| tree.parent_of(n).map(|p| tree.k(p));
    // `isNonLocalCallable`: a property or function that is not itself local.
    let non_local_callable = match tree.k(decl) {
        K::Property | K::Fun => !is_local(f, decl),
        K::PrimaryConstructor | K::SecondaryConstructor => true,
        _ => false,
    };
    let member_of_object_expression = |n: u32| {
        let Some(body) = tree.parent_of(n).filter(|&b| tree.k(b) == K::ClassBody) else { return false };
        let Some(obj) = tree.parent_of(body).filter(|&o| tree.k(o) == K::ObjectDeclaration) else { return false };
        parent_kind(obj) == Some(K::ObjectLiteral)
    };
    let mut cur = tree.parent_of(decl);
    while let Some(c) = cur {
        let parent = tree.parent_of(c);
        let pk = parent.map(|p| tree.k(p));
        if tree.k(c) == K::File || pk == Some(K::Script) {
            return false;
        }
        match tree.k(c) {
            // `KtAnonymousInitializer`: a class's `init` block, or a script's top-level statement.
            K::ClassInitializer | K::ScriptInitializer => return true,
            K::Property | K::Fun | K::PrimaryConstructor | K::SecondaryConstructor | K::FunctionLiteral => {
                if pk == Some(K::File) || (pk == Some(K::ClassBody) && !member_of_object_expression(c)) {
                    return true;
                }
                if pk == Some(K::Block) && parent.and_then(|b| tree.parent_of(b)).map(|s| tree.k(s)) == Some(K::Script) {
                    return true;
                }
            }
            K::ValueParameter => return true,
            K::ValueArgument | K::LambdaArgument if !non_local_callable => return true,
            K::Block if !non_local_callable || pk != Some(K::FunctionLiteral) => return true,
            // An enum entry's arguments: in PSI they sit in `KtInitializerList > KtSuperTypeCallEntry`,
            // whose grandparent is the entry (a `KtClassOrObject`, never in an object literal).
            K::ValueArgumentList if pk == Some(K::EnumEntry) => return true,
            K::DelegatedSuperTypeEntry | K::SuperTypeCallEntry => {
                if let Some(grand) = parent.and_then(|p| tree.parent_of(p)) {
                    if matches!(tree.k(grand), K::Class | K::ObjectDeclaration | K::EnumEntry) && parent_kind(grand) != Some(K::ObjectLiteral) {
                        return true;
                    }
                }
            }
            _ => {}
        }
        cur = parent;
    }
    false
}

/// `KtModifierListOwner.visibilityModifierType()`: of the visibility keywords written, the first
/// in `KtTokens.VISIBILITY_MODIFIERS`' order (`private`, `public`, `internal`, `protected`),
/// whatever their order in the source.
pub(crate) fn visibility(f: &KtFile, decl: u32) -> Option<Soft> {
    [Soft::Private, Soft::Public, Soft::Internal, Soft::Protected].into_iter().find(|&v| f.has_modifier(decl, v))
}

/// psiUtil's `KtModifierListOwner.isPublic`: not local, and no visibility keyword or `public`.
pub(crate) fn is_public(f: &KtFile, decl: u32) -> bool {
    !is_local_declaration(f, decl) && matches!(visibility(f, decl), None | Some(Soft::Public))
}

// --- Texts ---------------------------------------------------------------------------------------

/// Kotlin's `String.trimIndent()`. compose-rules interpolates into a raw string and trims it
/// afterwards, so text spliced in that spans lines (a parameter's) takes part: its lines lose the
/// common indent too, and lines of the template keep what is left of theirs.
pub(crate) fn trim_indent(raw: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    let b = raw.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\n' => {
                lines.push(&raw[start..i]);
                start = i + 1;
            }
            b'\r' => {
                lines.push(&raw[start..i]);
                if i + 1 < b.len() && b[i + 1] == b'\n' {
                    i += 1;
                }
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    lines.push(&raw[start..]);
    let blank = |l: &str| l.chars().all(java::kotlin_is_whitespace);
    let indent = |l: &str| l.chars().position(|c| !java::kotlin_is_whitespace(c)).unwrap_or(l.chars().count());
    let min = lines.iter().filter(|l| !blank(l)).map(|l| indent(l)).min().unwrap_or(0);
    let last = lines.len() - 1;
    let mut out: Vec<String> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if (i == 0 || i == last) && blank(l) {
            continue;
        }
        // `drop(min)` counts UTF-16 units.
        let mut dropped = 0;
        let mut at = l.len();
        for (bi, c) in l.char_indices() {
            if dropped >= min {
                at = bi;
                break;
            }
            dropped += c.len_utf16();
        }
        if dropped < min {
            at = l.len();
        }
        out.push(l[at..].to_string());
    }
    out.join("\n")
}

/// Whether `s` has no Java line terminator (`\n`, `\r`, U+0085, U+2028, U+2029), so that Java's
/// `.*` (no `DOTALL`) can span all of it.
pub(crate) fn no_line_terminator(s: &[u8]) -> bool {
    let mut i = 0;
    while i < s.len() {
        match s[i] {
            b'\n' | b'\r' => return false,
            0xC2 if s.get(i + 1) == Some(&0x85) => return false,
            0xE2 if s.get(i + 1) == Some(&0x80) && matches!(s.get(i + 2), Some(&0xA8) | Some(&0xA9)) => return false,
            _ => {}
        }
        i += 1;
    }
    true
}

/// `text.matches("Prefix<.*>\\??")`: `Prefix<`, any text without a line terminator, `>`, and an
/// optional `?`. (With `>?` at the end, `.*` may end at an inner `>` only if `?` follows, the same
/// split; either way `.*` is what lies between.)
pub(crate) fn matches_generic(text: &[u8], prefix: &[u8]) -> bool {
    let Some(rest) = text.strip_prefix(prefix).and_then(|r| r.strip_prefix(b"<")) else { return false };
    let Some(inner) = rest.strip_suffix(b">?").or_else(|| rest.strip_suffix(b">")) else { return false };
    no_line_terminator(inner)
}

/// `text.matches("Name\\??")`.
pub(crate) fn matches_plain(text: &[u8], name: &[u8]) -> bool {
    text.strip_prefix(name).map_or(false, |r| r.is_empty() || r == b"?")
}

// --- Composition locals --------------------------------------------------------------------------

/// `KtProperty.declaresCompositionLocal`: a `val` initialized by a call to
/// `staticCompositionLocalOf`, `compositionLocalOf` or `compositionLocalWithComputedDefaultOf`.
pub(crate) fn declares_composition_local(f: &KtFile, prop: u32) -> bool {
    if f.own_token(prop, T::Var).is_some() {
        return false;
    }
    let Some(init) = initializer(f, prop) else { return false };
    if f.tree.k(init) != K::Call {
        return false;
    }
    // `referenceExpression()`: the callee, if it is a reference (only a simple name can match).
    callee(f, init).map_or(false, |c| {
        f.tree.k(c) == K::NameRef && matches!(f.text(c), b"staticCompositionLocalOf" | b"compositionLocalOf" | b"compositionLocalWithComputedDefaultOf")
    })
}
