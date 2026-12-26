//! lint's `PowerManagerDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/PowerManagerDetector.java`.
//! Issues:
//! - InvalidWakeLockTag: Invalid Wake Lock Tag (kotlin-syntactic)
//!
//! lint takes calls of `newWakeLock` that resolve to `android.os.PowerManager`'s, evaluates the
//! second argument to a string constant, and reports an empty tag, a reserved one (`*…*`), or one
//! without a `:`, at the call including its receiver (`pm.newWakeLock(…)` from `pm`).
//!
//! The receiver is a `PowerManager` for greenlight when the source says so: a name whose declared
//! type is `PowerManager` (see `wrong_call::declared_type`), an `as PowerManager` cast, or
//! `getSystemService(PowerManager::class.java)`; also behind `?.`, `!!` and parentheses.
//!
//! lint's `ConstantEvaluator` goes far (it follows non-const `val`s, member and constructor
//! properties, parameters' default values, the last assignment of a local `var`, `plus`,
//! `toString()`, `trimMargin()`, constant `if` conditions, inherited members, other files…).
//! greenlight evaluates a subset exactly and leaves the rest unevaluated (no finding, a known gap):
//!
//! - string literals, raw or not, with their escapes;
//! - templates and `+` whose parts all evaluate to strings (a template that is a single `$x` or
//!   `${…}` is the value itself, so `"$n"` of an `Int` is not a string, as for lint);
//! - parentheses;
//! - a name resolved in this file (as `non_constant_resource_id` does: locals before the use,
//!   parameters, enclosing classes and companions, top-level) to a `val` without a getter body, a
//!   local `val`, or a function or constructor parameter's default value (a constructor `var`
//!   property too, measured). Other `var`s are not evaluated by greenlight (lint follows a local
//!   one's assignments, and gives up on member and top-level ones). A class with supertypes
//!   could inherit a member of that name, so a name not declared in it is not followed past it.
//!
//! Java sources are not parsed by greenlight; this port is for Kotlin.

use crate::rules::lint::wrong_call::{cast_type, declared_type, is_type};
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static INVALID_WAKE_LOCK_TAG: RuleMeta = RuleMeta {
    id: "InvalidWakeLockTag",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&INVALID_WAKE_LOCK_TAG];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const POWER_MANAGER: &str = "android.os.PowerManager";

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn call_name(&self) -> Option<&'static [u8]> {
        Some(b"newWakeLock")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() {
            return;
        }
        let Some(second) = value_args(f, n).nth(1) else { return };
        let Some(p) = f.tree.parent_of(n) else { return };
        if !matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) {
            return;
        }
        let Some((r, s)) = qualified_parts(f, p) else { return };
        if s != n || !is_power_manager(f, r) {
            return;
        }
        let Some(e) = arg_expression(f, second) else { return };
        let Some(value) = eval(f, e, 0) else { return };
        let Some(msg) = error_for_tag(&value) else { return };
        out.report(&INVALID_WAKE_LOCK_TAG, n, f.span(p).0, msg);
    }
}

fn error_for_tag(tag: &str) -> Option<String> {
    if tag.is_empty() {
        return Some("Tag name should not be empty to make wake lock problems easier to debug".into());
    }
    // Java's length() counts UTF-16 units; `*` is ASCII, so a tag of one `*` and nothing else is
    // the only short one that matters.
    let units: usize = tag.chars().map(char::len_utf16).sum();
    if units >= 2 && tag.starts_with('*') && tag[1..].contains('*') {
        return Some(format!("`{tag}` is a reserved platform tag name and cannot be used"));
    }
    if !tag.contains(':') {
        return Some(format!(
            "Tag name should use a unique prefix followed by a colon (found {tag}). For instance `myapp:mywakelocktag`. This will help with debugging"
        ));
    }
    None
}

fn is_power_manager(f: &KtFile, e: u32) -> bool {
    let mut e = deparenthesize(f, e);
    while f.tree.k(e) == K::Postfix && f.op_kind(e) == T::ExclExcl {
        let Some(c) = f.tree.first_child(e) else { return false };
        e = deparenthesize(f, c);
    }
    match f.tree.k(e) {
        K::NameRef => declared_type(f, e).is_some_and(|t| is_type(f, t, POWER_MANAGER)),
        K::BinaryWithType => cast_type(f, e).is_some_and(|t| is_type(f, t, POWER_MANAGER)),
        K::Call => system_service(f, e),
        K::DotQualified | K::SafeQualified => qualified_parts(f, e).is_some_and(|(_, s)| f.tree.k(s) == K::Call && system_service(f, s)),
        _ => false,
    }
}

