//! Rules shaped like the ones a project already has: a lint `Detector` (`api::lint`) and a detekt
//! `Rule` (`api::detekt`), so that porting one is a translation rather than a redesign.
//!
//! Both are layers over greenlight's own rule interfaces (`rules::LintCheck`, `rules::KtRule`):
//! `api::lint::detector(d)` and `api::detekt::rule(r)` turn one into a check or rule like the
//! built-in ones, which runs in the same single pass, honours `@Suppress` / `@SuppressLint` /
//! `tools:ignore`, the baseline and the configuration, and works in a Rust rule crate
//! (`cli::run_with`) and in a plugin (`export_plugin!`) alike.
//!
//! The Kotlin hooks of both run in the second pass, where names and types are resolved, so their
//! contexts can answer the questions custom rules ask: does this call resolve to
//! `pkg.Class.method`? is this class a subtype of `X`? which annotations does this declaration
//! carry? Every answer is three-valued, as everywhere in greenlight: `Some(true)`, `Some(false)`,
//! or `None` when the resolver cannot tell (a library that is not on the classpath, an overload
//! it does not choose between). A rule reports on `Some(true)` only, and on unknown says nothing.
//!
//! See `docs/CUSTOM-RULES.md`, section 5, for side-by-side translations.

pub mod detekt;
pub mod ktlint;
pub mod lint;
pub mod psi;

use crate::classpath::{self as cp, callable_flags, param_flags, CallableKind};
use crate::kotlin::{KtFile, KtWorkspace, K};
use crate::rules::Sink;
use crate::sem::flow::{FlowTy, Nn};
use crate::sem::stub::{flag, is_composable_type, DeclId, DeclKind};
use crate::sem::ty::{self, Null, Ty};
use crate::sem::{Cls, Sem, SigKind};

/// Nullability of a [`ResolvedType`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nullability {
    NotNull,
    Nullable,
    /// A Java platform type (`T!`).
    Platform,
}

/// A resolved Kotlin or Java class type, with its nullability and concrete type arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedType {
    /// Qualified class name (`kotlin.Boolean`, `kotlin.collections.List`, `com.example.Foo`).
    pub fq: String,
    pub nullability: Nullability,
    /// Resolved type arguments, in source order (`None` for a `*` projection or unknown argument).
    pub args: Vec<Option<ResolvedType>>,
}

impl ResolvedType {
    /// Whether this type's qualified class name equals `fq` (ignoring nullability and type arguments).
    pub fn is(&self, fq: &str) -> bool {
        self.fq == fq
    }

    pub fn is_nullable(&self) -> bool {
        self.nullability == Nullability::Nullable
    }

    pub fn is_not_null(&self) -> bool {
        self.nullability == Nullability::NotNull
    }

    pub fn is_platform(&self) -> bool {
        self.nullability == Nullability::Platform
    }

    /// The last dot-separated segment of `fq`.
    pub fn simple_name(&self) -> &str {
        self.fq.rsplit('.').next().unwrap_or(&self.fq)
    }

    /// Compact, lossless serialization used across the plugin boundary.
    pub(crate) fn encode(&self) -> String {
        let mut out = String::new();
        self.encode_into(&mut out);
        out
    }

    fn encode_into(&self, out: &mut String) {
        out.push_str(&self.fq);
        if !self.args.is_empty() {
            out.push('<');
            for (i, a) in self.args.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                match a {
                    Some(t) => t.encode_into(out),
                    None => out.push('*'),
                }
            }
            out.push('>');
        }
        match self.nullability {
            Nullability::NotNull => {}
            Nullability::Nullable => out.push('?'),
            Nullability::Platform => out.push('!'),
        }
    }

    pub(crate) fn decode(s: &str) -> Option<ResolvedType> {
        let (t, rest) = Self::decode_prefix(s)?;
        rest.is_empty().then_some(t)
    }

    fn decode_prefix(s: &str) -> Option<(ResolvedType, &str)> {
        let end = s.find(['<', ',', '>', '?', '!']).unwrap_or(s.len());
        let fq = &s[..end];
        if fq.is_empty() {
            return None;
        }
        let mut rest = &s[end..];
        let mut args = Vec::new();
        if let Some(after) = rest.strip_prefix('<') {
            rest = after;
            loop {
                if let Some(after_star) = rest.strip_prefix('*') {
                    args.push(None);
                    rest = after_star;
                } else {
                    let (arg, r) = Self::decode_prefix(rest)?;
                    args.push(Some(arg));
                    rest = r;
                }
                if let Some(after_comma) = rest.strip_prefix(',') {
                    rest = after_comma;
                } else if let Some(after_gt) = rest.strip_prefix('>') {
                    rest = after_gt;
                    break;
                } else {
                    return None;
                }
            }
        }
        let (nullability, rest) = if let Some(r) = rest.strip_prefix('?') {
            (Nullability::Nullable, r)
        } else if let Some(r) = rest.strip_prefix('!') {
            (Nullability::Platform, r)
        } else {
            (Nullability::NotNull, rest)
        };
        Some((ResolvedType { fq: fq.to_string(), nullability, args }, rest))
    }
}

