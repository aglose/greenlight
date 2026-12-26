//! lint's `CipherGetInstanceDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/CipherGetInstanceDetector.kt`.
//! Issues:
//! - DeprecatedProvider: Using BC Provider (kotlin-syntactic)
//! - GetInstance: Cipher.getInstance with ECB (kotlin-syntactic)
//!
//! lint visits calls to `getInstance` that resolve to a member of `javax.crypto.Cipher` (the
//! static factory: `getInstance(String)`, `(String, String)`, `(String, Provider)`), evaluates the
//! arguments with its `ConstantEvaluator`, and reports:
//!
//! - **GetInstance** at the first argument when it is `"AES"`, `"DES"` or `"DESede"` (no mode, no
//!   padding), or when it has the mode `/ECB/` (or ends in `/ECB`) and does not start with
//!   `RSA/`. The ECB message carries the value (`(was "…")`) when the argument is not a
//!   `ULiteralExpression`: a Kotlin string is never one (UAST makes it a polyadic injection host),
//!   so in Kotlin it always does.
//! - **DeprecatedProvider** at the second argument when it is `"BC"`, or when it is a qualified
//!   call `….getProvider("BC")` (reported at the whole qualified expression), unless the call is
//!   inside a version check that rules out API 28 (`if (SDK_INT < 28)`). The message depends on
//!   the project's `targetSdkVersion` (lint fills it in `filterIncident`), so this issue is
//!   decided in `finish`.
//!
//! Here, by the file's imports: the receiver is `Cipher` referring to `javax.crypto.Cipher` (an
//! alias of it included), or the qualified name itself. Kotlin cannot reach a Java static through
//! an instance, so that is every way to call the member, except a statically imported bare
//! `getInstance(…)`, which a member of an enclosing class could shadow: not reported (gap).
//!
//! Constants: greenlight evaluates string literals (escapes and nested `${"…"}` included),
//! parentheses and `+` between strings. lint's evaluator also follows constants, local variables
//! and calls such as `toString()`; such arguments are not reported here (gap, never a wrong
//! finding).
//!
//! Version checks: lint asks `getOuterVersionCheckConstraint` (enclosing `if`/`when` branches,
//! `&&`/`||` operands, lambdas passed to functions that run them under a check, and functions
//! annotated `@ChecksSdkIntAtLeast`). Deciding that takes resolved calls; greenlight reports a `BC`
//! provider only where no such construct encloses the call up to its function or property (gap
//! elsewhere).
//!
//! `targetSdkVersion`: what a build script sets in `defaultConfig` with a number, else a
//! manifest's `<uses-sdk>`, else lint's fallback, the `minSdkVersion`; the highest stated across
//! the tree stands for lint's main project. In a Gradle build where greenlight can read no target (a
//! version catalog, a convention plugin), it takes 28 or more, as every build that can be
//! published is.
//!
//! Java sources are not read.

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static DEPRECATED_PROVIDER: RuleMeta = RuleMeta {
    id: "DeprecatedProvider",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static GET_INSTANCE: RuleMeta = RuleMeta {
    id: "GetInstance",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&DEPRECATED_PROVIDER, &GET_INSTANCE];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// A `BC` provider passed to `Cipher.getInstance`, at the argument.
const BC: u16 = 1;
/// A manifest's `<uses-sdk android:targetSdkVersion>`: `n` is the value.
const MANIFEST_TARGET: u16 = 2;
/// A build script's `targetSdk` in `defaultConfig`: `n`.
const GRADLE_TARGET: u16 = 3;

/// Android P.
const P: u64 = 28;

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
        Some(b"getInstance")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() {
            return;
        }
        let Some(q) = f.tree.parent_of(n) else { return };
        if f.tree.k(q) != K::DotQualified && f.tree.k(q) != K::SafeQualified {
            return;
        }
        let Some((receiver, selector)) = qualified_parts(f, q) else { return };
        if selector != n {
            return;
        }
        let is_cipher = match f.tree.k(receiver) {
            K::NameRef => refers_to(f, f.text(receiver), "javax.crypto.Cipher"),
            K::DotQualified => f.text(receiver) == b"javax.crypto.Cipher",
            _ => false,
        };
        if !is_cipher || f.tree.child(n, K::LambdaArgument).is_some() {
            return;
        }
        let mut args = value_args(f, n);
        let first = args.next().and_then(|a| arg_expression(f, a));
        let second = args.next().and_then(|a| arg_expression(f, a));
        if args.next().is_some() {
            return;
        }
        let Some(first) = first else { return };
        if let Some(t) = const_string(f, first) {
            let off = f.span(first).0;
            if matches!(t.as_str(), "AES" | "DES" | "DESede") {
                out.report(&GET_INSTANCE, n, off, "`Cipher.getInstance` should not be called without setting the encryption mode and padding");
            } else if (t.contains("/ECB/") || t.ends_with("/ECB")) && !t.starts_with("RSA/") {
                out.report(&GET_INSTANCE, n, off, format!("ECB encryption mode should not be used (was \"{t}\")"));
            }
        }
        let Some(second) = second else { return };
        let bc = match const_string(f, second) {
            Some(p) => p == "BC",
            // `….getProvider("BC")`: lint resolves the selector and asks only its name.
            None => matches!(f.tree.k(second), K::DotQualified | K::SafeQualified)
                && qualified_parts(f, second).is_some_and(|(_, s)| {
                    f.tree.k(s) == K::Call && callee_name(f, s) == Some(b"getProvider") && f.tree.child(s, K::LambdaArgument).is_none() && {
                        let mut a = value_args(f, s);
                        match (a.next(), a.next()) {
                            (Some(only), None) => arg_expression(f, only).and_then(|e| const_string(f, e)).is_some_and(|p| p == "BC"),
                            _ => false,
                        }
                    }
                }),
        };
        if bc && !may_be_version_checked(f, n) {
            out.fact(BC, n, f.span(second).0, b"", b"", b"", 0);
        }
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Manifest]
    }

    fn elements(&self) -> &'static [&'static str] {
        &["uses-sdk"]
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        if let Some(t) = f.android_str(e, b"targetSdkVersion").and_then(|v| std::str::from_utf8(v).ok()).and_then(|v| v.trim().parse::<u64>().ok()) {
            out.fact(MANIFEST_TARGET, e, f.elem(e).start, b"", b"", b"", t);
        }
    }

    fn gradle_kinds(&self) -> &'static [K] {
        &[K::Binary, K::Call]
    }

    fn gradle_node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        // `targetSdk = 35`, `targetSdkVersion(35)`, `targetSdk(35)`, in `defaultConfig { }`.
        let value = if f.tree.k(n) == K::Binary {
            if f.op_kind(n) != T::Eq {
                return;
            }
            let (Some(target), Some(value)) = (f.tree.first_child(n), f.tree.last_child(n)) else { return };
            if f.tree.k(target) != K::NameRef || f.text(target) != b"targetSdk" {
                return;
            }
            value
        } else {
            if !matches!(callee_name(f, n), Some(b"targetSdkVersion") | Some(b"targetSdk")) {
                return;
            }
            let mut args = value_args(f, n);
            let (Some(arg), None) = (args.next(), args.next()) else { return };
            let Some(value) = arg_expression(f, arg) else { return };
            value
        };
        if f.tree.k(value) != K::IntConst {
            return;
        }
        let Some(level) = f.text_str(value).parse::<u64>().ok() else { return };
        let mut p = f.tree.parent_of(n);
        while let Some(a) = p {
            if f.tree.k(a) == K::Call && callee_name(f, a) == Some(b"defaultConfig") {
                out.fact(GRADLE_TARGET, n, f.span(n).0, b"", b"", b"", level);
                return;
            }
            p = f.tree.parent_of(a);
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let found = p.own(BC);
        if found.is_empty() {
            return;
        }
        let stated = p.own(GRADLE_TARGET).iter().chain(p.own(MANIFEST_TARGET).iter()).map(|t| t.n).max();
        let target = match stated {
            Some(t) => t,
            None if !p.modules.is_empty() => P,
            None => p.min_sdk as u64,
        };
        let prefix = if target >= P {
            "The `BC` provider is deprecated and as of Android P this method will throw a `NoSuchAlgorithmException`."
        } else {
            "The `BC` provider is deprecated and when `targetSdkVersion` is moved to `P` this method will throw a `NoSuchAlgorithmException`."
        };
        for c in found {
            out.report(&DEPRECATED_PROVIDER, c, format!("{prefix} To fix this you should stop specifying a provider and use the default implementation"));
        }
    }
}