/// `getSystemService(PowerManager::class.java)`: `Context.getSystemService(Class<T>)` returns T.
fn system_service(f: &KtFile, call: u32) -> bool {
    if callee_name(f, call) != Some(b"getSystemService") {
        return false;
    }
    let mut args = value_args(f, call);
    let (Some(a), None) = (args.next(), args.next()) else { return false };
    let Some(e) = arg_expression(f, a) else { return false };
    // PowerManager::class.java
    if f.tree.k(e) != K::DotQualified {
        return false;
    }
    let Some((lit, java)) = qualified_parts(f, e) else { return false };
    if f.tree.k(java) != K::NameRef || f.text(java) != b"java" || f.tree.k(lit) != K::ClassLiteral {
        return false;
    }
    match f.tree.first_child(lit) {
        Some(c) if f.tree.k(c) == K::NameRef => f.text(c) == b"PowerManager" && refers_to(f, b"PowerManager", POWER_MANAGER),
        Some(c) => f.text(c) == POWER_MANAGER.as_bytes(),
        None => false,
    }
}

/// The string an expression evaluates to, for the subset greenlight evaluates exactly.
fn eval(f: &KtFile, e: u32, depth: u32) -> Option<String> {
    if depth > 16 {
        return None;
    }
    match f.tree.k(e) {
        K::StringTemplate => {
            let entries: Vec<u32> = f.tree.children(e).collect();
            // A template that is one `$x` / `${…}` is the value itself.
            if let [one] = entries.as_slice() {
                if matches!(f.tree.k(*one), K::ShortTemplateEntry | K::LongTemplateEntry) {
                    return entry(f, *one, depth);
                }
            }
            let mut s = String::new();
            for en in entries {
                s.push_str(&entry(f, en, depth)?);
            }
            Some(s)
        }
        K::Parenthesized => eval(f, f.tree.last_child(e)?, depth + 1),
        K::Binary if f.op_kind(e) == T::Plus => {
            let mut kids = f.tree.children(e).filter(|&c| f.tree.k(c) != K::OperationRef);
            let (l, r) = (kids.next()?, kids.next()?);
            let mut s = eval(f, l, depth + 1)?;
            s.push_str(&eval(f, r, depth + 1)?);
            Some(s)
        }
        K::NameRef => eval(f, resolve_value(f, e, f.text(e))?, depth + 1),
        _ => None,
    }
}

fn entry(f: &KtFile, en: u32, depth: u32) -> Option<String> {
    match f.tree.k(en) {
        K::LiteralStringEntry => Some(String::from_utf8_lossy(f.text(en)).into_owned()),
        K::EscapeStringEntry => unescape(f.text(en)),
        K::ShortTemplateEntry => {
            // `$name`: greenlight's entry has no NameRef child; resolve the name it holds.
            let name = f.text(en).strip_prefix(b"$")?;
            if name == b"this" {
                return None;
            }
            eval(f, resolve_value(f, en, name)?, depth + 1)
        }
        K::LongTemplateEntry => eval(f, f.tree.first_child(en)?, depth + 1),
        _ => None,
    }
}

fn unescape(t: &[u8]) -> Option<String> {
    match t {
        b"\\t" => Some("\t".into()),
        b"\\b" => Some("\u{8}".into()),
        b"\\n" => Some("\n".into()),
        b"\\r" => Some("\r".into()),
        b"\\'" => Some("'".into()),
        b"\\\"" => Some("\"".into()),
        b"\\\\" => Some("\\".into()),
        b"\\$" => Some("$".into()),
        [b'\\', b'u', hex @ ..] if hex.len() == 4 => {
            let v = u32::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?;
            char::from_u32(v).map(String::from)
        }
        _ => None,
    }
}