impl std::fmt::Display for ResolvedType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.encode())
    }
}

/// A property or Java field declared on a class, returned by `class_properties`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassProperty {
    pub name: String,
    pub ty: Option<ResolvedType>,
    pub is_var: bool,
    pub is_const: bool,
    pub is_ctor_param: bool,
}

fn nullability_of(n: Null) -> Nullability {
    match n {
        Null::NotNull => Nullability::NotNull,
        Null::Nullable => Nullability::Nullable,
        Null::Platform => Nullability::Platform,
    }
}

fn resolved_type_from_ty(t: &Ty) -> Option<ResolvedType> {
    let Ty::Class { fq, args, null, .. } = t else { return None };
    let args = args.iter().map(|a| resolved_type_from_ty(&a.ty)).collect();
    Some(ResolvedType { fq: fq.to_string(), nullability: nullability_of(*null), args })
}

fn resolved_type_from_flow(ft: &FlowTy) -> Option<ResolvedType> {
    let mut rt = resolved_type_from_ty(&ft.ty)?;
    rt.nullability = match ft.nn {
        Nn::NotNull => Nullability::NotNull,
        Nn::Nullable => Nullability::Nullable,
        Nn::Platform => Nullability::Platform,
        Nn::Unknown => rt.nullability,
    };
    Some(rt)
}

/// What a call resolved to: a function, a constructor or a property accessor, and where it is
/// declared. lint's `PsiMethod` as its detectors use it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Method {
    /// The function's name (`makeText`); for a constructor, the class's simple name.
    pub name: String,
    /// The class (or object, or companion object) it is a member of, qualified
    /// (`android.widget.Toast`, `com.example.Repo.Companion`); for a top-level function, its
    /// package (`androidx.compose.material3`).
    pub owner: String,
    /// Whether it is a member of `owner` (else a top-level function of the package `owner`).
    pub member: bool,
    pub kind: MethodKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MethodKind {
    Function,
    Constructor,
    /// A property called as a function (`val onClick: () -> Unit` called as `onClick()`).
    Property,
}

impl Method {
    /// The qualified name: `android.widget.Toast.makeText`, `androidx.compose.material3.Button`;
    /// for a constructor, the class's (`android.app.AlertDialog.Builder`).
    pub fn fq(&self) -> String {
        match self.kind {
            MethodKind::Constructor => self.owner.clone(),
            _ if self.owner.is_empty() => self.name.clone(),
            _ => format!("{}.{}", self.owner, self.name),
        }
    }

    /// The class it is a member of (`PsiMethod.containingClass`); `None` for a top-level function.
    /// lint sees a top-level function as a member of its file's facade class (`ButtonKt`), which
    /// greenlight does not name: compare `package()` and `name` instead.
    pub fn containing_class(&self) -> Option<&str> {
        self.member.then_some(self.owner.as_str())
    }

    /// The package of a top-level function; `None` for a member.
    pub fn package(&self) -> Option<&str> {
        (!self.member).then_some(self.owner.as_str())
    }

    /// lint's `evaluator.isMemberInClass(method, fq)`: a member declared in that very class (not
    /// in a subclass, not inherited into one).
    pub fn is_member_in_class(&self, class: &str) -> bool {
        self.member && self.owner == class
    }
}

