//! lint's `PackageManagerDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/PackageManagerDetector.kt`.
//! Issues:
//! - PackageManagerCheckPermission: Using a permission instead of a package name (kotlin-syntactic)
//!
//! lint reports a call of `PackageManager.checkPermission(String, String)` (or an override)
//! whose second argument (in source order) evaluates (UAST's `evaluate()`) to a string starting
//! with `android.permission.`, at that argument. Ported for Kotlin; Java sources are not parsed
//! by greenlight.
//!
//! - The receiver: greenlight decides it where the source says it is an
//!   `android.content.pm.PackageManager`: a declared type or a cast (also through an untyped
//!   property's initializer, or `x.let { it… }`); `c.packageManager` / `c.getPackageManager()`
//!   of a `c` said to be a `Context` (or one of the framework and AndroidX classes below, which
//!   extend it) the same way, or `this`, or a bare `packageManager` / `getPackageManager()`, in
//!   a class that extends one of them directly or in an extension function on one; and the
//!   implicit receiver of `pm.run { }`, `pm.apply { }`, `with(pm) { }`. `PackageManager` has one
//!   `checkPermission`, of two `String`s, so two arguments are that method.
//! - The value, as UAST's `evaluate()` computes it in Kotlin (measured with lint 9.6): the
//!   compiler's constant folding of literals, templates and `+` over constants (`const val`s of
//!   this file and the SDK's `Manifest.permission` constants), and for a simple name alone (or a
//!   template that is just `"$name"`), a `val` of this file (local, member or top-level, without
//!   accessor or delegate) evaluated the same way. Not `var`s, parameters (nor their default
//!   values), `this.name`, or casts.
//!
//! Not decided (lint reports, greenlight does not): receivers whose type only resolution knows (a
//! `Context` subclass other than those listed, an inferred type from a call's return value), and
//! constants declared in other files or in companion objects.

use crate::rules::lint::bidirectional_text::uast_visits;
use crate::rules::lint::hardware_id::{call_args, names_class, receiver, selector_parent};
use crate::rules::lint::set_java_script_enabled::{implicit_is, local_decl, no_receiver_between, this_is, type_source, typed_as};
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static PACKAGE_MANAGER_CHECK_PERMISSION: RuleMeta = RuleMeta {
    id: "PackageManagerCheckPermission",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&PACKAGE_MANAGER_CHECK_PERMISSION];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const PACKAGE_MANAGER: &str = "android.content.pm.PackageManager";

/// Classes that are a `Context` (and so have `getPackageManager()`).
const CONTEXTS: &[&str] = &[
    "android.content.Context",
    "android.content.ContextWrapper",
    "android.view.ContextThemeWrapper",
    "android.app.Activity",
    "android.app.Application",
    "android.app.Service",
    "androidx.activity.ComponentActivity",
    "androidx.core.app.ComponentActivity",
    "androidx.fragment.app.FragmentActivity",
    "androidx.appcompat.app.AppCompatActivity",
];

/// The `Manifest.permission` constants of the SDK whose value does not start with
/// `android.permission.` (every other one does).
const OTHER_PERMISSIONS: &[(&str, &str)] = &[
    ("ADD_VOICEMAIL", "com.android.voicemail.permission.ADD_VOICEMAIL"),
    ("INSTALL_SHORTCUT", "com.android.launcher.permission.INSTALL_SHORTCUT"),
    ("READ_VOICEMAIL", "com.android.voicemail.permission.READ_VOICEMAIL"),
    ("SET_ALARM", "com.android.alarm.permission.SET_ALARM"),
    ("UNINSTALL_SHORTCUT", "com.android.launcher.permission.UNINSTALL_SHORTCUT"),
    ("WRITE_VOICEMAIL", "com.android.voicemail.permission.WRITE_VOICEMAIL"),
];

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
        Some(b"checkPermission")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() {
            return;
        }
        let args = call_args(f, n);
        if args.len() != 2 {
            return;
        }
        let on_package_manager = match receiver(f, n) {
            Some(r) => is_package_manager(f, r, 0),
            None => {
                let callee = f.tree.first_child(n).unwrap();
                local_decl(f, callee, b"checkPermission").is_none()
                    && implicit_is(f, n, &[PACKAGE_MANAGER], b"checkPermission", &|x| is_package_manager(f, x, 0))
            }
        };
        if !on_package_manager {
            return;
        }
        let second = args[1];
        if evaluate(f, second, 0).is_some_and(|v| v.starts_with("android.permission.")) {
            for _ in 0..uast_visits(f, n) {
                out.report(&PACKAGE_MANAGER_CHECK_PERMISSION, second, f.span(second).0, "Argument is supposed to be a package name, not a permission");
            }
        }
    }
}

