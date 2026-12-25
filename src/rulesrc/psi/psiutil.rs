//! PSI members and psiUtil / `PsiTreeUtil` / `KtPsiUtil` functions with arguments
//! (`hasModifier(token)`, `getStrictParentOfType<T>()`, `collectDescendantsOfType<T> { }`, ...).
//! Owner: P-psi.
//!
//! Evidence: the member dump prints each of these for every element of the member corpus with
//! fixed arguments (`strictParent.*`, `nonStrictParent.*`, `psiTreeUtil.*`, `desc.*` and the
//! `hasModifier` keys `isPrivate`, `isInternal`, `modifiers`, ...: `tests/rulesrc_psi.rs`); the
//! walk orders are the compilers' (`collectDescendantsOfType` visits with
//! `PsiRecursiveElementVisitor` and adds after the children: post-order, the receiver
//! included; `findDescendantOfType` / `anyDescendantOfType` stop at the first element in
//! pre-order, the receiver and leaves included). Rows without such evidence are `Unverified`.

use super::query::Q;
use super::{FileCx, PsiClass, PsiId};
use crate::rulesrc::allow::{Args, Arity, BuiltinFn, Evidence, Gens, Host, HostClass, MemberKind, Owner, Row, RowStatus, Source, Table};
use crate::rulesrc::ir::ClassRef;
use crate::rulesrc::spec::Stop;
use crate::rulesrc::value::{Unwind, Value};

const PSI_UTIL: Option<&str> = Some("org.jetbrains.kotlin.psi.psiUtil");

fn stop(h: &dyn Host, what: &str) -> Unwind {
    h.stop(Stop::unsupported(what.to_string()))
}

/// The receiver element and the file.
fn recv<'h>(h: &'h dyn Host, a: &Args<'_>, what: &str) -> Result<(PsiId, FileCx<'h>), Unwind> {
    let Some(Value::Psi(n)) = a.recv else { return Err(stop(h, &format!("{what} on a value that is not a PSI element"))) };
    let Some(cx) = h.file() else { return Err(stop(h, &format!("{what} outside a file"))) };
    Ok((n, cx))
}

/// A PSI class from a reified type argument (`<KtClass>`) or a `C::class.java` argument.
fn class_arg(v: Option<&Value>, ty: Option<&crate::rulesrc::ir::Ty>) -> Option<PsiClass> {
    if let Some(t) = ty {
        if let ClassRef::Psi(c) = t.class {
            return Some(c);
        }
    }
    match v {
        Some(Value::Class(ClassRef::Psi(c))) => Some(*c),
        _ => None,
    }
}

fn node_or_null(o: Option<PsiId>) -> Value {
    o.map_or(Value::Null, Value::Psi)
}

/// `hasModifier(token)`.
fn has_modifier(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let (n, cx) = recv(h, &a, "hasModifier")?;
    let Some(Value::ElementType(t)) = a.get(0) else { return Err(stop(h, "hasModifier with an argument that is not a token")) };
    let v = cx.view;
    let has = Q::new(&cx).modifier_list(n).is_some_and(|l| v.all_children(l).into_iter().any(|c| v.element_type(c) == *t));
    Ok(Value::Bool(has))
}

/// detekt's `isOverride()` (data 0), `isConstant()` (1), and `isInline()` (2): `hasModifier` of
/// `KtTokens.OVERRIDE_KEYWORD` / `CONST_KEYWORD` / `INLINE_KEYWORD`.
fn detekt_modifier(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let (name, tok_name) = match a.data {
        0 => ("isOverride", "OVERRIDE_KEYWORD"),
        1 => ("isConstant", "CONST_KEYWORD"),
        _ => ("isInline", "INLINE_KEYWORD"),
    };
    let (n, cx) = recv(h, &a, name)?;
    let t = super::tokens::kt(tok_name);
    let v = cx.view;
    let has = Q::new(&cx).modifier_list(n).is_some_and(|l| v.all_children(l).into_iter().any(|c| v.element_type(c) == t));
    Ok(Value::Bool(has))
}

/// `getStrictParentOfType<T>()` (data 0), `getNonStrictParentOfType<T>()` (1),
/// `getParentOfType<T>(strict)` (2).
fn parent_of_type(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let (n, cx) = recv(h, &a, "getParentOfType")?;
    let Some(c) = class_arg(None, a.type_args.first()) else { return Err(stop(h, "getParentOfType of a type that is not a PSI class")) };
    let strict = match a.data {
        0 => true,
        1 => false,
        _ => !matches!(a.get(0), Some(Value::Bool(false))),
    };
    Ok(node_or_null(Q::new(&cx).parent_of(n, c, strict)))
}