/// The expression a simple name's value comes from, when greenlight can tell it within the file:
/// the initializer of a `val` (local, member, top-level; not one with a getter body), or a
/// parameter's default value.
pub(crate) fn resolve_value(f: &KtFile, use_: u32, name: &[u8]) -> Option<u32> {
    let mut child = use_;
    let mut cur = f.tree.parent_of(use_);
    while let Some(a) = cur {
        match f.tree.k(a) {
            K::Block => {
                let mut found = None;
                for s in f.tree.children(a) {
                    if s >= child {
                        break;
                    }
                    match f.tree.k(s) {
                        K::Property if f.name(s) == Some(name) => found = Some(Some(s)),
                        K::DestructuringDeclaration => {
                            if f.tree.children(s).any(|d| f.tree.k(d) == K::DestructuringEntry && f.name(d) == Some(name)) {
                                found = Some(None);
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(p) = found {
                    return p.and_then(|p| val_initializer(f, p));
                }
            }
            K::FunctionLiteral => {
                match f.tree.child(a, K::ValueParameterList) {
                    None if name == b"it" => return None,
                    None => {}
                    Some(l) => {
                        if f.tree.descendants(l).any(|d| matches!(f.tree.k(d), K::ValueParameter | K::DestructuringEntry) && f.name(d) == Some(name)) {
                            return None;
                        }
                    }
                }
            }
            K::Fun | K::SecondaryConstructor if f.tree.k(child) != K::ModifierList => {
                if let Some(p) = value_params(f, a).find(|&p| f.name(p) == Some(name)) {
                    return default_value(f, p);
                }
            }
            K::For | K::Catch => {
                let params = f.tree.children(a).chain(f.tree.child(a, K::ValueParameterList).into_iter().flat_map(|l| f.tree.children(l)));
                for p in params {
                    if f.tree.k(p) == K::ValueParameter
                        && (f.name(p) == Some(name) || f.tree.descendants(p).any(|d| f.tree.k(d) == K::DestructuringEntry && f.name(d) == Some(name)))
                    {
                        return None;
                    }
                }
            }
            K::Class | K::ObjectDeclaration if f.tree.k(child) != K::ModifierList => {
                if let Some(ctor) = f.tree.child(a, K::PrimaryConstructor) {
                    if let Some(p) = value_params(f, ctor).find(|&p| f.name(p) == Some(name)) {
                        // Even a `var` constructor property (measured).
                        return default_value(f, p);
                    }
                }
                if let Some(body) = f.tree.child(a, K::ClassBody) {
                    if let Some(p) = f.tree.children(body).find(|&c| f.tree.k(c) == K::Property && f.name(c) == Some(name)) {
                        return val_initializer(f, p);
                    }
                    for c in f.tree.children(body) {
                        if f.tree.k(c) == K::ObjectDeclaration && is_companion(f, c) {
                            if let Some(b) = f.tree.child(c, K::ClassBody) {
                                if let Some(p) = f.tree.children(b).find(|&m| f.tree.k(m) == K::Property && f.name(m) == Some(name)) {
                                    return val_initializer(f, p);
                                }
                            }
                        }
                    }
                }
                if f.tree.child(a, K::SuperTypeList).is_some() {
                    return None;
                }
            }
            K::File => {
                if imported(f, name).is_some() {
                    return None;
                }
                let p = f.tree.children(a).find(|&c| f.tree.k(c) == K::Property && f.name(c) == Some(name))?;
                return val_initializer(f, p);
            }
            _ => {}
        }
        child = a;
        cur = f.tree.parent_of(a);
    }
    None
}

fn default_value(f: &KtFile, p: u32) -> Option<u32> {
    let eq = f.own_token(p, T::Eq)?;
    f.tree.children(p).find(|&c| f.tree.tok_start[c as usize] > eq && is_expression(f.tree.k(c)))
}

/// A `val`'s initializer, unless it has a getter with a body (then lint reads the getter).
fn val_initializer(f: &KtFile, p: u32) -> Option<u32> {
    if f.own_token(p, T::Val).is_none() {
        return None;
    }
    let getter_body = f.tree.children(p).any(|a| {
        if f.tree.k(a) != K::PropertyAccessor {
            return false;
        }
        let kw = match f.tree.child(a, K::ModifierList) {
            Some(list) => f.tree.tok_end[list as usize],
            None => f.tree.tok_start[a as usize],
        };
        f.tok(kw).soft() == Soft::Get && (f.own_token(a, T::Eq).is_some() || f.tree.child(a, K::Block).is_some())
    });
    if getter_body {
        return None;
    }
    initializer(f, p)
}