/// Whether the source says an expression is a `PackageManager`.
fn is_package_manager(f: &KtFile, e: u32, depth: u32) -> bool {
    if depth > 8 {
        return false;
    }
    let e = deparenthesize(f, e);
    if typed_as(f, e, &[PACKAGE_MANAGER]) {
        return true;
    }
    if let Some(init) = type_source(f, e) {
        return is_package_manager(f, init, depth + 1);
    }
    match f.tree.k(e) {
        // `c.packageManager`, `c.getPackageManager()`.
        K::DotQualified | K::SafeQualified => {
            let (Some(r), Some(s)) = (f.tree.first_child(e), f.tree.last_child(e)) else { return false };
            is_getter(f, s) && is_context(f, r, depth + 1)
        }
        K::NameRef | K::Call => {
            let name: &[u8] = if f.tree.k(e) == K::Call { b"getPackageManager" } else { b"packageManager" };
            is_getter(f, e) && local_decl(f, e, name).is_none() && implicit_is(f, e, CONTEXTS, name, &|x| is_context(f, x, depth + 1))
        }
        K::This => this_is(f, e, &[PACKAGE_MANAGER], &|x| is_package_manager(f, x, depth + 1)),
        _ => false,
    }
}

/// Whether the source says an expression is a `Context`.
fn is_context(f: &KtFile, e: u32, depth: u32) -> bool {
    if depth > 8 {
        return false;
    }
    let e = deparenthesize(f, e);
    if typed_as(f, e, CONTEXTS) {
        return true;
    }
    if let Some(init) = type_source(f, e) {
        return is_context(f, init, depth + 1);
    }
    match f.tree.k(e) {
        K::This => this_is(f, e, CONTEXTS, &|x| is_context(f, x, depth + 1)),
        _ => false,
    }
}

/// `packageManager`, or `getPackageManager()` with no arguments.
fn is_getter(f: &KtFile, n: u32) -> bool {
    match f.tree.k(n) {
        K::NameRef => f.text(n) == b"packageManager",
        K::Call => callee_name(f, n) == Some(b"getPackageManager".as_slice()) && call_args(f, n).is_empty() && f.tree.child(n, K::TypeArgumentList).is_none(),
        _ => false,
    }
}

/// UAST's `evaluate()` of a Kotlin expression, for a string: a simple name of a `val` of this
/// file goes to its initializer; anything else is the compiler's constant folding.
fn evaluate(f: &KtFile, e: u32, depth: u32) -> Option<String> {
    if depth > 8 {
        return None;
    }
    let e = deparenthesize(f, e);
    match f.tree.k(e) {
        K::NameRef if selector_parent(f, e).is_none() => {
            if let Some(v) = permission_constant(f, e) {
                return Some(v);
            }
            let d = val_decl(f, e, f.text(e))?;
            if f.has_modifier(d, Soft::Const) {
                return fold(f, initializer(f, d)?, depth + 1);
            }
            evaluate(f, initializer(f, d)?, depth + 1)
        }
        // A template of one `$name` is that name.
        K::StringTemplate if f.tree.children(e).count() == 1 => {
            let c = f.tree.first_child(e)?;
            match f.tree.k(c) {
                K::LongTemplateEntry => evaluate(f, f.tree.first_child(c)?, depth + 1),
                K::ShortTemplateEntry => {
                    let d = val_decl(f, c, template_name(f, c)?)?;
                    if f.has_modifier(d, Soft::Const) {
                        return fold(f, initializer(f, d)?, depth + 1);
                    }
                    evaluate(f, initializer(f, d)?, depth + 1)
                }
                _ => fold(f, e, depth + 1),
            }
        }
        _ => fold(f, e, depth + 1),
    }
}

/// The compiler's constant folding, for strings: literals, escapes, templates and `+` of
/// constants, `const val`s of this file, the SDK's `Manifest.permission` constants.
fn fold(f: &KtFile, e: u32, depth: u32) -> Option<String> {
    if depth > 16 {
        return None;
    }
    let e = deparenthesize(f, e);
    match f.tree.k(e) {
        K::StringTemplate => {
            let mut s = String::new();
            for c in f.tree.children(e) {
                match f.tree.k(c) {
                    K::LiteralStringEntry => s.push_str(std::str::from_utf8(f.text(c)).ok()?),
                    K::EscapeStringEntry => s.push(unescape(f.text(c))?),
                    K::LongTemplateEntry => s.push_str(&fold_any(f, f.tree.first_child(c)?, depth + 1)?),
                    K::ShortTemplateEntry => {
                        let d = val_decl(f, c, template_name(f, c)?)?;
                        if !f.has_modifier(d, Soft::Const) {
                            return None;
                        }
                        s.push_str(&fold(f, initializer(f, d)?, depth + 1)?);
                    }
                    _ => return None,
                }
            }
            Some(s)
        }
        K::Binary if f.op_kind(e) == T::Plus => {
            let mut s = fold(f, f.tree.first_child(e)?, depth + 1)?;
            s.push_str(&fold_any(f, f.tree.last_child(e)?, depth + 1)?);
            Some(s)
        }
        K::NameRef if selector_parent(f, e).is_none() => {
            if let Some(v) = permission_constant(f, e) {
                return Some(v);
            }
            let d = val_decl(f, e, f.text(e))?;
            if !f.has_modifier(d, Soft::Const) {
                return None;
            }
            fold(f, initializer(f, d)?, depth + 1)
        }
        K::DotQualified => permission_constant(f, e),
        _ => None,
    }
}

