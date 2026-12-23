//! From static-types' typecov.rs, unchanged but for the packaging: a type per value expression of a module.
#![allow(dead_code, unused)]
use greenlight::classpath::{Classpath, Null, Ty};
use greenlight::kotlin::{KtFile, KtWorkspace, Soft, K};
use greenlight::rulesrc::admit::{self, TableRows};
use greenlight::rulesrc::allow::Table;
use greenlight::rulesrc::ir::*;
use greenlight::rulesrc::load::load;
use greenlight::rulesrc::spec::ApiGen;
use greenlight::sem::{flow::Nn, stub, Cache, Sem};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

fn trivially_typed(e: &Expr) -> bool {
    match e {
        Expr::Lit(_) | Expr::Is { .. } | Expr::Logic { .. } | Expr::Unary { op: UnOp::Not, .. } | Expr::Object(_) | Expr::EnumEntry { .. } => true,
        Expr::Binary { op, .. } => matches!(op, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::Eq | BinOp::Ne | BinOp::Same | BinOp::NotSame | BinOp::In | BinOp::NotIn),
        _ => false,
    }
}
fn statement(e: &Expr) -> bool {
    matches!(e, Expr::Let { .. } | Expr::Destructure { .. } | Expr::LocalFun { .. } | Expr::Assign { .. } | Expr::AugAssign { .. } | Expr::IncDec { .. } | Expr::For { .. } | Expr::While { .. } | Expr::Break(_) | Expr::Continue(_) | Expr::Return { .. } | Expr::Throw(_))
}
fn jumps(p: &Program, e: ExprId) -> bool {
    match p.expr(e) { Expr::Return { .. } | Expr::Throw(_) | Expr::Break(_) | Expr::Continue(_) => true, Expr::Block(v) => v.last().is_some_and(|&x| jumps(p, x)), _ => false }
}
const UNIT_LAMBDA: &[&str] = &["forEach", "forEachIndexed", "also", "apply", "onEach", "buildString", "buildList"];

/// Marks every expression whose value is used.
fn want(p: &Program, e: ExprId, w: bool, out: &mut HashSet<ExprId>) {
    let x = p.expr(e);
    if w && !statement(x) && !jumps(p, e) { out.insert(e); }
    let lam = |p: &Program, f: FunId, w: bool, out: &mut HashSet<ExprId>| if let Body::Expr(b) = p.funs[f as usize].body { want(p, b, w, out) };
    match x {
        Expr::Block(v) => { let n = v.len(); for (i, &c) in v.iter().enumerate() { want(p, c, w && i + 1 == n, out) } }
        Expr::If { cond, then, els } => { want(p, *cond, true, out); want(p, *then, w, out); if let Some(x) = els { want(p, *x, w, out) } }
        Expr::When(wh) => {
            if let Some(s) = wh.subject { want(p, s, true, out) }
            for b in wh.branches.iter() {
                for c in b.conds.iter() { match c { WhenCond::Value(x) => want(p, *x, true, out), WhenCond::In { range, .. } => want(p, *range, true, out), _ => {} } }
                if let Some(g) = b.guard { want(p, g, true, out) }
                want(p, b.body, w, out);
            }
            if let Some(x) = wh.els { want(p, x, w, out) }
        }
        Expr::For { iter, body, .. } => { want(p, *iter, true, out); want(p, *body, false, out) }
        Expr::While { cond, body, .. } => { want(p, *cond, true, out); want(p, *body, false, out) }
        Expr::Lambda(f) => lam(p, *f, true, out),
        Expr::LocalFun { fun, .. } => fun_body(p, *fun, out),
        Expr::Call { callee, recv, args, .. } => {
            if let Recv::Expr(r) = recv { want(p, *r, true, out) }
            let unit = match callee { Callee::Method(s) => UNIT_LAMBDA.contains(&p.sym(*s)), Callee::Builtin(r) => UNIT_LAMBDA.contains(&Table::global().row(*r).name), _ => false };
            for a in args.iter() {
                match p.expr(a.value) { Expr::Lambda(f) if unit => { out.insert(a.value); lam(p, *f, false, out) } _ => want(p, a.value, true, out) }
            }
        }
        _ => { let mut k = Vec::new(); admit::expr_children(p, e, &mut k); for c in k { want(p, c, true, out) } }
    }
}
fn fun_body(p: &Program, f: FunId, out: &mut HashSet<ExprId>) {
    if let Body::Expr(b) = p.funs[f as usize].body { want(p, b, !matches!(p.expr(b), Expr::Block(_)), out) }
}
fn wants(p: &Program) -> HashSet<ExprId> {
    let mut o = HashSet::new();
    for (i, f) in p.funs.iter().enumerate() {
        if !matches!(f.kind, FunKind::Lambda) { fun_body(p, i as FunId, &mut o) }
        for q in f.params.iter() { if let Some(d) = q.default { want(p, d, true, &mut o) } }
    }
    for c in &p.classes {
        for a in c.super_args.iter() { want(p, a.value, true, &mut o) }
        for q in c.ctor_params.iter() { if let Some(d) = q.default { want(p, d, true, &mut o) } }
        for s in c.init.iter() { match s { InitStep::Field { init, .. } => want(p, *init, true, &mut o), InitStep::Delegate { delegate, .. } => want(p, *delegate, true, &mut o), InitStep::Block(b) => want(p, *b, false, &mut o), _ => {} } }
        for e in c.entries.iter() { for a in e.args.iter() { want(p, a.value, true, &mut o) } }
    }
    for g in &p.globals { if let Body::Expr(b) = g.init { want(p, b, true, &mut o) } }
    o
}