/// The value of a string constant made of literals, `${…}` of such, parentheses and `+`; `None`
/// for anything else (which lint may still evaluate).
fn const_string(f: &KtFile, n: u32) -> Option<String> {
    let mut s = String::new();
    append_const(f, n, &mut s)?;
    Some(s)
}

fn append_const(f: &KtFile, n: u32, s: &mut String) -> Option<()> {
    match f.tree.k(n) {
        K::Parenthesized => append_const(f, f.tree.last_child(n)?, s),
        K::Binary if f.op_kind(n) == T::Plus => {
            let l = f.tree.first_child(n)?;
            let r = f.tree.last_child(n)?;
            append_const(f, l, s)?;
            append_const(f, r, s)
        }
        K::StringTemplate => {
            for e in f.tree.children(n) {
                match f.tree.k(e) {
                    K::LiteralStringEntry => s.push_str(std::str::from_utf8(f.text(e)).ok()?),
                    K::EscapeStringEntry => s.push(unescape(f.text(e))?),
                    K::LongTemplateEntry => {
                        let inner = f.tree.first_child(e)?;
                        if f.tree.k(inner) != K::StringTemplate {
                            return None;
                        }
                        append_const(f, inner, s)?;
                    }
                    _ => return None,
                }
            }
            Some(())
        }
        _ => None,
    }
}