/// A constant folded to its string form, for a template or the right side of `String + x`:
/// strings, and decimal integers.
fn fold_any(f: &KtFile, e: u32, depth: u32) -> Option<String> {
    let d = deparenthesize(f, e);
    if f.tree.k(d) == K::IntConst {
        let t = f.text(d);
        if t.iter().all(u8::is_ascii_digit) && (t.len() == 1 || t[0] != b'0') {
            return std::str::from_utf8(t).ok()?.parse::<i32>().ok().map(|i| i.to_string());
        }
        return None;
    }
    fold(f, e, depth)
}

/// The value of `Manifest.permission.X` (`android.Manifest.permission.X`, `permission.X`, or
/// `X` imported from there).
fn permission_constant(f: &KtFile, e: u32) -> Option<String> {
    let name = match f.tree.k(e) {
        K::DotQualified => {
            let (r, s) = qualified_parts(f, e)?;
            if f.tree.k(s) != K::NameRef || !names_class(f, r, "android.Manifest.permission") {
                return None;
            }
            f.text_str(s)
        }
        K::NameRef => {
            let full = imported(f, f.text(e))?;
            let rest = full.strip_prefix(b"android.Manifest.permission.")?;
            std::str::from_utf8(rest).ok()?
        }
        _ => return None,
    };
    if !name.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') {
        return None;
    }
    Some(match OTHER_PERMISSIONS.iter().find(|(n, _)| *n == name) {
        Some((_, v)) => (*v).to_string(),
        None => format!("android.permission.{name}"),
    })
}

/// The `val` of this file a simple name at `pos` refers to (local, member or top-level; not
/// `var`, no accessor, no delegate, with an initializer).
fn val_decl(f: &KtFile, pos: u32, name: &[u8]) -> Option<u32> {
    let d = match local_decl(f, pos, name) {
        Some(d) => d,
        None => outer_decl(f, pos, name).filter(|&d| no_receiver_between(f, pos, d))?,
    };
    if f.tree.k(d) != K::Property
        || f.own_token(d, T::Val).is_none()
        || f.tree.child(d, K::PropertyAccessor).is_some()
        || f.tree.child(d, K::PropertyDelegate).is_some()
    {
        return None;
    }
    initializer(f, d)?;
    Some(d)
}

/// The member or top-level property a name that is no local means, as `hardware_id::resolve`
/// finds it (for a `$name` template entry, which has no name node): a member of an enclosing
/// class, or a top-level property; `None` where a supertype or a companion object could declare
/// it.
fn outer_decl(f: &KtFile, pos: u32, name: &[u8]) -> Option<u32> {
    let mut p = f.tree.parent_of(pos);
    while let Some(a) = p {
        match f.tree.k(a) {
            K::Fun if crate::rules::lint::hardware_id::is_extension(f, a) => return None,
            K::ClassBody => {
                let class = f.tree.parent_of(a)?;
                if let Some(m) = f.tree.children(a).find(|&m| f.tree.k(m) == K::Property && f.name(m) == Some(name)) {
                    return Some(m);
                }
                if f.tree.child(class, K::SuperTypeList).is_some()
                    || f.tree.children(a).any(|m| f.tree.k(m) == K::ObjectDeclaration)
                    || f.tree.child(class, K::PrimaryConstructor).is_some_and(|c| f.tree.descendants(c).any(|d| f.tree.k(d) == K::ValueParameter && f.name(d) == Some(name)))
                    || (f.tree.k(class) == K::Class && f.has_modifier(class, Soft::Enum))
                {
                    return None;
                }
            }
            K::File => return f.tree.children(a).find(|&d| f.tree.k(d) == K::Property && f.name(d) == Some(name)),
            _ => {}
        }
        p = f.tree.parent_of(a);
    }
    None
}

/// The name of a `$name` template entry, if the Kotlin lexer reads all of it as the name.
fn template_name<'a>(f: &KtFile<'a>, entry: u32) -> Option<&'a [u8]> {
    let name = &f.text(entry)[1..];
    let ok = !name.is_empty() && name.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'_') && !name[0].is_ascii_digit();
    ok.then_some(name)
}

/// A string escape's character.
fn unescape(t: &[u8]) -> Option<char> {
    match t {
        b"\\t" => Some('\t'),
        b"\\b" => Some('\u{8}'),
        b"\\n" => Some('\n'),
        b"\\r" => Some('\r'),
        b"\\'" => Some('\''),
        b"\\\"" => Some('"'),
        b"\\\\" => Some('\\'),
        b"\\$" => Some('$'),
        _ if t.len() == 6 && t[0] == b'\\' && t[1] == b'u' => char::from_u32(u32::from_str_radix(std::str::from_utf8(&t[2..]).ok()?, 16).ok()?),
        _ => None,
    }
}
