//! lint's `WebViewClientDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/WebViewClientDetector.kt`.
//! Issues:
//! - WebViewClientOnReceivedSslError: Proceeds with the HTTPS connection despite SSL errors (kotlin-syntactic)
//!
//! Ported for Kotlin (greenlight does not parse Java). lint visits every class (anonymous ones
//! included) that extends `android.webkit.WebViewClient`, and in each of its non-abstract methods
//! named `onReceivedSslError` (any parameters) walks the whole body, nested lambdas, local
//! functions and classes included, reporting every method call `proceed` whose receiver's type is
//! exactly `android.webkit.SslErrorHandler`, at the call with its receiver.
//!
//! What greenlight decides from source:
//! - the class extends `WebViewClient`: a supertype written as that class (by import or in
//!   full), or a class declared in this file that does, at any depth;
//! - the receiver's type: a cast, or a name whose declaration (parameter, property, local
//!   variable) declares `SslErrorHandler`, or `x!!` / `x?.` of one.
//!
//! Not decided (lint reports, greenlight does not): a superclass declared in another file, a receiver
//! whose type is inferred (`handler.let { it.proceed() }`, `val h = handler`).

use crate::rules::lint::bidirectional_text::uast_visits;
use crate::rules::lint::hardware_id::{call_start, receiver, receiver_has_type, type_name};
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static WEB_VIEW_CLIENT_ON_RECEIVED_SSL_ERROR: RuleMeta = RuleMeta {
    id: "WebViewClientOnReceivedSslError",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&WEB_VIEW_CLIENT_ON_RECEIVED_SSL_ERROR];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const WEB_VIEW_CLIENT: &str = "android.webkit.WebViewClient";
const SSL_ERROR_HANDLER: &str = "android.webkit.SslErrorHandler";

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
        Some(b"proceed")
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if callee_name(f, n) != self.call_name() {
            return;
        }
        let Some(recv) = receiver(f, n) else { return };
        if !receiver_has_type(f, recv, SSL_ERROR_HANDLER) {
            return;
        }
        // Each enclosing `onReceivedSslError` of a `WebViewClient` walks this call once.
        let mut times = 0;
        let mut p = f.tree.parent_of(n);
        while let Some(a) = p {
            if f.tree.k(a) == K::Fun && f.name(a) == Some(b"onReceivedSslError") && has_body(f, a) {
                if let Some(class) = f.tree.parent_of(a).filter(|&b| f.tree.k(b) == K::ClassBody).and_then(|b| f.tree.parent_of(b)) {
                    if extends_any(f, class, &[WEB_VIEW_CLIENT]) {
                        times += 1;
                    }
                }
            }
            p = f.tree.parent_of(a);
        }
        if times == 0 {
            return;
        }
        let msg = "Permitting connections with SSL-related errors could allow eavesdroppers to intercept data sent by your app, which impacts the privacy of your users. Consider canceling the connections by invoking `SslErrorHandler#cancel()`.";
        let at = call_start(f, n);
        for _ in 0..times * uast_visits(f, n) {
            out.report(&WEB_VIEW_CLIENT_ON_RECEIVED_SSL_ERROR, n, at, msg);
        }
    }
}

fn has_body(f: &KtFile, fun: u32) -> bool {
    body_block(f, fun).is_some() || body_expression(f, fun).is_some()
}

/// Whether a class or object (`K::Class`, `K::ObjectDeclaration`) extends one of the classes
/// `fqs`, as the source says: a supertype that names one (by import or in full, `Outer.Inner`
/// with `Outer` imported), or a class declared at the top level of this file, or beside this
/// class, that does, at any depth. `false` where the chain leaves the file.
pub(super) fn extends_any(f: &KtFile, class: u32, fqs: &[&str]) -> bool {
    extends_rec(f, class, fqs, 0)
}

fn extends_rec(f: &KtFile, class: u32, fqs: &[&str], depth: u32) -> bool {
    if depth > 16 {
        return false;
    }
    let Some(list) = f.tree.child(class, K::SuperTypeList) else { return false };
    for entry in f.tree.children(list) {
        let Some(t) = f.tree.child(entry, K::TypeReference) else { continue };
        if fqs.iter().any(|fq| type_names(f, t, fq)) {
            return true;
        }
        // A class of this file.
        let Some((name, true)) = type_name(f, t) else { continue };
        if imported(f, name).is_some() {
            continue;
        }
        let container = f.tree.parent_of(class);
        let local = f.tree.children(0).chain(container.filter(|&c| c != 0).into_iter().flat_map(|c| f.tree.children(c)));
        for c in local {
            if c != class && f.tree.k(c) == K::Class && f.name(c) == Some(name) && extends_rec(f, c, fqs, depth + 1) {
                return true;
            }
        }
    }
    false
}

/// Whether a type reference names the class `fq` (a nested class `a.b.Outer.Inner` also as
/// `Outer.Inner` with `Outer` imported). Nullable or not, without type arguments.
pub(super) fn type_names(f: &KtFile, t: u32, fq: &str) -> bool {
    let Some((text, simple)) = type_name(f, t) else { return false };
    if simple {
        return refers_to(f, text, fq);
    }
    names_nested(f, text, fq)
}

/// Whether a dotted name (`Outer.Inner`, `a.b.C`) written in this file names the class `fq`.
fn names_nested(f: &KtFile, text: &[u8], fq: &str) -> bool {
    if text == fq.as_bytes() {
        return true;
    }
    let (Some(ti), Some(fi)) = (text.iter().rposition(|&b| b == b'.'), fq.rfind('.')) else { return false };
    if text[ti + 1..] != *fq[fi + 1..].as_bytes() {
        return false;
    }
    let (head, outer) = (&text[..ti], &fq[..fi]);
    // The outer part must be a class (upper case by convention), not the package.
    if !outer.rsplit('.').next().is_some_and(|s| s.starts_with(|c: char| c.is_ascii_uppercase())) {
        return false;
    }
    if head.contains(&b'.') {
        names_nested(f, head, outer)
    } else {
        refers_to(f, head, outer)
    }
}