/// What the type queries are answered from. In a Rust rule crate, the resolver itself; in a
/// plugin, greenlight across the plugin interface. Not for rules to implement.
#[doc(hidden)]
pub trait Resolver {
    /// The declarations a call node can mean. `None`: unknown.
    fn callees(&mut self, call: u32) -> Option<Vec<Method>>;
    /// The qualified names of a class-like node's supertypes (itself first), and whether that is
    /// all of them. `None`: unknown.
    fn supertypes(&mut self, class: u32) -> Option<(Vec<String>, bool)>;
    /// The same, for a class named by its qualified name.
    fn supertypes_of(&mut self, fq: &str) -> Option<(Vec<String>, bool)>;
    /// The qualified name of an annotation entry's class. `None`: unknown.
    fn annotation(&mut self, entry: u32) -> Option<String>;
    /// The resolved type of an expression node (with smart casts). `None`: unknown.
    fn type_of_expr(&mut self, _expr: u32) -> Option<ResolvedType> {
        None
    }
    /// The resolved type of a `TypeReference` node. `None`: unknown.
    fn type_of_ref(&mut self, _type_ref: u32) -> Option<ResolvedType> {
        None
    }
    /// The resolved receiver type of a call expression (explicit or implicit). `None`: unknown.
    fn receiver_type(&mut self, _call: u32) -> Option<ResolvedType> {
        None
    }
    /// Properties and Java fields declared directly on class `fq`. `None`: class unknown.
    fn class_properties(&mut self, _fq: &str) -> Option<Vec<ClassProperty>> {
        None
    }
    /// Qualified names of annotations on class `fq`. `None`: class or annotation unknown.
    fn class_annotations(&mut self, _fq: &str) -> Option<Vec<String>> {
        None
    }
    /// Whether `node` is inside a `@Composable` function or composable lambda. `None`: unknown.
    fn is_in_composable(&mut self, _node: u32) -> Option<bool> {
        None
    }
}

/// The resolver of the second pass, as a `Resolver`.
pub(crate) struct SemResolver<'s, 'a> {
    pub sem: &'s mut Sem<'a>,
}

const COMPOSABLE_FQ: &str = "androidx.compose.runtime.Composable";

fn method_of(sig: &crate::sem::Sig) -> Method {
    let kind = match sig.kind {
        SigKind::Fun => MethodKind::Function,
        SigKind::Ctor => MethodKind::Constructor,
        SigKind::Prop => MethodKind::Property,
    };
    let name = if kind == MethodKind::Constructor { sig.owner.rsplit('.').next().unwrap_or(&sig.owner).to_string() } else { sig.name.to_string() };
    Method { name, owner: sig.owner.to_string(), member: sig.member || kind == MethodKind::Constructor, kind }
}

fn lin_names(sem: &mut Sem, fq: &str) -> (Vec<String>, bool) {
    let known = sem.class(fq).is_some();
    let lin = sem.lin(fq);
    let names = lin.items.iter().filter_map(|t| ty::fq_of(t).map(str::to_string)).collect();
    (names, known && lin.complete)
}

fn entry_is_composable(r: &mut SemResolver<'_, '_>, entry: u32) -> Option<bool> {
    match r.annotation(entry) {
        Some(a) => Some(a == COMPOSABLE_FQ),
        None => {
            let raw = r.sem.f.tree.child(entry, K::TypeReference).map(|t| r.sem.f.text_str(t).trim()).unwrap_or("");
            if raw == COMPOSABLE_FQ || (raw == "Composable" && crate::rules::android::has_import(r.sem.f, COMPOSABLE_FQ)) {
                Some(true)
            } else {
                None
            }
        }
    }
}

fn decl_has_composable(r: &mut SemResolver<'_, '_>, decl: u32) -> Option<bool> {
    let entries: Vec<u32> = r.sem.f.annotations(decl).collect();
    let mut unknown = false;
    for e in entries {
        match entry_is_composable(r, e) {
            Some(true) => return Some(true),
            Some(false) => {}
            None => unknown = true,
        }
    }
    if unknown {
        None
    } else {
        Some(false)
    }
}

fn lambda_call_param_step(sem: &mut Sem, call: u32, arg_expr: u32) -> Option<(bool, bool)> {
    let f = sem.f;
    let tree = f.tree;
    if tree.k(call) != K::Call {
        return None;
    }
    let cands = sem.call_cands(call).ok()?;
    if cands.is_empty() {
        return None;
    }
    // Determine whether `arg_expr` is a trailing lambda or a positional/named argument.
    let parent = tree.parent_of(arg_expr)?;
    let (arg_name, arg_pos, is_trailing) = match tree.k(parent) {
        K::LambdaArgument => (None, None, true),
        K::ValueArgument => {
            let list = tree.parent_of(parent)?;
            let name = tree.child(parent, K::ValueArgumentName).and_then(|n| tree.child(n, K::NameRef)).map(|n| f.text_str(n).trim_matches('`'));
            let pos = tree.children(list).filter(|&c| tree.k(c) == K::ValueArgument).position(|c| c == parent);
            (name, pos, false)
        }
        _ => return None,
    };
    let mut out: Option<(bool, bool)> = None;
    for c in &cands {
        let param = if is_trailing {
            c.sig.params.last()?
        } else if let Some(nm) = arg_name {
            c.sig.params.iter().find(|p| &*p.name == nm)?
        } else {
            c.sig.params.get(arg_pos?)?
        };
        let composable = param.flags & param_flags::COMPOSABLE != 0;
        let inline_through = !composable && (c.sig.flags & flag::INLINE != 0) && (param.flags & (param_flags::NOINLINE | param_flags::CROSSINLINE) == 0);
        let step = (inline_through, composable);
        match out {
            None => out = Some(step),
            Some(prev) if prev == step => {}
            Some(_) => return None,
        }
    }
    out
}