/// A Kotlin escape sequence's character.
fn unescape(e: &[u8]) -> Option<char> {
    Some(match e {
        b"\\t" => '\t',
        b"\\b" => '\u{8}',
        b"\\n" => '\n',
        b"\\r" => '\r',
        b"\\'" => '\'',
        b"\\\"" => '"',
        b"\\\\" => '\\',
        b"\\$" => '$',
        [b'\\', b'u', hex @ ..] if hex.len() == 4 => char::from_u32(u32::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?)?,
        _ => return None,
    })
}

/// Whether lint's `getWithinVersionCheckConditional` could find a constraint for the call: some
/// construct it looks at encloses the call before the enclosing method or field (`UMethod` /
/// `UField`, unless that is a member of an anonymous class, which lint walks out of).
fn may_be_version_checked(f: &KtFile, call: u32) -> bool {
    let mut prev = call;
    let mut cur = f.tree.parent_of(call);
    while let Some(c) = cur {
        match f.tree.k(c) {
            K::File => return false,
            // A branch of an `if`, not its condition.
            K::If => {
                if f.tree.k(prev) != K::Condition {
                    return true;
                }
            }
            K::When | K::WhenEntry => return true,
            // A lambda or object passed to a call: lint resolves the call and may find the
            // argument run under a check (or `@ChecksSdkIntAtLeast(lambda = …)`).
            K::Lambda | K::ObjectLiteral if is_argument(f, c) => return true,
            K::Binary if matches!(f.op_kind(c), T::AndAnd | T::OrOr) => return true,
            // An anonymous function is a lambda to lint (and may be an argument); a local named
            // one is a lambda too, but held by its declaration, which lint walks through.
            K::Fun if !is_member(f, c) && f.name_node(c).is_none() => return true,
            // A `UMethod` or `UField`; an `init` block (`UClassInitializer`) is neither, and lint
            // walks on through its class.
            K::Fun | K::Property if is_member(f, c) && !in_anonymous_class(f, c) => return false,
            K::SecondaryConstructor | K::EnumEntry | K::PrimaryConstructor if !in_anonymous_class(f, c) => return false,
            _ => {}
        }
        prev = c;
        cur = f.tree.parent_of(c);
    }
    false
}

/// Whether an expression is a call's argument (through parentheses, labels and annotations).
fn is_argument(f: &KtFile, mut n: u32) -> bool {
    while let Some(p) = f.tree.parent_of(n) {
        match f.tree.k(p) {
            K::Parenthesized | K::Labeled | K::Annotated => n = p,
            K::ValueArgument | K::LambdaArgument => return true,
            _ => return false,
        }
    }
    false
}

/// A declaration of a file or a class body (not local).
fn is_member(f: &KtFile, decl: u32) -> bool {
    matches!(f.tree.parent_of(decl).map(|p| f.tree.k(p)), Some(K::File) | Some(K::ClassBody))
}

/// Whether a member belongs to an object literal or an enum entry's body (an anonymous class).
fn in_anonymous_class(f: &KtFile, decl: u32) -> bool {
    let mut p = f.tree.parent_of(decl);
    while let Some(c) = p {
        match f.tree.k(c) {
            K::ClassBody | K::PrimaryConstructor => {}
            K::ObjectDeclaration => return f.tree.parent_of(c).is_some_and(|o| f.tree.k(o) == K::ObjectLiteral),
            K::EnumEntry => return true,
            _ => return false,
        }
        p = f.tree.parent_of(c);
    }
    false
}
