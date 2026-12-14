//! Boolean-only recovery for initializers that the normal resolver leaves unknown.
use super::{getter_expression, is_library_call, lambda_result};
use crate::classpath::Null;
use crate::rules::{prelude::*, psi};
use crate::sem::infer::Val;
use crate::sem::stub::{DeclKind, Hint};
use crate::sem::ty::{fn_parts, fq_of, is_class, Ty};
use crate::sem::{name_str, Cache, Local, Sem, Sig, SigKind};

/// Limit this recovery to the naming rule. Only the Boolean classification matters here,
/// not the nullability or a type that could be reused for overload resolution.
pub(super) fn inferred_boolean(cx: &mut Sem, decl: u32) -> bool {
    let f = cx.f;
    if f.tree.k(decl) != K::Property || psi::declared_type(f, decl).is_some() {
        return false;
    }
    let init = if let Some(d) = f.tree.child(decl, K::PropertyDelegate) {
        let Some(e) = f.tree.first_child(d) else { return false };
        if !is_library_call(cx, e, "lazy", &["kotlin"]) {
            return false;
        }
        lambda_result(f, e)
    } else {
        psi::initializer(f, decl).or_else(|| getter_expression(f, decl))
    };
    init.is_some_and(|e| boolean_result(cx, e, 0, true))
}

/// Kotlin's common type drops error types from failed references when another
/// arm supplies a concrete type. Do not treat an arbitrary Unknown as an error:
/// a known declaration with an unsupported initializer can have any type.
fn missing_reference(cx: &mut Sem, e: u32) -> bool {
    let f = cx.f;
    let e = if f.tree.k(e) == K::Block {
        let Some(last) = f.tree.last_child(e) else { return false };
        immutable_initializer(cx, last).unwrap_or(last)
    } else {
        e
    };
    if !matches!(f.tree.k(e), K::DotQualified | K::SafeQualified) || !matches!(cx.type_of(e), Ty::Unknown) {
        return false;
    }
    let Some((recv, call)) = psi::qualified_parts(f, e) else { return false };
    if !matches!(cx.type_of(recv), Ty::Unknown) {
        return false;
    }
    if f.tree.k(call) == K::Call
        && psi::callee_name(f, call).is_some_and(|name| cx.scan_scopes(cx.fs, name_str(name)).unknown_explicit)
    {
        return true;
    }
    let recv = immutable_initializer(cx, recv).unwrap_or(recv);
    let recv = match f.tree.k(recv) {
        K::DotQualified => {
            let Some((this, field)) = psi::qualified_parts(f, recv) else { return false };
            if f.tree.k(this) != K::This {
                return false;
            }
            field
        }
        K::NameRef => recv,
        _ => return false,
    };
    if let Val::Local(Local::Var(v)) = cx.resolve_value(recv, f.text(recv)) {
        return f
            .tree
            .child(v, K::TypeReference)
            .is_some_and(|tr| cx.scan_scopes(cx.fs, f.text_str(tr).trim_end_matches('?')).unknown_explicit);
    }
    let Some(class) = f.tree.ancestor(e, &[K::Class]) else { return false };
    let members = cx.node_members(class, f.text(recv));
    let [member] = members.as_slice() else { return false };
    let Some(tr) = f.tree.child(*member, K::TypeReference) else { return false };
    cx.scan_scopes(cx.fs, f.text_str(tr).trim_end_matches('?')).unknown_explicit
}

fn immutable_initializer(cx: &mut Sem, e: u32) -> Option<u32> {
    let f = cx.f;
    if f.tree.k(e) != K::NameRef {
        return None;
    }
    let Val::Local(Local::Var(d)) = cx.resolve_value(e, f.text(e)) else { return None };
    if f.own_token(d, T::Val).is_none() || psi::declared_type(f, d).is_some() {
        return None;
    }
    psi::initializer(f, d)
}

fn composition_local(cx: &mut Sem, recv: u32) -> bool {
    let f = cx.f;
    if f.tree.k(recv) != K::NameRef {
        return false;
    }
    if !matches!(cx.resolve_value(recv, f.text(recv)), Val::Top(_) | Val::Unknown(_)) {
        return false;
    }
    let scopes = cx.scan_scopes(cx.fs, name_str(f.text(recv)));
    let [sig] = scopes.levels[0].as_slice() else { return false };
    let Ty::Class { fq, args, .. } = &sig.ret else { return false };
    matches!(&**fq, "androidx.compose.runtime.ProvidableCompositionLocal" | "androidx.compose.runtime.CompositionLocal")
        && args.len() == 1
        && is_class(&args[0].ty, "kotlin.Boolean")
}