/// `PsiTreeUtil.getParentOfType(e, C::class.java[, strict = true])`.
fn tree_parent_of_type(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let Some(Value::Psi(n)) = a.get(0).cloned() else {
        return Ok(Value::Null);
    };
    let Some(cx) = h.file() else { return Err(stop(h, "PsiTreeUtil.getParentOfType outside a file")) };
    let Some(c) = class_arg(a.get(1), None) else { return Err(stop(h, "PsiTreeUtil.getParentOfType of a class that is not a PSI class")) };
    let strict = !matches!(a.get(2), Some(Value::Bool(false)));
    Ok(node_or_null(Q::new(&cx).parent_of(n, c, strict)))
}

/// Keep the elements the predicate (argument 0, if any) accepts.
fn filtered(h: &mut dyn Host, a: &Args<'_>, xs: Vec<PsiId>, stop_at_first: bool) -> Result<Vec<PsiId>, Unwind> {
    let pred = a.get(0).cloned();
    let mut out = Vec::new();
    for x in xs {
        h.tick(1)?;
        let ok = match &pred {
            None => true,
            Some(f) => matches!(h.invoke(f, &[Value::Psi(x)])?, Value::Bool(true)),
        };
        if ok {
            out.push(x);
            if stop_at_first {
                break;
            }
        }
    }
    Ok(out)
}

/// `collectDescendantsOfType<T>(predicate?)`: post-order, the receiver included.
fn collect_descendants(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let (n, cx) = recv(h, &a, "collectDescendantsOfType")?;
    let Some(c) = class_arg(None, a.type_args.first()) else { return Err(stop(h, "collectDescendantsOfType of a type that is not a PSI class")) };
    let xs = Q::new(&cx).descendants_post(n, c);
    let out = filtered(h, &a, xs, false)?;
    Ok(Value::list(out.into_iter().map(Value::Psi).collect()))
}

/// `findDescendantOfType<T>(predicate?)` (data 0) / `anyDescendantOfType<T>(predicate?)` (1):
/// the first in pre-order, the receiver included.
fn find_descendant(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let (n, cx) = recv(h, &a, "findDescendantOfType")?;
    let Some(c) = class_arg(None, a.type_args.first()) else { return Err(stop(h, "findDescendantOfType of a type that is not a PSI class")) };
    let xs = Q::new(&cx).descendants_pre(n, c);
    let first = filtered(h, &a, xs, true)?.into_iter().next();
    Ok(if a.data == 1 { Value::Bool(first.is_some()) } else { node_or_null(first) })
}

/// `PsiTreeUtil.collectElementsOfType(e, C::class.java)`: pre-order, `e` included.
fn tree_collect_elements(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let Some(Value::Psi(n)) = a.get(0).cloned() else { return Err(stop(h, "PsiTreeUtil.collectElementsOfType of a value that is not a PSI element")) };
    let Some(cx) = h.file() else { return Err(stop(h, "PsiTreeUtil.collectElementsOfType outside a file")) };
    let Some(c) = class_arg(a.get(1), None) else { return Err(stop(h, "PsiTreeUtil.collectElementsOfType of a class that is not a PSI class")) };
    let xs = Q::new(&cx).descendants_pre(n, c);
    h.tick(xs.len() as u64)?;
    Ok(Value::list(xs.into_iter().map(Value::Psi).collect()))
}

/// `isAncestor(element, strict = false)` (psiUtil; `PsiTreeUtil.isAncestor`).
fn is_ancestor(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let (n, cx) = recv(h, &a, "isAncestor")?;
    let Some(Value::Psi(e)) = a.get(0).cloned() else { return Ok(Value::Bool(false)) };
    let strict = matches!(a.get(1), Some(Value::Bool(true)));
    Ok(Value::Bool(Q::new(&cx).is_ancestor(n, e, strict)))
}

/// `getChildrenOfType<T>()`: the children (leaves included) that are `T`.
fn children_of_type(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let (n, cx) = recv(h, &a, "getChildrenOfType")?;
    let Some(c) = class_arg(None, a.type_args.first()) else { return Err(stop(h, "getChildrenOfType of a type that is not a PSI class")) };
    let q = Q::new(&cx);
    Ok(Value::list(q.kids(n).into_iter().filter(|&k| q.is_class(k, c)).map(Value::Psi).collect()))
}