/// The node of the whole expression an IR expression was lowered from (a selector's qualified expression).
pub fn whole(f: &KtFile, n: u32) -> u32 {
    let t = f.tree;
    let mut n = n;
    if let Some(pn) = t.parent_of(n) {
        if matches!(t.k(pn), K::DotQualified | K::SafeQualified) && t.children(pn).last() == Some(n) { n = pn; }
    }
    n
}
fn complete(t: &Ty) -> bool {
    match t { Ty::Unknown => false, Ty::Class { fq, args, .. } if args.is_empty() && ["kotlin.collections.List", "kotlin.collections.MutableList", "kotlin.collections.Set", "kotlin.collections.MutableSet", "kotlin.collections.Map", "kotlin.collections.MutableMap", "kotlin.collections.Collection", "kotlin.collections.Iterable", "kotlin.sequences.Sequence", "kotlin.Array", "kotlin.Pair", "kotlin.Triple", "kotlin.collections.ArrayDeque", "kotlin.Lazy", "java.lang.Class", "kotlin.reflect.KClass"].contains(&&**fq) => false, Ty::Class { args, .. } => args.iter().all(|a| complete(&a.ty) || matches!(a.variance, greenlight::classpath::Variance::Star)), Ty::Param { .. } => true }
}
fn kind(e: &Expr) -> &'static str {
    match e {
        Expr::Lit(_) => "Lit", Expr::Template(_) => "Template", Expr::Local(_) => "Local", Expr::DelegatedLocal(_) => "DelegatedLocal", Expr::This(_) => "This", Expr::Field { .. } => "Field", Expr::Get { .. } => "Get", Expr::Global(_) => "Global",
        Expr::Object(_) => "Object", Expr::EnumEntry { .. } => "EnumEntry", Expr::Constant(_) => "Constant",
        Expr::Call { callee, .. } => match callee { Callee::Fun(_) => "Call.Fun", Callee::Ext(_) => "Call.Ext", Callee::Method(_) => "Call.Method", Callee::Builtin(_) => "Call.Builtin", Callee::Ctor(_) => "Call.Ctor", Callee::Invoke => "Call.Invoke" },
        Expr::Lambda(_) => "Lambda", Expr::CallableRef(_) => "CallableRef", Expr::Block(_) => "Block", Expr::If { .. } => "If", Expr::When(_) => "When",
        Expr::Binary { .. } => "Binary", Expr::Logic { .. } => "Logic", Expr::Unary { .. } => "Unary", Expr::Elvis { .. } => "Elvis", Expr::NotNull(_) => "NotNull", Expr::Is { .. } => "Is", Expr::As { .. } => "As", Expr::Index { .. } => "Index", _ => "stmt",
    }
}

