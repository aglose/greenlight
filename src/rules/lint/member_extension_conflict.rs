//! lint's `MemberExtensionConflictDetector` (lint 9.6, `lint-checks:32.6.0-alpha02`).
//!
//! Source: https://android.googlesource.com/platform/tools/base/+/refs/heads/main/lint/libs/lint-checks/src/main/java/com/android/tools/lint/checks/MemberExtensionConflictDetector.kt
//! Issues:
//! - MemberExtensionConflict: Conflict applicable candidates of member and extension
//!   (kotlin-semantic, off by default)
//!
//! lint asks the K2 resolver for every applicable candidate of a call or a name. When one member
//! is the best candidate and an extension applies too (one outside `kotlin.*`, or one of
//! `kotlin.*` that a non-star import names), it reports the call: the member wins, and an
//! extension written for the call may never have run. Any extension in scope counts (the same
//! package, a star import, an explicit import), whatever the message says about imports.
//!
//! What greenlight decides (`Sem::member_ext_conflict`) is a call with an explicit receiver,
//! `r.f(…)`, `r?.f(…)`, `Obj.f(…)` (an object or a companion), where both sides certainly apply:
//! a member function of the receiver's class takes the arguments as written, and every other
//! member overload that may take them is less specific; a non-generic extension takes them too,
//! and the extensions that may apply at the first scope level that has one (explicit import,
//! the file's package, star import, default import) are of one package. The class named is the
//! nearest one from the receiver's class up that declares or overrides the member: the class
//! itself where it delegates it (`: I by x`), or where a supertype's type arguments substitute
//! the member's signature; a data class or object or a value class for the `equals`, `hashCode`
//! and `toString` it generates. Reported at the whole qualified call, from the receiver's first
//! character.
//!
//! Left to lint (misses, never guesses): calls without a receiver and in `with`/`apply` blocks
//! (implicit receivers); property reads (`r.p`); smart-cast receivers; generic functions on
//! either side; `vararg`; integer literals given to anything but `Int` or `Long` on both sides;
//! members inherited along two paths that differ (intersection overrides); extensions of two
//! packages at one scope level; extensions declared in a class around the call, locally, or in
//! an object; extensions of the name declared in another Gradle module or source set directory than
//! the call (which of them the call sees is not known); and any call whose extensions or members
//! cannot all be listed (no classpath, an unknown import or supertype). `docs/KNOWN-GAPS.md` has the
//! list.

use super::types::Typed;
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static MEMBER_EXTENSION_CONFLICT: RuleMeta = RuleMeta {
    id: "MemberExtensionConflict",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: false,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&MEMBER_EXTENSION_CONFLICT];

pub static UNPORTED: &[(&str, &str)] = &[];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, call: u32, out: &mut Sink) {
        let f = cx.f;
        let Some(q) = f.tree.parent_of(call).filter(|&p| matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && f.tree.last_child(p) == Some(call)) else { return };
        let Some(c) = cx.sem.member_ext_conflict(call) else { return };
        let name = f.tree.first_child(call).map(|n| f.text(n)).unwrap_or_default();
        let name = String::from_utf8_lossy(crate::sem::name_b(name));
        let msg = format!(
            "`{name}` is defined both as a member in class `{}` and an extension in package `{}`. The defined behavior for this is to use the member, but since the extension is explicitly imported into this file, there's a chance that this was not expected. (One common way this happens is for members to be added to a class after code was already written to use an extension).",
            c.class, c.package
        );
        out.report(&MEMBER_EXTENSION_CONFLICT, q, f.span(q).0, &msg);
    }
}