/// The text of the receiver, for `textMatches` / `textContains`.
fn text_of(h: &mut dyn Host, a: &Args<'_>, what: &str) -> Result<(String, ()), Unwind> {
    let (n, cx) = recv(h, a, what)?;
    Ok((Q::new(&cx).text(n), ()))
}

/// `textMatches(CharSequence)`: the text equals it. Another kind of argument (a PSI element, a
/// `StringBuilder`) stops.
fn text_matches(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let (text, ()) = text_of(h, &a, "textMatches")?;
    match a.get(0) {
        Some(Value::Str(k)) => Ok(Value::Bool(k.as_str().is_some_and(|s| s == text))),
        _ => Err(stop(h, "textMatches with an argument that is not a String")),
    }
}

/// `textContains(char)`: the text has that UTF-16 unit.
fn text_contains(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let (text, ()) = text_of(h, &a, "textContains")?;
    match a.get(0) {
        Some(Value::Char(c)) => Ok(Value::Bool(text.encode_utf16().any(|u| u == *c))),
        _ => Err(stop(h, "textContains with an argument that is not a Char")),
    }
}

/// `KtFile.findElementAt(offset)`: the leaf whose range holds the offset; `null` at the end of
/// the text. An offset outside `0..=length` stops.
fn find_element_at(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let (n, cx) = recv(h, &a, "findElementAt")?;
    let Some(Value::Int(off)) = a.get(0).cloned() else { return Err(stop(h, "findElementAt with an argument that is not an Int")) };
    let v = cx.view;
    if n != v.root() {
        return Err(stop(h, "findElementAt on an element that is not the file"));
    }
    let (_, len) = v.text_range(n);
    if off < 0 || off as u32 > len {
        return Err(stop(h, "findElementAt outside the text"));
    }
    Ok(node_or_null(leaf_at(v, off as u32)))
}

/// The leaf holding an offset of the file's text (`None` at its end).
pub fn leaf_at(v: &super::PsiView, off: u32) -> Option<PsiId> {
    (0..v.len()).find(|&x| {
        let (s, e) = v.text_range(x);
        v.is_leaf(x) && s <= off && off < e
    })
}

/// `KtPsiUtil.deparenthesize(e)` (data 0; a null argument gives null), `safeDeparenthesize(e)` (1).
fn deparenthesize(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let Some(cx) = h.file() else { return Err(stop(h, "KtPsiUtil.deparenthesize outside a file")) };
    match a.get(0) {
        Some(Value::Null) if a.data == 0 => Ok(Value::Null),
        Some(Value::Psi(e)) => {
            let d = Q::new(&cx).deparenthesize(*e);
            Ok(node_or_null(if a.data == 1 { d.or(Some(*e)) } else { d }))
        }
        _ => Err(stop(h, "KtPsiUtil.deparenthesize of a value that is not an expression")),
    }
}

/// The declarations `KtPsiUtil.isLocal` takes: every `KtDeclaration` (the dump proves each kind).
fn local_kind(q: Q<'_>, n: PsiId) -> bool {
    q.is(n, "KtDeclaration")
}

/// `KtPsiUtil.isLocal(declaration)`.
fn ktpsiutil_is_local(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let Some(cx) = h.file() else { return Err(stop(h, "KtPsiUtil.isLocal outside a file")) };
    match a.get(0) {
        Some(Value::Psi(d)) if local_kind(Q::new(&cx), *d) => Ok(Value::Bool(super::members::is_local(Q::new(&cx), *d))),
        _ => Err(stop(h, "KtPsiUtil.isLocal of a value that is not a declaration")),
    }
}

/// `PsiTreeUtil.findChildrenOfType(element, C::class.java)`: the descendants of the class, in
/// document order, the element not included.
fn tree_find_children(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let Some(Value::Psi(n)) = a.get(0).cloned() else { return Err(stop(h, "PsiTreeUtil.findChildrenOfType of a value that is not a PSI element")) };
    let Some(cx) = h.file() else { return Err(stop(h, "PsiTreeUtil.findChildrenOfType outside a file")) };
    let Some(c) = class_arg(a.get(1), None) else { return Err(stop(h, "PsiTreeUtil.findChildrenOfType of a class that is not a PSI class")) };
    let xs: Vec<PsiId> = Q::new(&cx).descendants_pre(n, c).into_iter().filter(|&x| x != n).collect();
    h.tick(xs.len() as u64)?;
    Ok(Value::list(xs.into_iter().map(Value::Psi).collect()))
}