/// Follow at most one source declaration. Keep its resolver local so that
/// speculative types cannot become answers for other rules.
fn boolean_signature(cx: &mut Sem, sig: &Sig, depth: u8) -> bool {
    if is_class(&sig.ret, "kotlin.Boolean") {
        return true;
    }
    if !matches!(sig.ret, Ty::Unknown) {
        return false;
    }
    let Some(id) = sig.decl else { return false };
    let decl = cx.w.decl(id);
    if !matches!(decl.ret, Hint::None | Hint::CallOf(_)) {
        return false;
    }
    cx.w.with_file(id.0, cx.fs.file, cx.f, |other| {
        let body = if other.tree.k(decl.node) == K::Property {
            getter_expression(other, decl.node)
        } else {
            psi::body_expression(other, decl.node)
        };
        let Some(body) = body else { return false };
        if !matches!(other.tree.k(body), K::If | K::When | K::Call | K::Binary) {
            return false;
        }
        let mut cache = Cache::default();
        let mut nested = Sem::new(other, cx.w, &cx.w.files[id.0 as usize], &mut cache);
        nested.with_unresolved_supers_ignored(|local| boolean_result(local, body, depth + 1, false))
    })
}

/// For a converter of the form <T>(..., default: T, convert: (S) -> T): T,
/// a missing imported type in the default argument need not hide the result
/// of a typed conversion. Reject any other lower bound that could widen T.
fn boolean_conversion(cx: &mut Sem, call: u32) -> bool {
    let f = cx.f;
    let Some(last) = lambda_result(f, call) else { return false };
    if f.tree.child(call, K::TypeArgumentList).is_some() || !is_class(&cx.type_of(last), "kotlin.Boolean") {
        return false;
    }
    let Ok(candidates) = cx.call_cands_rc(call) else { return false };
    let [candidate] = candidates.as_slice() else { return false };
    let sig = &candidate.sig;
    let Some((converter, inputs)) = sig.params.split_last() else { return false };
    let Some((None, _, result)) = fn_parts(&converter.ty) else { return false };
    let Ty::Param { name, .. } = result else { return false };
    if sig.tparams.len() != 1 || *sig.tparams[0] != **name || result != &sig.ret || sig.recv.is_some() {
        return false;
    }
    let args: Vec<_> = psi::value_args(f, call).collect();
    if args.len() != inputs.len() {
        return false;
    }
    inputs.iter().zip(args).all(|(param, a)| {
        if param.vararg || psi::is_named_arg(f, a) {
            return false;
        }
        if !crate::sem::solve::mentions_param(&param.ty) {
            return true;
        }
        let Some(arg) = psi::arg_expression(f, a) else { return false };
        param.ty == *result && (is_class(&cx.type_of(arg), "kotlin.Boolean") || missing_reference(cx, arg))
    })
}

/// A stub may have lost the value argument of an inferred Map. Inspect the
/// initializer only for a single project property and the built-in map types.
fn boolean_index(cx: &mut Sem, e: u32) -> bool {
    let f = cx.f;
    let Some(index) = f.tree.child(e, K::Indices) else { return false };
    if f.tree.children(index).count() != 1 {
        return false;
    }
    let Some(collection) = f.tree.first_child(e) else { return false };
    if f.tree.k(collection) != K::DotQualified {
        return false;
    }
    let Some((owner, property)) = psi::qualified_parts(f, collection) else { return false };
    if f.tree.k(property) != K::NameRef {
        return false;
    }
    let ty = cx.type_of(owner);
    if !matches!(cx.type_of(collection), Ty::Unknown) {
        return false;
    }
    let (members, _) = cx.members(&ty, name_str(f.text(property)));
    let [member] = members.as_slice() else { return false };
    let Some(id) = member.sig.decl else { return false };
    let decl = cx.w.decl(id);
    if decl.kind != DeclKind::Prop || !matches!(decl.ret, Hint::None) {
        return false;
    }
    cx.w.with_file(id.0, cx.fs.file, f, |other| {
        let Some(init) = psi::initializer(other, decl.node) else { return false };
        let mut cache = Cache::default();
        let mut nested = Sem::new(other, cx.w, &cx.w.files[id.0 as usize], &mut cache);
        let result = nested.type_of(init);
        let Ty::Class { fq, args, .. } = result else { return false };
        matches!(&*fq, "kotlin.collections.Map" | "kotlin.collections.MutableMap")
            && args.len() == 2
            && is_class(&args[1].ty, "kotlin.Boolean")
    })
}