pub type Types = HashMap<ExprId, (Ty, Nn, bool)>;
fn nn_of(t: &Ty) -> Nn { greenlight::sem::flow::FlowTy::of(t.clone()).nn }
fn fq(t: &Ty) -> Option<&str> { if let Ty::Class { fq, .. } = t { Some(fq) } else { None } }
/// What follows from the operands: blocks, branches, lambdas, elvis, declared nullability of a Java member.
fn close(p: &Program, lo: &greenlight::rulesrc::lower::Lowered, kfs: &[KtFile], need: &HashSet<ExprId>, ty: &mut Types) {
    let nothing = Ty::Class { fq: "kotlin.Nothing".into(), args: vec![], null: Null::NotNull, ext_fn: false, suspend_fn: false, flex_mut: false };
    let unit = greenlight::sem::ty::cls("kotlin.Unit");
    let lit = |e: ExprId| -> Option<(Ty, Nn)> {
        let c = |s: &str| Some((greenlight::sem::ty::cls(s), Nn::NotNull));
        match p.expr(e) { Expr::Lit(Lit::Str(_)) | Expr::Template(_) => c("kotlin.String"), Expr::Lit(Lit::Bool(_)) | Expr::Logic { .. } | Expr::Is { .. } | Expr::Unary { op: UnOp::Not, .. } => c("kotlin.Boolean"), Expr::Lit(Lit::Int(_)) => c("kotlin.Int"), Expr::Lit(Lit::Char(_)) => c("kotlin.Char"),
            Expr::Lit(Lit::Null) => Some((Ty::Class { fq: "kotlin.Nothing".into(), args: vec![], null: Null::Nullable, ext_fn: false, suspend_fn: false, flex_mut: false }, Nn::Nullable)), Expr::Lit(Lit::Unit) => c("kotlin.Unit"),
            x if trivially_typed(x) && matches!(x, Expr::Binary { .. }) => c("kotlin.Boolean"), _ => None }
    };
    for (_, v) in ty.iter_mut() { if v.1 == Nn::Unknown && !matches!(v.0, Ty::Unknown) { v.1 = match &v.0 { Ty::Param { null: Null::NotNull, .. } => Nn::NotNull, t => nn_of(t) }; } }
    for _ in 0..12 {
        let mut ch = false;
        for &e in need {
            let cur = ty.get(&e).cloned().unwrap_or((Ty::Unknown, Nn::Unknown, false));
            if !matches!(cur.0, Ty::Unknown) && cur.1 != Nn::Unknown { continue; }
            let get = |x: ExprId, ty: &Types| -> Option<(Ty, Nn)> { if jumps(p, x) { return Some((nothing.clone(), Nn::NotNull)); } if let Some(l) = lit(x) { return Some(l) } let t = ty.get(&x)?; if matches!(t.0, Ty::Unknown) || t.1 == Nn::Unknown { None } else { Some((t.0.clone(), t.1)) } };
            let join = |v: Vec<Option<(Ty, Nn)>>| -> Option<(Ty, Nn)> {
                let mut r: Option<(Ty, Nn)> = None;
                for x in v { let x = x?; if fq(&x.0) == Some("kotlin.Nothing") { if x.1 == Nn::Nullable { r = Some(match r { Some((t, _)) => (t, Nn::Nullable), None => x }); } else if r.is_none() { r = Some(x) } continue; }
                    r = Some(match r { None => x, Some((t, _)) if fq(&t) == Some("kotlin.Nothing") => { let nn = if nn_of(&t) == Nn::Nullable { Nn::Nullable } else { x.1 }; (x.0, nn) }
                        Some((t, n)) if fq(&t) == fq(&x.0) => (if complete(&t) { t } else { x.0 }, if n == Nn::Nullable || x.1 == Nn::Nullable { Nn::Nullable } else { n }), _ => return None }); }
                r
            };
            let new = match p.expr(e) {
                Expr::Block(v) => match v.last() { None => Some((unit.clone(), Nn::NotNull)), Some(&l) if statement(p.expr(l)) => Some((unit.clone(), Nn::NotNull)), Some(&l) => get(l, ty) },
                Expr::If { then, els: Some(b), .. } => join(vec![get(*then, ty), get(*b, ty)]),
                Expr::When(w) => join(w.branches.iter().map(|b| get(b.body, ty)).chain(w.els.map(|x| get(x, ty))).collect()),
                Expr::Elvis { l, r } => match (get(*l, ty), get(*r, ty)) { (Some(a), Some(b)) => join(vec![Some((a.0, Nn::NotNull)), Some(b)]), _ => None },
                Expr::NotNull(x) => get(*x, ty).map(|t| (t.0, Nn::NotNull)),
                Expr::Lambda(f) => match p.funs[*f as usize].body { Body::Expr(b) => { let used = need.contains(&b); let r = if used { get(b, ty) } else { Some((unit.clone(), Nn::NotNull)) }; r.map(|r| (greenlight::sem::ty::cls_args("kotlin.Function1", vec![r.0]), Nn::NotNull)) } _ => None },
                Expr::Call { callee: Callee::Method(m), recv: Recv::Expr(r), args, .. } if p.sym(*m) == "to" && args.len() == 1 => match (get(*r, ty), get(args[0].value, ty)) { (Some(a), Some(b)) => Some((greenlight::sem::ty::cls_args("kotlin.Pair", vec![a.0, b.0]), Nn::NotNull)), _ => None },
                Expr::CallableRef(RefTarget::Fun(_) | RefTarget::Ctor(_)) => Some((greenlight::sem::ty::cls("kotlin.Function1"), Nn::NotNull)),
                Expr::This(_) => Some((Ty::Class { fq: "this".into(), args: vec![], null: Null::NotNull, ext_fn: false, suspend_fn: false, flex_mut: false }, Nn::NotNull)).filter(|_| p.static_class.contains_key(&e) || !kfs.is_empty()),
                _ => None,
            };
            if let Some((t, n)) = new { if n != Nn::Unknown { ty.insert(e, (t, n, cur.2)); ch = true; } }
        }
        if !ch { break }
    }
    let _ = lo;
}