/// `PsiTreeUtil.findChildOfType(element, C::class.java, strict = true)`: first descendant matching
/// `C`, excluding `element` when `strict` is true (default).
fn tree_find_child(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let Some(Value::Psi(n)) = a.get(0).cloned() else {
        if matches!(a.get(0), Some(Value::Null)) {
            return Ok(Value::Null);
        }
        return Err(stop(h, "PsiTreeUtil.findChildOfType of a value that is not a PSI element"));
    };
    let Some(cx) = h.file() else { return Err(stop(h, "PsiTreeUtil.findChildOfType outside a file")) };
    let Some(c) = class_arg(a.get(1), None) else { return Err(stop(h, "PsiTreeUtil.findChildOfType of a class that is not a PSI class")) };
    let strict = match a.get(2) {
        Some(Value::Bool(b)) => *b,
        None => true,
        _ => return Err(stop(h, "PsiTreeUtil.findChildOfType strict argument is not a Boolean")),
    };
    let found = Q::new(&cx).descendants_pre(n, c).into_iter().find(|&x| !strict || x != n);
    Ok(node_or_null(found))
}

/// `KtParameter.ownerDeclaration` (2.x): the owner function of a parameter in a parameter list.
/// A context parameter (`context(a: A)`) stops: the dump has no proof of it.
fn owner_declaration(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let (n, cx) = recv(h, &a, "ownerDeclaration")?;
    let q = Q::new(&cx);
    if q.parent(n).is_some_and(|p| q.is(p, "KtContextParameterList")) {
        return Err(stop(h, "ownerDeclaration of a context parameter"));
    }
    Ok(node_or_null(super::members::owner_function(q, n)))
}