impl Resolver for SemResolver<'_, '_> {
    fn callees(&mut self, call: u32) -> Option<Vec<Method>> {
        let callees = crate::rules::lint::types::callees_of(self.sem, call).ok()?;
        Some(callees.iter().map(|c| method_of(&c.sig)).collect())
    }

    fn supertypes(&mut self, class: u32) -> Option<(Vec<String>, bool)> {
        if let Some(fq) = self.sem.class_fq_of_node(class) {
            return Some(lin_names(self.sem, &fq));
        }
        // A local or anonymous class: its own supertypes, as written, and theirs.
        let (direct, mut complete) = self.sem.node_supers(class);
        let mut out = Vec::new();
        for t in direct {
            let Some(fq) = ty::fq_of(&t) else {
                complete = false;
                continue;
            };
            let (names, c) = lin_names(self.sem, fq);
            complete &= c;
            for n in names {
                if !out.contains(&n) {
                    out.push(n);
                }
            }
        }
        Some((out, complete))
    }

    fn supertypes_of(&mut self, fq: &str) -> Option<(Vec<String>, bool)> {
        Some(lin_names(self.sem, fq))
    }

    fn annotation(&mut self, entry: u32) -> Option<String> {
        let f = self.sem.f;
        let tref = f.tree.child(entry, K::TypeReference)?;
        let t = self.sem.type_of_ref(tref);
        ty::fq_of(&t).map(str::to_string)
    }

    fn type_of_expr(&mut self, expr: u32) -> Option<ResolvedType> {
        let ft = self.sem.flow_type(expr);
        if let Some(rt) = resolved_type_from_flow(&ft) {
            return Some(rt);
        }
        resolved_type_from_ty(&self.sem.type_of(expr))
    }

    fn type_of_ref(&mut self, type_ref: u32) -> Option<ResolvedType> {
        let t = self.sem.type_of_ref(type_ref);
        resolved_type_from_ty(&t)
    }

    fn receiver_type(&mut self, call: u32) -> Option<ResolvedType> {
        let f = self.sem.f;
        if let Some(parent) = f.tree.parent_of(call) {
            if matches!(f.tree.k(parent), K::DotQualified | K::SafeQualified) {
                if let Some(recv) = f.tree.first_child(parent) {
                    if recv != call {
                        return self.type_of_expr(recv);
                    }
                }
            }
        }
        let cands = self.sem.call_cands(call).ok()?;
        let mut agreed: Option<ResolvedType> = None;
        for c in &cands {
            let ty = if let Some(r) = &c.recv {
                resolved_type_from_ty(r)?
            } else if c.sig.member && !c.sig.owner.is_empty() {
                ResolvedType { fq: c.sig.owner.to_string(), nullability: Nullability::NotNull, args: Vec::new() }
            } else {
                return None;
            };
            match &agreed {
                None => agreed = Some(ty),
                Some(prev) if *prev == ty => {}
                Some(_) => return None,
            }
        }
        agreed
    }

    fn class_properties(&mut self, fq: &str) -> Option<Vec<ClassProperty>> {
        match self.sem.class(fq)? {
            Cls::Proj(id) => {
                let child_ids: Vec<DeclId> = {
                    let d = self.sem.w.decl(id);
                    d.children
                        .iter()
                        .copied()
                        .map(|ci| (id.0, ci))
                        .filter(|&cid| self.sem.w.decl(cid).kind == DeclKind::Prop)
                        .collect()
                };
                let mut out = Vec::with_capacity(child_ids.len());
                for cid in child_ids {
                    let sig = self.sem.proj_sig(cid);
                    out.push(ClassProperty {
                        name: sig.name.to_string(),
                        ty: resolved_type_from_ty(&sig.ret),
                        is_var: sig.flags & flag::VAR != 0,
                        is_const: sig.flags & flag::CONST != 0,
                        is_ctor_param: sig.flags & flag::CTOR_PROP != 0,
                    });
                }
                Some(out)
            }
            Cls::Lib(lib) => {
                let out = lib
                    .members
                    .iter()
                    .filter(|m| matches!(m.kind, CallableKind::Prop | CallableKind::JavaField))
                    .map(|m| ClassProperty {
                        name: m.name.to_string(),
                        ty: resolved_type_from_ty(&m.ret),
                        is_var: m.flags & callable_flags::VAR != 0,
                        is_const: m.flags & callable_flags::CONST != 0,
                        is_ctor_param: false,
                    })
                    .collect();
                Some(out)
            }
        }
    }