fn t_fb(n: &mut usize) { *n += 1 }
enum Bind { Init(ExprId), Elem(ExprId), Lam(ExprId, String, usize, usize), Decl(greenlight::rulesrc::ir::Ty) }
/// What each `Local` expression is bound to.
fn binds(p: &Program) -> HashMap<ExprId, Bind> {
    #[derive(Clone)]
    enum B { Init(ExprId), Elem(ExprId), Lam(ExprId, String, usize, usize), Decl(greenlight::rulesrc::ir::Ty) }
    fn go(p: &Program, e: ExprId, st: &mut Vec<HashMap<u16, B>>, out: &mut HashMap<ExprId, Bind>) {
        match p.expr(e) {
            Expr::Local(v) => { if let Some(b) = st.len().checked_sub(1 + v.depth as usize).and_then(|i| st[i].get(&v.slot)) { out.insert(e, match b.clone() { B::Init(x) => Bind::Init(x), B::Elem(x) => Bind::Elem(x), B::Lam(a, b, c, d) => Bind::Lam(a, b, c, d), B::Decl(t) => Bind::Decl(t) }); } return; }
            Expr::Let { slot, init: Some(i), .. } => { go(p, *i, st, out); if !matches!(p.expr(*i), Expr::Lit(Lit::Null)) { st.last_mut().unwrap().insert(*slot, B::Init(*i)); } return; }
            Expr::For { binding: Binding::Slot(s), iter, .. } => { st.last_mut().unwrap().insert(*s, B::Elem(*iter)); }
            Expr::When(w) => { if let (Some(s), Some(x)) = (w.subject_slot, w.subject) { st.last_mut().unwrap().insert(s, B::Init(x)); } }
            Expr::LocalFun { fun, .. } => { body(p, *fun, None, st, out); return; }
            Expr::Lambda(f) => { body(p, *f, None, st, out); return; }
            Expr::Call { callee, recv: Recv::Expr(r), args, .. } => {
                let n = match callee { Callee::Method(s) => p.sym(*s).to_string(), Callee::Builtin(r) => Table::global().row(*r).name.to_string(), _ => String::new() };
                go(p, *r, st, out);
                for a in args.iter() { if let Expr::Lambda(f) = p.expr(a.value) { body(p, *f, Some((*r, n.clone())), st, out) } else { go(p, a.value, st, out) } }
                return;
            }
            _ => {}
        }
        let mut k = Vec::new(); admit::expr_children(p, e, &mut k);
        for c in k { go(p, c, st, out) }
    }
    fn body(p: &Program, f: FunId, on: Option<(ExprId, String)>, st: &mut Vec<HashMap<u16, B>>, out: &mut HashMap<ExprId, Bind>) {
        let fm = &p.funs[f as usize];
        let mut m = HashMap::new();
        for (i, q) in fm.params.iter().enumerate() { if let Some(t) = q.ty { m.insert(q.slot, B::Decl(t)); } else if let Some((r, n)) = &on { m.insert(q.slot, B::Lam(*r, n.clone(), i, fm.params.len())); } }
        st.push(m);
        for q in fm.params.iter() { if let Some(d) = q.default { go(p, d, st, out) } }
        if let Body::Expr(b) = fm.body { go(p, b, st, out) }
        st.pop();
    }
    let mut out = HashMap::new();
    for (i, f) in p.funs.iter().enumerate() { if !matches!(f.kind, FunKind::Lambda | FunKind::Local | FunKind::Anonymous) { body(p, i as FunId, None, &mut vec![], &mut out) } }
    for c in &p.classes {
        let mut m = HashMap::new();
        for q in c.ctor_params.iter() { if let Some(t) = q.ty { m.insert(q.slot, B::Decl(t)); } }
        let mut st = vec![m];
        for a in c.super_args.iter() { go(p, a.value, &mut st, &mut out) }
        for s in c.init.iter() { match s { InitStep::Field { init, .. } => go(p, *init, &mut st, &mut out), InitStep::Delegate { delegate, .. } => go(p, *delegate, &mut st, &mut out), InitStep::Block(b) => go(p, *b, &mut st, &mut out), _ => {} } }
    }
    out
}
/// Members and calls on a receiver the fallback typed: the result type by the static class table (`static_class`) or the library's members.
fn member_fallback(p: &Program, kfs: &[KtFile], w: &stub::World, need: &HashSet<ExprId>, ty: &mut Types) {
    let mut cache = Cache::default();
    let mut sem = Sem::new(&kfs[0], w, w.file_stub(0).unwrap(), &mut cache);
    for &e in need {
        if ty.get(&e).is_some_and(|t| !matches!(t.0, Ty::Unknown) && t.1 != Nn::Unknown) { continue; }
        let (r, name, args, safe) = match p.expr(e) { Expr::Get { recv: Recv::Expr(r), name, safe } => (*r, p.sym(*name).to_string(), None, *safe), Expr::Call { callee: Callee::Method(m), recv: Recv::Expr(r), args, safe, .. } => (*r, p.sym(*m).to_string(), Some(args.len()), *safe), _ => continue };
        let Some(rt) = ty.get(&r).filter(|t| !matches!(t.0, Ty::Unknown)).cloned() else { continue };
        let t = greenlight::sem::ty::with_null(rt.0.clone(), Null::NotNull);
        let got = match args {
            None => { let (m, _) = sem.members(&t, &name); m.iter().find(|m| m.sig.kind == greenlight::sem::SigKind::Prop && m.sig.params.is_empty()).map(|m| greenlight::sem::ty::subst(&m.sig.ret, &m.env)).or_else(|| sem.java_prop_type(&t, &name)) }
            Some(n) => { let (m, _) = sem.members(&t, &name); m.iter().find(|m| m.sig.kind == greenlight::sem::SigKind::Fun && m.sig.params.len() == n && m.sig.tparams.is_empty()).map(|m| greenlight::sem::ty::subst(&m.sig.ret, &m.env)).or_else(|| { let c = |s: &str| Some(greenlight::sem::ty::cls(s)); let el = |t: &Ty| match t { Ty::Class { args, .. } => args.first().map(|a| a.ty.clone()), _ => None };
                // the small signature table for what the resolver leaves open
                match name.as_str() { "any" | "all" | "none" | "isEmpty" | "isNotEmpty" | "startsWith" | "endsWith" | "contains" | "isNullOrEmpty" | "isNullOrBlank" | "isBlank" | "isNotBlank" | "matches" | "containsMatchIn" | "hasModifier" => c("kotlin.Boolean"),
                    "count" | "indexOf" | "indexOfFirst" => c("kotlin.Int"), "trim" | "lowercase" | "uppercase" | "removePrefix" | "removeSuffix" | "substringBefore" | "substringAfter" | "substringAfterLast" | "substringBeforeLast" | "replace" | "take" | "drop" | "joinToString" | "substring" | "removeSurrounding" | "replaceFirst" if fq(&t) == Some("kotlin.String") || name == "joinToString" => c("kotlin.String"),
                    "takeIf" | "takeUnless" => Some(greenlight::sem::ty::with_null(t.clone(), Null::Nullable)),
                    "filter" | "filterNot" | "orEmpty" | "also" | "apply" | "sorted" | "reversed" | "toList" | "distinct" | "onEach" | "toSet" | "drop" | "take" => Some(t.clone()),
                    "first" | "last" | "single" => el(&t), "firstOrNull" | "lastOrNull" | "singleOrNull" | "find" | "getOrNull" => el(&t).map(|t| greenlight::sem::ty::with_null(t, Null::Nullable)), _ => None } }) }
        };
        if let Some(t) = got { if !matches!(t, Ty::Unknown) { let nn = nn_of(&t); let nn = if safe { Nn::Nullable } else if nn == Nn::Unknown { Nn::NotNull } else { nn }; ty.insert(e, (t, nn, false)); } }
    }
}