fn boolean_result(cx: &mut Sem, expr: u32, depth: u8, follow: bool) -> bool {
    let f = cx.f;
    let e = psi::deparenthesize(f, expr);
    if depth > 6 {
        return false;
    }
    match cx.type_of(e) {
        Ty::Class { fq, null: Null::NotNull | Null::Nullable, .. } => return &*fq == "kotlin.Boolean",
        Ty::Unknown => {}
        _ => return false,
    }
    let t = f.tree;
    match t.k(e) {
        K::ArrayAccess if follow => boolean_index(cx, e),
        K::Call if !follow => boolean_conversion(cx, e),
        K::Binary if f.op_kind(e) == T::Elvis => {
            let (Some(l), Some(r)) = (t.first_child(e), t.last_child(e)) else { return false };
            if matches!(t.k(r), K::Return | K::Throw | K::Break | K::Continue) {
                return boolean_result(cx, l, depth + 1, follow);
            }
            boolean_arms(cx, [l, r], depth, follow)
        }
        K::Block => t.last_child(e).is_some_and(|x| boolean_result(cx, x, depth + 1, follow)),
        K::When => {
            let entries = t.children(e).filter(|&n| t.k(n) == K::WhenEntry);
            let mut any = false;
            for entry in entries {
                let Some(body) = crate::sem::solve::when_body(f, entry) else { return false };
                if t.k(body) == K::Null || missing_reference(cx, body) {
                    continue;
                }
                if !boolean_result(cx, body, depth + 1, follow) {
                    return false;
                }
                any = true;
            }
            any
        }
        K::If => {
            let branch = |kind| t.child(e, kind).and_then(|x| t.last_child(x));
            let (Some(a), Some(b)) = (branch(K::Then), branch(K::Else)) else { return false };
            boolean_arms(cx, [a, b], depth, follow)
        }
        K::DotQualified | K::SafeQualified if follow => qualified_boolean(cx, e, depth),
        _ => false,
    }
}

fn boolean_arms(cx: &mut Sem, [a, b]: [u32; 2], depth: u8, follow: bool) -> bool {
    let left = boolean_result(cx, a, depth + 1, follow);
    let right = boolean_result(cx, b, depth + 1, follow);
    (left && (right || missing_reference(cx, b))) || (right && missing_reference(cx, a))
}

fn qualified_boolean(cx: &mut Sem, e: u32, depth: u8) -> bool {
    let f = cx.f;
    let t = f.tree;
    let Some((receiver, call)) = psi::qualified_parts(f, e) else { return false };
    if t.k(call) == K::NameRef && f.text(call) == b"current" && composition_local(cx, receiver) {
        return true;
    }
    let name = if t.k(call) == K::NameRef {
        f.text(call)
    } else if let Some(n) = psi::callee_name(f, call) {
        n
    } else {
        return false;
    };
    if t.k(call) == K::Call {
        if let Ok(candidates) = cx.call_cands_rc(call) {
            return !candidates.is_empty() && candidates.iter().all(|c| boolean_signature(cx, &c.sig, depth));
        }
    }
    let mut ty = cx.type_of(receiver);
    if matches!(ty, Ty::Unknown)
        && t.k(receiver) == K::NameRef
        && !matches!(cx.resolve_value(receiver, f.text(receiver)), Val::Local(_))
    {
        if let Some(c) = t.ancestor(receiver, &[K::Class]) {
            if let [member] = cx.node_members(c, f.text(receiver)).as_slice() {
                ty = cx.local_type(Local::Var(*member));
            }
        }
    }
    let (members, _) = cx.members(&ty, name_str(name));
    let shape = (t.k(call) == K::Call).then(|| cx.arg_shape(call));
    if !members.is_empty() {
        // A member takes precedence over an imported extension. Require agreement
        // from every overload that could accept these arguments.
        let Some(shape) = shape else { return false };
        let mut matched = false;
        for m in members {
            let sig = &m.sig;
            if sig.kind != SigKind::Fun || sig.recv.is_some() {
                return false;
            }
            if !cx.fits(sig, &shape) {
                continue;
            }
            if !boolean_signature(cx, sig, depth) {
                return false;
            }
            matched = true;
        }
        return matched;
    }

    // During error recovery Kotlin can retain the result of a single explicitly
    // imported property even for a receiver type mismatch. Never guess between
    // competing property declarations or substitute a star import here.
    let scopes = cx.scan_scopes(cx.fs, name_str(name));
    let exts = &scopes.levels[0];
    if scopes.unknown_explicit || exts.is_empty() {
        return false;
    }
    let Some(shape) = shape else {
        let [sig] = exts.as_slice() else { return false };
        return sig.kind == SigKind::Prop && sig.recv.is_some() && boolean_signature(cx, sig, depth);
    };
    exts.iter().all(|sig| {
        let Some(recv) = &sig.recv else { return false };
        sig.kind == SigKind::Fun
            && (matches!(ty, Ty::Unknown) || fq_of(&ty) == fq_of(recv))
            && cx.fits(sig, &shape)
            && boolean_signature(cx, sig, depth)
    })
}