    fn class_annotations(&mut self, fq: &str) -> Option<Vec<String>> {
        match self.sem.class(fq)? {
            Cls::Lib(lib) => {
                if lib.origin == cp::Origin::Builtin {
                    return Some(Vec::new());
                }
                let ca = self.sem.w.cp.class_anns(fq)?;
                Some(ca.anns.iter().map(|a| a.fq.to_string()).collect())
            }
            Cls::Proj(id) => {
                let d_node = self.sem.w.decl(id).node;
                if id.0 == self.sem.fs.file {
                    let entries: Vec<u32> = self.sem.f.annotations(d_node).collect();
                    return entries.into_iter().map(|e| self.annotation(e)).collect();
                }
                let src = &self.sem.w.files[id.0 as usize].src;
                let mut ws = KtWorkspace::default();
                ws.parse(src);
                let other = KtFile::new("", src, &ws.lexed, &ws.tree);
                let texts: Vec<String> = other
                    .annotations(d_node)
                    .filter_map(|e| other.tree.child(e, K::TypeReference).map(|t| other.text_str(t).trim().to_string()))
                    .collect();
                let ctx = self.sem.decl_ctx(id, false);
                texts
                    .into_iter()
                    .map(|t| {
                        let resolved = self.sem.resolve_text(&t, &ctx);
                        ty::fq_of(&resolved).map(str::to_string)
                    })
                    .collect()
            }
        }
    }

    fn is_in_composable(&mut self, node: u32) -> Option<bool> {
        let mut cur = node;
        loop {
            let k = self.sem.f.tree.k(cur);
            match k {
                K::Fun => {
                    if let Some(ans) = decl_has_composable(self, cur) {
                        if ans {
                            return Some(true);
                        }
                        if self.sem.f.name_node(cur).is_some() {
                            return Some(false);
                        }
                    } else if self.sem.f.name_node(cur).is_some() {
                        return None;
                    }
                    // Anonymous function: treat like a lambda argument/initializer.
                }
                K::PropertyAccessor => {
                    if let Some(ans) = decl_has_composable(self, cur) {
                        return Some(ans);
                    }
                    return None;
                }
                K::Lambda => {
                    let mut top = cur;
                    let mut annotated = false;
                    while let Some(p) = self.sem.f.tree.parent_of(top) {
                        if self.sem.f.tree.k(p) == K::Annotated {
                            let entries: Vec<u32> = self.sem.f.tree.children(p).filter(|&c| self.sem.f.tree.k(c) == K::AnnotationEntry).collect();
                            for e in entries {
                                if entry_is_composable(self, e) == Some(true) {
                                    annotated = true;
                                }
                            }
                            top = p;
                        } else {
                            break;
                        }
                    }
                    if annotated {
                        return Some(true);
                    }
                    let Some(parent) = self.sem.f.tree.parent_of(top) else { return Some(false) };
                    match self.sem.f.tree.k(parent) {
                        K::Property | K::ValueParameter => {
                            let is_init = crate::rules::psi::initializer(self.sem.f, parent) == Some(top);
                            if !is_init {
                                return Some(false);
                            }
                            let typed = self.sem.f.tree.child(parent, K::TypeReference).is_some_and(|t| is_composable_type(self.sem.f, t));
                            return Some(typed);
                        }
                        K::LambdaArgument => {
                            let call = self.sem.f.tree.parent_of(parent)?;
                            let (through, composable) = lambda_call_param_step(self.sem, call, top)?;
                            if composable {
                                return Some(true);
                            }
                            if !through {
                                return Some(false);
                            }
                            cur = call;
                            continue;
                        }
                        K::ValueArgument => {
                            let list = self.sem.f.tree.parent_of(parent)?;
                            let call = self.sem.f.tree.parent_of(list)?;
                            let (through, composable) = lambda_call_param_step(self.sem, call, top)?;
                            if composable {
                                return Some(true);
                            }
                            if !through {
                                return Some(false);
                            }
                            cur = call;
                            continue;
                        }
                        _ => return Some(false),
                    }
                }
                K::Class | K::ObjectDeclaration | K::SecondaryConstructor | K::ClassInitializer | K::File => {
                    return Some(false);
                }
                _ => {}
            }
            let Some(p) = self.sem.f.tree.parent_of(cur) else {
                return Some(false);
            };
            cur = p;
        }
    }
}