/// What `MembersDump.kt`'s `e3Members` prints of the rows with arguments, for element `n`.
pub fn dump_extra(cx: &FileCx<'_>, n: PsiId, put: &mut dyn FnMut(&str, super::dump::Printed)) {
    use super::dump::Printed;
    let q = Q::new(cx);
    let v = cx.view;
    let kt: Vec<PsiId> = (0..v.len()).filter(|&x| q.is(x, "KtElement")).collect();
    let others: Vec<PsiId> = (0..v.len()).filter(|&x| !q.is(x, "KtElement")).collect();
    let runs = |hits: Vec<u32>| {
        let mut out: Vec<String> = Vec::new();
        let mut i = 0;
        while i < hits.len() {
            let mut j = i;
            while j + 1 < hits.len() && hits[j + 1] == hits[j] + 1 {
                j += 1;
            }
            out.push(if j > i { format!("#{}..#{}", hits[i], hits[j]) } else { format!("#{}", hits[i]) });
            i = j + 1;
        }
        format!("[{}]", out.join(","))
    };
    for (key, strict) in [("isAncestor", false), ("isAncestor.strict", true)] {
        let hits: Vec<u32> = kt.iter().enumerate().filter(|&(_, &e)| q.is_ancestor(n, e, strict)).map(|(i, _)| i as u32).collect();
        put(key, Printed::Raw(runs(hits)));
    }
    let count = |strict: bool| others.iter().filter(|&&e| q.is_ancestor(n, e, strict)).count();
    put("isAncestor.others", Printed::Raw(format!("{}/{}", count(false), count(true))));
    let text = q.text(n);
    let dropped: String = {
        let mut u: Vec<u16> = text.encode_utf16().collect();
        u.pop();
        String::from_utf16_lossy(&u)
    };
    put("textMatches", Printed::Raw(format!("{},{},{}", true, text == dropped, false)));
    let has = |c: u16| text.encode_utf16().any(|u| u == c);
    put("textContains", Printed::Raw(format!("{},{}", has(b'\n' as u16), has(b'a' as u16))));
    {
        use super::names::{range_contains_offset as co, range_contains_range as cr};
        let (s, e) = v.text_range(n);
        let p = if n == v.root() { (s, e) } else { v.parent(n).map_or((s, e), |p| v.text_range(p)) };
        let offs = [s as i64 - 1, s as i64, e as i64 - 1, e as i64];
        put("textRange.contains", Printed::Raw(offs.iter().map(|&o| co(s, e, o).to_string()).collect::<Vec<_>>().join(",")));
        let ranges = [(s, e), p, (s, s), (e, e + 1), ((s + 1).min(e), e)];
        let within = ranges.iter().map(|&(a, b)| cr(s, e, a, b).to_string()).collect::<Vec<_>>().join(",");
        put("textRange.containsRange", Printed::Raw(format!("{within};{}", cr(p.0, p.1, s, e))));
    }
    for (key, c) in [("PsiTreeUtil.findChildrenOfType.KtCallExpression", "KtCallExpression"), ("PsiTreeUtil.findChildrenOfType.KtNamedFunction", "KtNamedFunction")] {
        let xs: Vec<PsiId> = q.descendants_pre(n, super::query::cls(c)).into_iter().filter(|&x| x != n).collect();
        put(key, Printed::Refs(xs));
    }
    if q.is(n, "KtExpression") {
        let d = q.deparenthesize(n);
        if d != Some(n) {
            put("KtPsiUtil.deparenthesize", Printed::Ref(d));
        }
    }
    if q.is(n, "KtConstructor") {
        put("KtConstructor.getContainingClassOrObject", Printed::Ref(super::members::containing_class_or_object(q, n)));
    }
    if local_kind(q, n) {
        put("KtPsiUtil.isLocal", Printed::Raw(super::members::is_local(q, n).to_string()));
    }
    if q.is(n, "KtNamedDeclaration") {
        if let Some(i) = q.name_identifier(n) {
            put("nameIdentifier.textOffset", Printed::Raw(v.text_range(i).0.to_string()));
        }
    }
    if n == v.root() {
        let (_, len) = v.text_range(n);
        let mut runs: Vec<String> = Vec::new();
        let mut last = String::new();
        for off in 0..=len {
            let s = match leaf_at(v, off) {
                Some(l) => {
                    let (s, e) = v.text_range(l);
                    format!("{s}..{e}")
                }
                None => "null".to_string(),
            };
            if s != last {
                runs.push(s.clone());
            }
            last = s;
        }
        put("findElementAt", Printed::Raw(format!("[{}]", runs.join(","))));
    }
    if cx.view.gen != Some(crate::rulesrc::spec::ApiGen::V1) && q.is(n, "KtParameter") {
        put("ownerDeclaration", Printed::Ref(super::members::owner_function(q, n)));
    }
}