pub fn types(p: &Program, lo: &greenlight::rulesrc::lower::Lowered, kfs: &[KtFile], w1: &stub::World, w0: &stub::World) -> Types {
        let need = wants(p);

        let mut types: HashMap<ExprId, (Ty, Nn, bool)> = HashMap::new(); let mut t_fallback = 0usize;
        for (fi, f) in kfs.iter().enumerate() {
            let es: Vec<ExprId> = need.iter().copied().filter(|&e| lo.nodes[e as usize].0 == fi as u32).collect();
            let mut c0 = Cache::default(); let mut c1 = Cache::default();
            let mut s0 = Sem::new(f, &w0, w0.file_stub(fi as u32).unwrap(), &mut c0);
            let mut s1 = Sem::new(f, &w1, w1.file_stub(fi as u32).unwrap(), &mut c1);
            for e in es {
                let n = whole(f, lo.nodes[e as usize].1);
                let k0 = !matches!(s0.flow_type(n).ty, Ty::Unknown) || !matches!(s0.type_of(n), Ty::Unknown);
                let ft = s1.flow_type(n);
                let mut ty = ft.ty; let mut nn = ft.nn;
                if matches!(ty, Ty::Unknown) { ty = s1.type_of(n); if nn == Nn::Unknown { nn = greenlight::sem::flow::FlowTy::of(ty.clone()).nn } }
                if nn == Nn::Unknown { if let Ty::Param { null: Null::NotNull, .. } = ty { nn = Nn::NotNull } }
                types.insert(e, (ty, nn, k0));
            }
        }
        let raw = types.clone();
        close(p, lo, &kfs, &need, &mut types);
        let b = binds(p);
        // Fallback: a local whose use the resolver leaves open has the type of what it is bound to.
        for _ in 0..8 {
            let mut ch = false;
            for &e in &need {
                if types.get(&e).is_some_and(|t| !matches!(t.0, Ty::Unknown) && t.1 != Nn::Unknown) { continue; }
                let Some(bd) = b.get(&e) else { continue };
                let get = |x: ExprId, types: &Types| types.get(&x).filter(|t| !matches!(t.0, Ty::Unknown) && t.1 != Nn::Unknown).cloned();
                let arg = |t: &Ty, i: usize| match t { Ty::Class { args, .. } => args.get(i).map(|a| (a.ty.clone(), nn_of(&a.ty), false)).filter(|t| !matches!(t.0, Ty::Unknown)), _ => None };
                let new = match bd {
                    Bind::Init(i) => get(*i, &types),
                    Bind::Elem(i) => get(*i, &types).and_then(|t| arg(&t.0, 0)),
                    Bind::Lam(r, name, k, n) => get(*r, &types).and_then(|t| if ["let", "also", "takeIf", "takeUnless", "run", "apply"].contains(&name.as_str()) { Some((t.0.clone(), Nn::NotNull, false)) } else if name == "forEachIndexed" || name == "mapIndexed" { if *k == 0 { Some((greenlight::sem::ty::cls("kotlin.Int"), Nn::NotNull, false)) } else { arg(&t.0, 0) } } else if fq(&t.0) == Some("kotlin.String") { Some((greenlight::sem::ty::cls("kotlin.Char"), Nn::NotNull, false)) } else if fq(&t.0).is_some_and(|f| f.ends_with("Map")) && *n == 1 { Some((greenlight::sem::ty::cls("kotlin.collections.Map.Entry"), Nn::NotNull, false)) } else { arg(&t.0, *k) }),
                    Bind::Decl(ty) => Some((greenlight::sem::ty::cls(&format!("{:?}", ty.class)), if ty.nullable { Nn::Nullable } else { Nn::NotNull }, false)),
                };
                if let Some(t) = new { let t = if t.1 == Nn::Unknown { (t.0, Nn::NotNull, t.2) } else { t }; types.insert(e, t); ch = true; t_fb(&mut t_fallback); }
            }
            if !ch { break }
            member_fallback(p, &kfs, &w1, &need, &mut types);
            close(p, lo, &kfs, &need, &mut types);
        }
        // Lowering's own class facts (they include its smart casts) where the resolver has none; nullability stays open.
        for _ in 0..6 {
            let mut ch = false;
            for &e in &need {
                if types.get(&e).is_some_and(|t| !matches!(t.0, Ty::Unknown)) { continue; }
                let Some(c) = p.static_class.get(&e) else { continue };
                let n = admit::class_name(*c).to_string();
                let fq = match c { ClassRef::Psi(_) if n.starts_with("Kt") => format!("org.jetbrains.kotlin.psi.{n}"), ClassRef::Builtin(_) if ["String", "Int", "Boolean", "Char", "Regex"].contains(&n.as_str()) => format!("kotlin.{n}"), _ => continue };
                types.insert(e, (greenlight::sem::ty::cls(&fq), if matches!(p.expr(e), Expr::Get { safe: true, .. } | Expr::Call { safe: true, .. }) { Nn::Nullable } else { Nn::Unknown }, false)); ch = true;
            }
            for &e in &need {
                if types.get(&e).is_some_and(|t| !matches!(t.0, Ty::Unknown)) { continue; }
                let Some(Bind::Init(i)) = b.get(&e) else { continue };
                if let Some(t) = types.get(i).filter(|t| !matches!(t.0, Ty::Unknown)).cloned() { types.insert(e, t); ch = true; }
            }
            if !ch { break }
            member_fallback(p, &kfs, &w1, &need, &mut types);
            close(p, lo, &kfs, &need, &mut types);
        }
        types
}