/// The type queries both contexts offer, over a `Resolver`.
pub(crate) struct Types<'r> {
    pub r: &'r mut dyn Resolver,
}

impl Types<'_> {
    pub fn resolve(&mut self, call: u32) -> Option<Method> {
        let callees = self.r.callees(call)?;
        let first = callees.first()?.clone();
        callees.iter().all(|m| *m == first).then_some(first)
    }

    pub fn resolves_to(&mut self, call: u32, fq: &str) -> Option<bool> {
        let callees = self.r.callees(call)?;
        let hits = callees.iter().filter(|m| m.fq() == fq).count();
        if hits == callees.len() && hits > 0 {
            Some(true)
        } else if hits == 0 && !callees.is_empty() {
            Some(false)
        } else {
            None
        }
    }

    pub fn is_subtype_of(&mut self, class: u32, sup: &str) -> Option<bool> {
        let (names, complete) = self.r.supertypes(class)?;
        decide_subtype(&names, complete, sup)
    }

    pub fn class_is_subtype_of(&mut self, fq: &str, sup: &str) -> Option<bool> {
        let (names, complete) = self.r.supertypes_of(fq)?;
        decide_subtype(&names, complete, sup)
    }

    pub fn annotations(&mut self, f: &KtFile, decl: u32) -> Option<Vec<String>> {
        let entries: Vec<u32> = f.annotations(decl).collect();
        entries.into_iter().map(|e| self.r.annotation(e)).collect()
    }

    pub fn has_annotation(&mut self, f: &KtFile, decl: u32, fq: &str) -> Option<bool> {
        let entries: Vec<u32> = f.annotations(decl).collect();
        let mut unknown = false;
        for e in entries {
            match self.r.annotation(e) {
                Some(a) if a == fq => return Some(true),
                Some(_) => {}
                None => unknown = true,
            }
        }
        if unknown {
            None
        } else {
            Some(false)
        }
    }

    pub fn type_of_expr(&mut self, expr: u32) -> Option<ResolvedType> {
        self.r.type_of_expr(expr)
    }

    pub fn type_of_ref(&mut self, type_ref: u32) -> Option<ResolvedType> {
        self.r.type_of_ref(type_ref)
    }

    pub fn receiver_type(&mut self, call: u32) -> Option<ResolvedType> {
        self.r.receiver_type(call)
    }

    pub fn class_properties(&mut self, fq: &str) -> Option<Vec<ClassProperty>> {
        self.r.class_properties(fq)
    }

    pub fn class_annotations(&mut self, fq: &str) -> Option<Vec<String>> {
        self.r.class_annotations(fq)
    }

    pub fn class_has_annotation(&mut self, fq: &str, ann_fq: &str) -> Option<bool> {
        let anns = self.r.class_annotations(fq)?;
        Some(anns.iter().any(|a| a == ann_fq))
    }

    pub fn is_in_composable(&mut self, node: u32) -> Option<bool> {
        self.r.is_in_composable(node)
    }
}

fn decide_subtype(names: &[String], complete: bool, sup: &str) -> Option<bool> {
    if names.iter().any(|n| n == sup) {
        Some(true)
    } else if complete {
        Some(false)
    } else {
        None
    }
}

/// A rule or check of this module that runs on any `Resolver`: what lets a plugin run it with
/// greenlight answering the type queries across the plugin interface. Not for rules to implement.
#[doc(hidden)]
pub trait Portable: Send + Sync {
    /// The node kinds `run` is called for.
    fn portable_kinds(&self) -> &'static [K];
    fn run(&self, f: &KtFile, n: u32, types: &mut dyn Resolver, out: &mut Sink);
}

/// The qualified name of the class-like node a member is declared in, as a node: the class or
/// object whose body holds `n`.
pub fn enclosing_class(f: &KtFile, n: u32) -> Option<u32> {
    f.tree.ancestor(n, &[K::Class, K::ObjectDeclaration])
}