#[allow(clippy::too_many_arguments)]
fn row(owner: Owner, name: &'static str, kind: MemberKind, arity: Arity, params: &'static [&'static str], extension: bool, verified: bool, inline: bool, f: BuiltinFn, data: u32, doc: &'static str) -> Row {
    Row {
        source: Source::Psi,
        owner,
        name,
        kind,
        arity,
        params,
        extension,
        import: if extension { PSI_UTIL } else { None },
        gens: Gens::Both,
        status: if verified { RowStatus::Verified } else { RowStatus::Unverified },
        evidence: if verified { Evidence::MemberDump } else { Evidence::None },
        inline,
        f,
        data,
        doc,
        implicit: None,
    }
}

/// Register the rows.
pub fn register(t: &mut Table) {
    use MemberKind::{Method, Static};
    let psi = |c: &str| Owner::Class(ClassRef::Psi(super::query::cls(c)));
    let tree = Owner::Class(ClassRef::Host(HostClass::PsiTreeUtil));
    t.add(row(psi("KtModifierListOwner"), "hasModifier", Method, Arity::exactly(1), &["modifier"], false, true, false, has_modifier, 0, "a child of the modifier list of that token type"));
    t.add(row(psi("PsiElement"), "getStrictParentOfType", Method, Arity::exactly(0), &[], true, true, false, parent_of_type, 0, "from the parent up; null at the file"));
    t.add(row(psi("PsiElement"), "getNonStrictParentOfType", Method, Arity::exactly(0), &[], true, true, false, parent_of_type, 1, "from the element itself up"));
    t.add(row(psi("PsiElement"), "getParentOfType", Method, Arity::exactly(1), &["strict"], true, true, false, parent_of_type, 2, "strict: from the parent"));
    t.add(row(tree, "getParentOfType", Static, Arity::range(2, 3), &["element", "aClass", "strict"], false, true, false, tree_parent_of_type, 0, "strict by default"));
    t.add(row(psi("PsiElement"), "collectDescendantsOfType", Method, Arity::range(0, 1), &["predicate"], true, true, true, collect_descendants, 0, "post-order, the receiver included"));
    t.add(row(psi("PsiElement"), "findDescendantOfType", Method, Arity::range(0, 1), &["predicate"], true, true, true, find_descendant, 0, "the first in pre-order, the receiver and leaves included"));
    t.add(row(psi("PsiElement"), "anyDescendantOfType", Method, Arity::range(0, 1), &["predicate"], true, true, true, find_descendant, 1, "findDescendantOfType != null"));
    t.add(row(tree, "collectElementsOfType", Static, Arity::exactly(2), &["element", "classes"], false, true, false, tree_collect_elements, 0, "pre-order, the element included"));
    t.add(row(psi("PsiElement"), "isAncestor", Method, Arity::range(1, 2), &["element", "strict"], true, true, false, is_ancestor, 0, "PsiTreeUtil.isAncestor(this, element, strict)"));
    t.add(row(psi("PsiElement"), "textMatches", Method, Arity::exactly(1), &["text"], false, true, false, text_matches, 0, "the text equals the argument (a String)"));
    t.add(row(psi("PsiElement"), "textContains", Method, Arity::exactly(1), &["c"], false, true, false, text_contains, 0, "the text has the character"));
    t.add(row(psi("KtFile"), "findElementAt", Method, Arity::exactly(1), &["offset"], false, true, false, find_element_at, 0, "the leaf at the offset; null at the end of the text"));
    let kpu = Owner::Class(ClassRef::Host(HostClass::KtPsiUtil));
    t.add(row(kpu, "deparenthesize", Static, Arity::exactly(1), &["expression"], false, true, false, deparenthesize, 0, "parentheses, labels and annotations unwrapped; null in, null out"));
    t.add(row(kpu, "safeDeparenthesize", Static, Arity::exactly(1), &["expression"], false, true, false, deparenthesize, 1, "deparenthesize, or the expression itself"));
    t.add(row(kpu, "isLocal", Static, Arity::exactly(1), &["declaration"], false, true, false, ktpsiutil_is_local, 0, "not a member of the file, a class body or a script"));
    t.add(row(tree, "findChildrenOfType", Static, Arity::exactly(2), &["element", "aClass"], false, true, false, tree_find_children, 0, "the descendants of the class in document order, the element not included"));
    t.add(row(tree, "findChildOfType", Static, Arity::range(2, 3), &["element", "aClass", "strict"], false, true, false, tree_find_child, 0, "first descendant of the class in document order (strict by default)"));
    {
        let mut r = row(psi("KtParameter"), "ownerDeclaration", MemberKind::Property, Arity::exactly(0), &[], false, true, false, owner_declaration, 0, "2.x: the owner function of a parameter in a parameter list");
        r.gens = Gens::Only(crate::rulesrc::spec::ApiGen::V2);
        t.add(r);
    }
    for (i, (name, doc)) in [
        ("isOverride", "hasModifier(OVERRIDE_KEYWORD) (detekt's bytecode)"),
        ("isConstant", "hasModifier(CONST_KEYWORD) (detekt's bytecode)"),
        ("isInline", "hasModifier(INLINE_KEYWORD) (detekt's bytecode)"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut r2 = row(psi("KtModifierListOwner"), name, Method, Arity::exactly(0), &[], true, true, false, detekt_modifier, i as u32, doc);
        r2.import = Some("dev.detekt.psi");
        r2.gens = Gens::Only(crate::rulesrc::spec::ApiGen::V2);
        r2.evidence = Evidence::Probe;
        t.add(r2);
        let mut r1 = row(psi("KtModifierListOwner"), name, Method, Arity::exactly(0), &[], true, true, false, detekt_modifier, i as u32, doc);
        r1.import = Some("io.gitlab.arturbosch.detekt.rules");
        r1.gens = Gens::Only(crate::rulesrc::spec::ApiGen::V1);
        r1.evidence = Evidence::Probe;
        t.add(r1);
    }
    t.add(row(psi("PsiElement"), "getChildrenOfType", Method, Arity::exactly(0), &[], true, true, false, children_of_type, 0, "children, leaves included, that are T"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_register() {
        let mut t = Table::new();
        register(&mut t);
        assert!(t.named("getStrictParentOfType").len() == 1 && t.named("getParentOfType").len() == 2);
    }
}
