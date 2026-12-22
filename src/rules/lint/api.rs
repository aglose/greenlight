//! lint's `ApiDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/ApiDetector.kt`; the version checks it reads
//! are lint-api's `VersionChecks.kt`, `ApiConstraint.kt`, `Intervals.kt` and `ApiLevel.kt`.
//! Issues:
//! - ObsoleteSdkInt: Obsolete SDK_INT Version Check (kotlin-syntactic)
//! - WrongSdkInt: Mismatched SDK_INT or SDK_INT_FULL (kotlin-syntactic)
//!
//! Ported: `ObsoleteSdkInt` for `SDK_INT` comparisons in Kotlin (`checkObsoleteSdkVersion`). A
//! reference to `android.os.Build.VERSION.SDK_INT` (by the file's imports, or written out) in a
//! comparison with an API level (`>=`, `>`, `<`, `<=`, `==`, `!=`, `in a..b`) is reported at the
//! comparison when, given the module's minSdkVersion and the version checks around it (enclosing
//! `if`, `when`, `&&`, `||`), it is always or never true. greenlight follows lint's `VersionChecks`
//! walk step by step (conditions, `when` cases one after another, operands of `&&`/`||`, the
//! negation of a condition in an `else`) and lint's interval arithmetic, quirks included (a
//! constraint from `a && b` cannot be negated; `max` of two constraints makes a negatable one; a
//! comparison with `0` or with a `Long` literal is no version check; a name that matches a build
//! code ignoring case, such as a variable `q`, is that API level).
//!
//! Where that walk needs what another file says, greenlight looks only as far as it can be sure:
//! - a condition that calls a function or reads a property declared elsewhere: lint resolves it
//!   and may find `@ChecksSdkIntAtLeast` or a one-line `SDK_INT` check in its body. greenlight notes
//!   the name and drops the finding in `finish` if the project declares a function (property) by
//!   that name; a library one is taken to say nothing (one carrying `@ChecksSdkIntAtLeast` is
//!   the known gap). A call whose name lint reads as a version check (`isAtLeastQ()`) is not
//!   decided.
//! - a lambda passed to a function: lint looks for the lambda's invocation inside a version check
//!   in the function's body; dropped if the project declares a function by that name.
//! - `@RequiresApi` / `@TargetApi` around the comparison (or on the file) raise the level as in
//!   lint; `@SdkSuppress`, `@RequiresExtension` and Robolectric's `@Config` are not read (the
//!   finding is not reported).
//! - a plain `SDK_INT` that the file declares (a local, parameter, member, `for` or lambda
//!   variable) is not the field, as in Kotlin; past a receiver the file does not show (a
//!   lambda's, an extension's, a supertype's) the finding is dropped if the project declares
//!   something named `SDK_INT`.
//! - a level written as a constant lint evaluates (`MY_LEVEL`): only a `const val`/`val` of this
//!   file with an integer literal; `SDK_INT_FULL`, minor versions and codes newer than API 35 are
//!   not decided.
//!
//! `WrongSdkInt` (the same `checkObsoleteSdkVersion`): an `SDK_INT` comparison lint reads as a
//! version check whose right operand evaluates to a full SDK int (above 100000), with the same
//! walk and the same deferral of names declared elsewhere; see `wrong_sdk_int`. Its
//! `SDK_INT_FULL` half is not ported: the field exists only from API 36, so lint reports it only
//! when compiling against API 36 or newer, which greenlight cannot tell.
//!
//! Not ported: the XML side (`-vNN` folders and `tools:targetApi` made obsolete by minSdkVersion):
//! `ObsoleteSdkInt`'s scope is Java/Kotlin only, so lint reports those only while one of the
//! detector's API-database issues (NewApi, InlinedApi, UnusedAttribute) is on, which greenlight does
//! not port; and redundant `@RequiresApi` annotations (`visitAnnotationUsage`).

use super::types::{Callee, Typed};
use crate::classpath::{ApiDb, CallableKind, ClassKind};
use crate::rules::prelude::*;
use crate::sem::infer::Val;
use crate::sem::ty::Ty;
use crate::sem::{Cls, SigKind};

pub const IMPLEMENTED: bool = true;

pub static OBSOLETE_SDK_INT: RuleMeta = RuleMeta {
    id: "ObsoleteSdkInt",
    origin: Origin::Lint,
    set: "Performance",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static WRONG_SDK_INT: RuleMeta = RuleMeta {
    id: "WrongSdkInt",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static NEW_API: RuleMeta = RuleMeta {
    id: "NewApi",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static INLINED_API: RuleMeta = RuleMeta {
    id: "InlinedApi",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static UNUSED_ATTRIBUTE: RuleMeta = RuleMeta {
    id: "UnusedAttribute",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static NIO_DESUGARING: RuleMeta = RuleMeta {
    id: "NioDesugaring",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&OBSOLETE_SDK_INT, &WRONG_SDK_INT, &NEW_API, &INLINED_API, &UNUSED_ATTRIBUTE, &NIO_DESUGARING];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// A comparison lint would test: `a` the comparison's constraint, the outer one and the
/// annotation's level, `|`-separated; `b` its source text; `c` names whose declarations in other
/// files could change the answer.
const CHECK: u16 = 1;
/// A candidate `NioDesugaring` finding waiting to check whether the module enables NIO core
/// library desugaring: `a` = message, `n` = 1 for Warning severity override else 0 (Error).
const NIO_FINDING: u16 = 2;
/// A `WrongSdkInt` finding (an `SDK_INT` comparison with a full SDK int): `a` = message, `c` =
/// names whose declarations in other files could change the answer (as for `CHECK`).
const WRONG: u16 = 4;
/// A candidate `NewApi` call deferred to `finish` for per-module `minSdk` and core library
/// desugaring checks: `a` = target, `b` = owner, `c` = optional exclusive upper bound,
/// `n` = `(since << 32) | guard_min`.
const NEW_API_FACT: u16 = 5;
/// A candidate `InlinedApi` field access deferred to `finish` for per-module `minSdk`:
/// `a` = target, `c` = optional exclusive upper bound, `n` = `(since << 32) | guard_min`.
const INLINED_API_FACT: u16 = 6;
/// A candidate `UnusedAttribute` deferred to `finish` for per-module `minSdk`:
/// `a` = attribute local name, `b` = [`IF_NO_APPCOMPAT`] where lint leaves the attribute alone in
/// a module that depends on AppCompat, `n` = `(since << 32) | folder_api`.
const UNUSED_ATTR_FACT: u16 = 7;
/// The mark of an `UNUSED_ATTR_FACT` lint reports only without AppCompat.
const IF_NO_APPCOMPAT: &[u8] = b"appcompat";

#[derive(Default)]
pub struct Check {
    min_sdk: u32,
    xml_api: Option<ApiDb>,
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.min_sdk = cfg.min_sdk.max(1);
        if cfg.is_enabled(&UNUSED_ATTRIBUTE) {
            self.xml_api = ApiDb::for_classpath(cfg.classpath, cfg.lib_cache);
        }
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        ALL_XML
    }

    fn attributes(&self) -> &'static [&'static str] {
        ALL
    }

    fn attribute(&self, f: &XmlFile, e: u32, a: &Attr, out: &mut Sink) {
        if !out.is_enabled(&UNUSED_ATTRIBUTE) || !f.is_android(a) {
            return;
        }
        let Some(api) = self.xml_api.as_ref() else { return };
        let Ok(local) = std::str::from_utf8(f.local(a)) else { return };
        if is_unused_attr_exempt(local) {
            return;
        }
        let Some(info) = api.field("android.R.attr", local) else { return };
        if info.sdks.is_some() {
            return;
        }
        let since = info.since.major() as u32;
        if is_already_warned_drawable(f, e, since) {
            return;
        }
        let folder_api = folder_api_level(f.folder()).unwrap_or(1);
        if since <= folder_api {
            return;
        }
        // Check `tools:targetApi` on this element or any ancestor.
        let mut cur = Some(e);
        while let Some(el) = cur {
            if let Some(ta) = f.tools_attr(el, b"targetApi") {
                if let Some(level) = std::str::from_utf8(&f.value(ta)).ok().and_then(parse_target_api_attr) {
                    if since <= level {
                        return;
                    }
                } else {
                    return; // Unknown targetApi value -> stay silent.
                }
            }
            cur = f.parent(el);
        }
        // lint leaves `fillType` and the attributes of a gradient alone when the module depends
        // on AppCompat (`isAttributeOfGradientOrGradientItem`), which `finish` knows.
        let mark = if local == "fillType" || is_attribute_of_gradient_or_gradient_item(f, e) { IF_NO_APPCOMPAT } else { b"" };
        out.fact(UNUSED_ATTR_FACT, e, a.name_start, local.as_bytes(), mark, b"", ((since as u64) << 32) | (folder_api as u64));
    }

    fn kinds(&self) -> &'static [K] {
        &[K::NameRef]
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call, K::DotQualified, K::Catch]
    }

    fn sem_node(&self, cx: &mut Typed, node: u32, out: &mut Sink) {
        let f = cx.f;
        let min_sdk = self.min_sdk;
        match f.tree.k(node) {
            K::Call => {
                if out.is_enabled(&NEW_API) {
                    if let Some(api) = cx.api() {
                        check_new_api_call(cx, api, node, out);
                    }
                }
                if out.is_enabled(&NIO_DESUGARING) {
                    check_nio_desugaring_call(cx, node, min_sdk, out);
                }
            }
            K::DotQualified => {
                if !out.is_enabled(&INLINED_API) {
                    return;
                }
                let Some(api) = cx.api() else { return };
                check_inlined_api_field(cx, api, node, out);
            }
            K::Catch => {
                if out.is_enabled(&NIO_DESUGARING) {
                    check_nio_desugaring_catch(cx, node, min_sdk, out);
                }
            }
            _ => {}
        }
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if f.text(n) != b"SDK_INT" || !is_sdk_int(f, n) {
            return;
        }
        let tree = f.tree;
        // `node.getParentOfType(UBinaryExpression::class.java, true)`; an elvis is no binary in
        // UAST.
        let mut b = tree.parent_of(n);
        while let Some(x) = b {
            if tree.k(x) == K::Binary && f.op_kind(x) != T::Elvis {
                break;
            }
            b = tree.parent_of(x);
        }
        let Some(binary) = b else { return };
        let mut cx = Cx { f, names: Vec::new(), full: false, codes: Vec::new() };
        // A plain `SDK_INT` that is the file's own (lint resolves it to no field).
        let plain = !tree.parent_of(n).is_some_and(|q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(n));
        if plain && cx.unqualified_sdk_int(n) != Ok(true) {
            return;
        }
        let Ok(Some(constraint)) = cx.conditional(binary) else { return };
        if out.is_enabled(&WRONG_SDK_INT) {
            wrong_sdk_int(&mut cx, binary, out);
        }
        let Ok(outer) = cx.within(binary) else { return };
        let Ok(target) = target_annotation(&mut cx, binary) else { return };
        let mut a = constraint.serialize();
        a.push(b'|');
        if let Some(o) = &outer {
            a.extend(o.serialize());
        }
        a.push(b'|');
        if let Some(t) = target {
            a.extend(t.to_string().bytes());
        }
        if cx.full {
            // lint decodes the full SDK int into a major and minor version; greenlight does not.
            return;
        }
        out.fact(CHECK, binary, f.span(binary).0, &a, f.text(binary), &cx.noted(), 0);
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        for fact in p.own(WRONG) {
            if unsure_names(p, p.s(fact.c)) {
                continue;
            }
            out.report(&WRONG_SDK_INT, fact, p.str(fact.a).to_string());
        }
        for fact in p.own(CHECK) {
            // A function or property of the project that lint would have looked into.
            if unsure_names(p, p.s(fact.c)) {
                continue;
            }
            let mut parts = p.s(fact.a).split(|&b| b == b'|');
            let (Some(c), Some(o), Some(t)) = (parts.next(), parts.next(), parts.next()) else { continue };
            let Some(constraint) = C::deserialize(c) else { continue };
            let outer = if o.is_empty() { None } else { C::deserialize(o) };
            let target: Option<u32> = std::str::from_utf8(t).ok().and_then(|t| t.parse().ok());
            // `getMinSdk`: the module's minSdkVersion.
            let min = p.module_info(fact.file).and_then(|m| m.min_sdk).unwrap_or(p.min_sdk).max(1);
            let mut env = C::at_least(min);
            // `outer?.findSdk(ANDROID_SDK_ID)`: the NONE constraint is no SDK's.
            let outer = outer.filter(|o| o.sdk == 0);
            if let Some(o) = &outer {
                if !o.is_empty() {
                    env = env.and(o);
                }
            }
            if let Some(t) = target {
                env = env.and(&C::at_least(t));
            }
            let both = constraint.and(&env);
            let always = both.always_at_least(&env);
            let never = both.not().always_at_least(&env);
            if !(always || never) {
                continue;
            }
            let msg = if both.is_empty() && (outer.is_some() || target.is_some()) || !env.is_open_ended() {
                let suffix = if !both.is_empty() { format!(" (`SDK_INT` {})", env.iv.describe("API level").replace("API level ", "")) } else { String::new() };
                let frequency = if always && !never { "always" } else { "never" };
                format!("Unnecessary; `{}` is {frequency} true here{suffix}", p.str(fact.b))
            } else if always {
                format!("Unnecessary; `SDK_INT` is always >= {}", env.min_string())
            } else {
                format!("Unnecessary; `SDK_INT` is never < {}", env.min_string())
            };
            out.report(&OBSOLETE_SDK_INT, fact, msg);
        }

        let gradle = !p.modules.is_empty();
        // A module's minSdkVersion (`Project.minSdkVersions`); `None` where the build does not say.
        let module_min = |m: u32| -> Option<u32> {
            let min = if gradle {
                p.module_info.get(m as usize).and_then(|mi| mi.min_sdk).or_else(|| p.min_sdk_known.then_some(p.min_sdk))?
            } else {
                p.min_sdk
            };
            Some(min.max(1))
        };
        let resolve_min = |file: u32| -> Option<u32> { module_min(p.module(file)) };
        // `filterIncident`: what the detector found in a module is reported by the project lint
        // runs on (the "main project": the module itself, or one that checks it as a dependency
        // with `checkDependencies`) unless that project's minSdkVersion is already the API's
        // level, or it desugars the API (`desugared`). The answer is the minSdkVersion of the
        // first main project that reports it, for the message; `None` when none does. A main
        // project whose minSdkVersion is not known reports nothing.
        let reported_by = |file: u32, since: u32, desugared: &mut dyn FnMut(u32) -> bool| -> Option<u32> {
            p.main_modules(file).into_iter().find_map(|main| {
                let main_min = module_min(main)?;
                (since > main_min && !desugared(main)).then_some(main_min)
            })
        };

        let unused_attrs = p.own(UNUSED_ATTR_FACT);
        if out.is_enabled(&UNUSED_ATTRIBUTE) && !unused_attrs.is_empty() {
            let (mut cli_appcompat, mut classpath_appcompat) = (None, None);
            for fact in unused_attrs {
                if gradle && p.in_test_sources(fact.file) {
                    continue;
                }
                // `dependsOnAppCompat(project)` of the file's module. A Gradle build without a
                // model: a classpath without AppCompat says no module depends on it.
                if p.s(fact.b) == IF_NO_APPCOMPAT {
                    let appcompat = super::app_compat_resource::module_depends_on_appcompat(p, fact.file, &mut cli_appcompat)
                        .or_else(|| if gradle && p.model.is_none() { *classpath_appcompat.get_or_insert_with(|| super::app_compat_resource::cli_has_appcompat(p)) } else { None });
                    if appcompat != Some(false) {
                        continue;
                    }
                }
                let Some(min_sdk) = resolve_min(fact.file) else { continue };
                let since = (fact.n >> 32) as u32;
                let folder_api = fact.n as u32;
                let effective_min = min_sdk.max(folder_api);
                if since <= effective_min {
                    continue;
                }
                let Some(main_min) = reported_by(fact.file, since, &mut |_| false) else { continue };
                let local = p.str(fact.a);
                out.report(
                    &UNUSED_ATTRIBUTE,
                    fact,
                    format!("Attribute `{local}` is only used in API level {since} and higher (current min is {})", effective_min.max(main_min)),
                );
            }
        }

        let inlined_facts = p.own(INLINED_API_FACT);
        if out.is_enabled(&INLINED_API) && !inlined_facts.is_empty() {
            for fact in inlined_facts {
                if gradle && p.in_test_sources(fact.file) {
                    continue;
                }
                let Some(min_sdk) = resolve_min(fact.file) else { continue };
                let since = (fact.n >> 32) as u32;
                let guard_min = fact.n as u32;
                if let Some(upper) = parse_opt_u32(p.s(fact.c)) {
                    if upper <= min_sdk {
                        continue;
                    }
                }
                let effective_min = min_sdk.max(guard_min);
                if since <= effective_min {
                    continue;
                }
                let Some(main_min) = reported_by(fact.file, since, &mut |_| false) else { continue };
                let target = p.str(fact.a);
                // "current min": what is known where the field is used (`KEY_MIN_API`: the
                // module's minSdkVersion, the version checks and `@RequiresApi` around it), or
                // the main project's minSdkVersion if that is higher.
                out.report(&INLINED_API, fact, format!("Field requires API level {since} (current min is {}): `{target}`", effective_min.max(main_min)));
            }
        }

        let new_api_facts = p.own(NEW_API_FACT);
        let nio_findings = p.own(NIO_FINDING);
        if new_api_facts.is_empty() && nio_findings.is_empty() {
            return;
        }
        let nio_desugaring_cache: std::cell::RefCell<std::collections::HashMap<u32, bool>> = Default::default();
        let core_desugaring_cache: std::cell::RefCell<std::collections::HashMap<u32, bool>> = Default::default();
        let is_nio_desugared = |m: u32| -> bool { *nio_desugaring_cache.borrow_mut().entry(m).or_insert_with(|| module_has_nio_desugaring(p, m)) };
        let is_core_desugared = |m: u32| -> bool { *core_desugaring_cache.borrow_mut().entry(m).or_insert_with(|| module_has_core_lib_desugaring(p, m)) };
        if out.is_enabled(&NEW_API) {
            for fact in new_api_facts {
                if gradle && p.in_test_sources(fact.file) {
                    continue;
                }
                let Some(min_sdk) = resolve_min(fact.file) else { continue };
                let since = (fact.n >> 32) as u32;
                let guard_min = fact.n as u32;
                if let Some(upper) = parse_opt_u32(p.s(fact.c)) {
                    if upper <= min_sdk {
                        continue;
                    }
                }
                let effective_min = min_sdk.max(guard_min);
                if since <= effective_min {
                    continue;
                }
                let owner = p.str(fact.b);
                let target = p.str(fact.a);
                // Core library desugaring, of the module itself (the detector asks its own
                // project) or of the main project (`filterIncident` asks that one).
                let mut desugared = |m: u32| owner.starts_with("java.nio.") && is_nio_desugared(m) || is_core_lib_desugared_api(owner) && is_core_desugared(m);
                if desugared(p.module(fact.file)) {
                    continue;
                }
                let Some(main_min) = reported_by(fact.file, since, &mut desugared) else { continue };
                out.report(&NEW_API, fact, format!("Call requires API level {since} (current min is {}): `{target}`", effective_min.max(main_min)));
            }
        }
        if out.is_enabled(&NIO_DESUGARING) {
            for fact in nio_findings {
                if gradle && p.in_test_sources(fact.file) {
                    continue;
                }
                if !is_nio_desugared(p.module(fact.file)) {
                    continue;
                }
                let Some(min) = resolve_min(fact.file) else { continue };
                if min >= 26 {
                    continue;
                }
                let sev = if fact.n == 1 { Some(Severity::Warning) } else { None };
                out.report_with(&NIO_DESUGARING, fact, sev, p.str(fact.a).to_string());
            }
        }
    }
}

fn parse_opt_u32(b: &[u8]) -> Option<u32> {
    if b.is_empty() {
        None
    } else {
        std::str::from_utf8(b).ok()?.parse().ok()
    }
}

/// Whether the project declares one of the `,`-separated names a fact notes (`f` + a function,
/// `c` + a class, `p` + a property): lint would have looked into that declaration.
pub(super) fn unsure_names(p: &Project, names: &[u8]) -> bool {
    names.split(|&b| b == b',').filter(|s| !s.is_empty()).any(|s| match s[0] {
        b'f' => p.declares_function(&s[1..]),
        _ => p.declares(&s[1..]),
    })
}

/// `WrongSdkInt` for `SDK_INT` (`checkObsoleteSdkVersion` with `isFull = false`): once
/// `getVersionCheckConditional` gives a constraint, lint evaluates the comparison's right operand
/// and reports a number above 100000 (`ApiLevel.isFullSdkInt`; `Int.MAX_VALUE` is infinity) at
/// the comparison. greenlight evaluates only a literal `Int` and a name of this file's `val`s whose
/// initializer is one (or another such name); anything else is not reported. The `SDK_INT_FULL`
/// half needs API 36, which greenlight does not compile against.
fn wrong_sdk_int(cx: &mut Cx, binary: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let Some(right) = tree.last_child(binary) else { return };
    // `skipParenthesizedExprDown`.
    let mut r = right;
    while tree.k(r) == K::Parenthesized {
        match tree.last_child(r) {
            Some(c) => r = c,
            None => return,
        }
    }
    let Some(v) = full_value(cx, r, 0) else { return };
    if v <= 100_000 || v == i32::MAX as i64 {
        return;
    }
    let msg = format!(
        "The API level (`{}`) appears to be a full SDK int (encoding major and minor versions), so it should be compared with `SDK_INT_FULL`, not `SDK_INT`",
        f.text_str(r)
    );
    let mut c = Vec::new();
    for (kind, name) in &cx.names {
        c.push(*kind);
        c.extend_from_slice(name);
        c.push(b',');
    }
    out.fact(WRONG, binary, f.span(binary).0, msg.as_bytes(), b"", &c, 0);
}

/// `UExpression.evaluate()` of an `Int` literal, or of a name of this file's `val` whose
/// initializer evaluates; `None` for anything greenlight cannot be sure of.
fn full_value(cx: &Cx, e: u32, depth: u32) -> Option<i64> {
    let f = cx.f;
    let tree = f.tree;
    if depth > 4 {
        return None;
    }
    match tree.k(e) {
        K::Parenthesized => full_value(cx, tree.last_child(e)?, depth + 1),
        K::IntConst => int_literal(f.text(e)),
        K::NameRef => {
            let d = cx.resolve(e, f.text(e))?;
            if tree.k(d) != K::Property || f.own_token(d, T::Var).is_some() || tree.child(d, K::PropertyAccessor).is_some() {
                return None;
            }
            full_value(cx, initializer(f, d)?, depth + 1)
        }
        _ => None,
    }
}

/// Whether a `SDK_INT` name is `android.os.Build.VERSION.SDK_INT` (lint's `checkField` asks the
/// resolved field's class).
fn is_sdk_int(f: &KtFile, n: u32) -> bool {
    let tree = f.tree;
    if let Some(q) = tree.parent_of(n).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified)) {
        if tree.last_child(q) == Some(n) {
            let Some(recv) = tree.first_child(q) else { return false };
            let t = f.text(recv);
            return match tree.k(recv) {
                K::NameRef => t == b"VERSION" && refers_to(f, t, "android.os.Build.VERSION"),
                K::DotQualified => t == b"android.os.Build.VERSION" || t == b"Build.VERSION" && refers_to(f, b"Build", "android.os.Build"),
                _ => false,
            };
        }
    }
    refers_to(f, b"SDK_INT", "android.os.Build.VERSION.SDK_INT")
}

/// `getTargetApiAnnotation(evaluator, binary, ::isTargetAnnotation)`: the level the first
/// `@RequiresApi` / `@TargetApi` around the comparison (or on the file) states. `Err` for the
/// annotations greenlight does not read (`@SdkSuppress`, Robolectric's `@Config`, `@RequiresExtension`,
/// one on an expression) or a level it cannot evaluate.
fn target_annotation(cx: &mut Cx, n: u32) -> Result<Option<u32>, ()> {
    let mut p = Some(n);
    while let Some(a) = p {
        if let Some(l) = target_annotation_on(cx, a)? {
            return Ok(Some(l));
        }
        p = cx.f.tree.parent_of(a);
    }
    Ok(None)
}

/// `target_annotation` for one node: what is written on it, and for the file what its
/// `@file:` annotations say.
fn target_annotation_on(cx: &mut Cx, a: u32) -> Result<Option<u32>, ()> {
    let f = cx.f;
    let tree = f.tree;
    if tree.k(a) == K::Annotated && tree.children(a).any(|d| tree.k(d) == K::AnnotationEntry && target_kind(f, d) != Kind::None) {
        return Err(());
    }
    for e in f.annotations(a) {
        if let Some(l) = annotation_level(cx, e)? {
            return Ok(Some(l));
        }
    }
    if tree.parent_of(a).is_none() {
        if let Some(list) = tree.child(a, K::FileAnnotationList) {
            for e in tree.children(list).filter(|&d| tree.k(d) == K::AnnotationEntry) {
                if let Some(l) = annotation_level(cx, e)? {
                    return Ok(Some(l));
                }
            }
        }
    }
    Ok(None)
}

#[derive(PartialEq)]
enum Kind {
    None,
    /// `@RequiresApi` / `@TargetApi`: the first argument is the level.
    Level,
    /// An API-level annotation greenlight does not read.
    Other,
}

/// What an annotation is to `isTargetAnnotation`, by the name the file gives it.
fn target_kind(f: &KtFile, entry: u32) -> Kind {
    let name = f.annotation_name(entry);
    let fq = imported(f, name);
    let last = fq.map_or(name, |p| &p[p.iter().rposition(|&b| b == b'.').map_or(0, |i| i + 1)..]);
    let known = |accepted: &[&[u8]]| match fq {
        Some(p) => accepted.contains(&p),
        // Not imported by name: lint takes the unresolved simple name too.
        None => true,
    };
    match last {
        b"RequiresApi" if known(&[b"androidx.annotation.RequiresApi", b"android.support.annotation.RequiresApi"]) => Kind::Level,
        b"TargetApi" if known(&[b"android.annotation.TargetApi"]) => Kind::Level,
        b"SdkSuppress" | b"Config" | b"RequiresExtension" => Kind::Other,
        _ => Kind::None,
    }
}

/// `getTargetApiForAnnotation`.
fn annotation_level(cx: &mut Cx, entry: u32) -> Result<Option<u32>, ()> {
    let f = cx.f;
    match target_kind(f, entry) {
        Kind::None => Ok(None),
        Kind::Other => Err(()),
        Kind::Level => {
            let Some(list) = f.tree.child(entry, K::ValueArgumentList) else { return Ok(None) };
            let Some(arg) = f.tree.children(list).find(|&a| f.tree.k(a) == K::ValueArgument) else { return Ok(None) };
            let Some(x) = arg_expression(f, arg) else { return Ok(None) };
            match cx.api_level(x, 0)? {
                Some(l) => Ok(Some(l)),
                None => Err(()),
            }
        }
    }
}

// ---- lint's intervals and constraints (one SDK, whole API levels) ----

const INF: u32 = u32::MAX;

/// `Intervals`: sorted, disjoint `[from, to)` spans of API levels from 1; `to` may be `INF`.
#[derive(Clone, Debug, PartialEq)]
struct Iv(Vec<(u32, u32)>);

impl Iv {
    fn span(from: u32, to: u32) -> Iv {
        if from >= to {
            Iv(Vec::new())
        } else {
            Iv(vec![(from, to)])
        }
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn and(&self, o: &Iv) -> Iv {
        let mut out = Vec::new();
        for &(a, b) in &self.0 {
            for &(c, d) in &o.0 {
                let (s, e) = (a.max(c), b.min(d));
                if s < e {
                    out.push((s, e));
                }
            }
        }
        out.sort();
        Iv(out)
    }

    fn or(&self, o: &Iv) -> Iv {
        let mut all: Vec<(u32, u32)> = self.0.iter().chain(o.0.iter()).copied().collect();
        all.sort();
        let mut out: Vec<(u32, u32)> = Vec::new();
        for (a, b) in all {
            match out.last_mut() {
                Some(last) if a <= last.1 => last.1 = last.1.max(b),
                _ => out.push((a, b)),
            }
        }
        Iv(out)
    }

    fn not(&self) -> Iv {
        let mut out = Vec::new();
        let mut prev = 1;
        for &(a, b) in &self.0 {
            if a > prev {
                out.push((prev, a));
            }
            prev = b;
        }
        if prev != INF {
            out.push((prev, INF));
        }
        Iv(out)
    }

    fn from_inclusive(&self) -> i64 {
        self.0.first().map_or(-1, |s| s.0 as i64)
    }

    /// `toExclusive()`: an empty span is `[1, 1)`.
    fn to_exclusive(&self) -> u32 {
        self.0.last().map_or(1, |s| s.1)
    }

    /// `Intervals.toString(variable, compact = false)`.
    fn describe(&self, v: &str) -> String {
        let span = |a: u32, b: u32| -> String {
            if b != INF && a + 1 == b {
                format!("{v} = {a}")
            } else if b <= a {
                format!("No {v}s")
            } else if a == 1 {
                if b == INF {
                    format!("All {v}s")
                } else {
                    format!("{v} < {b}")
                }
            } else if b == INF {
                format!("{v} ≥ {a}")
            } else {
                format!("{v} ≥ {a} and {v} < {b}")
            }
        };
        match self.0.as_slice() {
            [] => span(1, 1),
            [(a, b)] => span(*a, *b),
            [(1, x), (y, INF)] if x + 1 == *y => format!("{v} ≠ {x}"),
            spans => spans.iter().map(|&(a, b)| span(a, b)).collect::<Vec<_>>().join(" or "),
        }
    }
}

/// `SdkApiConstraint` for SDK_INT: its levels, whether it may be negated, and whether it is the
/// `NONE` instance (which lint compares by identity and which belongs to no SDK).
#[derive(Clone, Debug)]
struct C {
    iv: Iv,
    /// 0: Android; -1: `NONE`'s SDK.
    sdk: i8,
    neg: bool,
    none: bool,
}

impl C {
    fn of(iv: Iv) -> C {
        C { iv, sdk: 0, neg: true, none: false }
    }
    fn none() -> C {
        C { iv: Iv(Vec::new()), sdk: -1, neg: true, none: true }
    }
    fn at_least(l: u32) -> C {
        C::of(Iv::span(l, INF))
    }
    fn is_empty(&self) -> bool {
        self.iv.is_empty()
    }
    fn is_open_ended(&self) -> bool {
        self.iv.to_exclusive() == INF
    }
    fn min_string(&self) -> String {
        self.iv.from_inclusive().to_string()
    }
    /// `and`.
    fn and(&self, o: &C) -> C {
        if self.is_empty() || o.is_empty() || self.sdk != o.sdk {
            return C::none();
        }
        C::of(self.iv.and(&o.iv))
    }
    /// `ApiConstraint.max(a, b)`: both required; the result is negatable.
    fn max(&self, o: &C) -> C {
        if self.is_empty() || o.is_empty() || self.sdk != o.sdk {
            return C::none();
        }
        C::of(self.iv.and(&o.iv))
    }
    fn or(&self, o: &C) -> C {
        if o.is_empty() {
            return self.clone();
        }
        if self.sdk != o.sdk && self.is_empty() {
            return o.clone();
        }
        C::of(self.iv.or(&o.iv))
    }
    fn not(&self) -> C {
        if !self.neg {
            C { iv: Iv(Vec::new()), sdk: self.sdk, neg: true, none: false }
        } else if self.none {
            C::at_least(1)
        } else {
            C { iv: self.iv.not(), sdk: self.sdk, neg: true, none: false }
        }
    }
    fn non_negatable(&self) -> C {
        if !self.neg {
            return self.clone();
        }
        C { iv: self.iv.clone(), sdk: self.sdk, neg: false, none: false }
    }
    fn always_at_least(&self, env: &C) -> bool {
        if env.none || self.none {
            return true;
        }
        env.iv.and(&self.iv) == env.iv
    }

    fn serialize(&self) -> Vec<u8> {
        let mut s = format!("{}{}{};", self.sdk, if self.neg { 'n' } else { 'x' }, if self.none { 'N' } else { '-' });
        for &(a, b) in &self.iv.0 {
            if b == INF {
                s.push_str(&format!("{a}-*,"));
            } else {
                s.push_str(&format!("{a}-{b},"));
            }
        }
        s.into_bytes()
    }

    fn deserialize(b: &[u8]) -> Option<C> {
        let s = std::str::from_utf8(b).ok()?;
        let (head, spans) = s.split_once(';')?;
        let none = head.ends_with('N');
        let neg = head.contains('n');
        let sdk: i8 = if head.starts_with("-1") { -1 } else { head.trim_end_matches(['n', 'x', 'N', '-']).parse().ok()? };
        let mut iv = Vec::new();
        for part in spans.split(',').filter(|p| !p.is_empty()) {
            let (a, c) = part.split_once('-')?;
            iv.push((a.parse().ok()?, if c == "*" { INF } else { c.parse().ok()? }));
        }
        Some(C { iv: Iv(iv), sdk, neg, none })
    }
}

/// `max(a, b)` of possibly absent constraints (`maxNullable`).
fn max_opt(a: Option<C>, b: Option<C>) -> Option<C> {
    match (a, b) {
        (None, b) => b,
        (Some(a), None) => Some(a),
        (Some(a), Some(b)) => Some(a.max(&b)),
    }
}

/// `SdkVersionInfo.getApiByBuildCode(name, false)`.
const BUILD_CODES: &[&str] = &[
    "BASE", "BASE_1_1", "CUPCAKE", "DONUT", "ECLAIR", "ECLAIR_0_1", "ECLAIR_MR1", "FROYO", "GINGERBREAD", "GINGERBREAD_MR1", "HONEYCOMB",
    "HONEYCOMB_MR1", "HONEYCOMB_MR2", "ICE_CREAM_SANDWICH", "ICE_CREAM_SANDWICH_MR1", "JELLY_BEAN", "JELLY_BEAN_MR1", "JELLY_BEAN_MR2", "KITKAT",
    "KITKAT_WATCH", "LOLLIPOP", "LOLLIPOP_MR1", "M", "N", "N_MR1", "O", "O_MR1", "P", "Q", "R", "S", "S_V2", "TIRAMISU", "UPSIDE_DOWN_CAKE",
    "VANILLA_ICE_CREAM", "BAKLAVA", "CINNAMON_BUN",
];

fn api_by_build_code(name: &str) -> Option<u32> {
    if let Some(i) = BUILD_CODES.iter().position(|c| c.eq_ignore_ascii_case(name)) {
        return Some(i as u32 + 1);
    }
    name.eq_ignore_ascii_case("L").then_some(21)
}

/// What a step of the walk can say: a constraint, none, or "greenlight cannot tell" (`Err`).
type R = Result<Option<C>, ()>;

/// lint's `getSdkVersionLookup`: whether an operand is SDK_INT.
#[derive(PartialEq)]
enum Sdk {
    Yes,
    No,
}

struct Cx<'f, 'a> {
    f: &'f KtFile<'a>,
    /// Names whose declarations elsewhere in the project could change the answer: `f` + a
    /// function, `c` + a class (or function), `p` + a property.
    names: Vec<(u8, Vec<u8>)>,
    /// An API level of 100000 or more was read: lint takes it for a full SDK int (major and minor
    /// version, `ApiLevel.isFullSdkInt`), which greenlight does not decode, so the constraints
    /// built from it are not lint's.
    full: bool,
    /// The names read as a `Build.VERSION_CODES` constant.
    codes: Vec<u32>,
}

impl<'f, 'a> Cx<'f, 'a> {
    fn note(&mut self, kind: u8, name: &[u8]) {
        if !self.names.iter().any(|(k, n)| *k == kind && n == name) {
            self.names.push((kind, name.to_vec()));
        }
    }

    /// The names noted, as `unsure_names` reads them from a fact.
    fn noted(&self) -> Vec<u8> {
        let mut c = Vec::new();
        for (kind, name) in &self.names {
            c.push(*kind);
            c.extend_from_slice(name);
            c.push(b',');
        }
        c
    }

    /// The declaration of this file a simple name means at `at`, if the file has one.
    fn resolve(&self, at: u32, name: &[u8]) -> Option<u32> {
        super::tile_service_activity::types::resolve_name(self.f, at, name)
    }

    /// Whether a plain `SDK_INT` is the `Build.VERSION` field rather than something of the file
    /// by that name (a local, a parameter, a member, a lambda's or a `for`'s variable), which
    /// Kotlin prefers to the import. `Ok(false)` for one of the file's; `Err` when that is not
    /// certain. Past a receiver the file does not show (a lambda's, an extension's, a
    /// supertype's), the finding is dropped if the project declares something named `SDK_INT`.
    fn unqualified_sdk_int(&mut self, e: u32) -> Result<bool, ()> {
        match super::tile_service_activity::types::resolve_name_scoped(self.f, e, b"SDK_INT") {
            (super::tile_service_activity::types::Found::Decl(_), _) => Ok(false),
            (super::tile_service_activity::types::Found::Unsure, _) => Err(()),
            (super::tile_service_activity::types::Found::Nothing, hidden) => {
                if hidden {
                    self.note(b'p', b"SDK_INT");
                }
                Ok(true)
            }
        }
    }

    fn sdk_lookup(&mut self, e: u32, depth: u32) -> Result<Sdk, ()> {
        let f = self.f;
        let tree = f.tree;
        if depth > 8 {
            return Err(());
        }
        match tree.k(e) {
            K::Parenthesized => match tree.first_child(e) {
                Some(c) => self.sdk_lookup(c, depth + 1),
                None => Ok(Sdk::No),
            },
            K::NameRef => {
                let t = f.text(e);
                if t == b"SDK_INT" {
                    match self.unqualified_sdk_int(e) {
                        Ok(true) => return Ok(Sdk::Yes),
                        Ok(false) => {}
                        Err(()) => return Err(()),
                    }
                }
                if t == b"SDK_INT_FULL" {
                    return Err(());
                }
                match self.resolve(e, t) {
                    Some(d) => match tree.k(d) {
                        K::Property => {
                            if has_checks_sdk(f, d) {
                                return Err(());
                            }
                            match initializer(f, d) {
                                Some(i) => self.sdk_lookup(i, depth + 1),
                                None => Ok(Sdk::No),
                            }
                        }
                        K::ValueParameter => Ok(Sdk::No),
                        _ => Err(()),
                    },
                    None => {
                        self.note(b'p', t);
                        Ok(Sdk::No)
                    }
                }
            }
            K::DotQualified | K::SafeQualified => {
                let Some((_, sel)) = qualified_parts(f, e) else { return Ok(Sdk::No) };
                match tree.k(sel) {
                    K::NameRef => {
                        let t = f.text(sel);
                        if t == b"SDK_INT" {
                            return Ok(Sdk::Yes);
                        }
                        if t == b"SDK_INT_FULL" {
                            return Err(());
                        }
                        self.note(b'p', t);
                        Ok(Sdk::No)
                    }
                    K::Call => self.sdk_lookup(sel, depth + 1),
                    _ => Ok(Sdk::No),
                }
            }
            K::Call => match callee_name(f, e) {
                Some(b"getBuildSdkInt") => Ok(Sdk::Yes),
                Some(b"getExtensionVersion") => Err(()),
                _ => Ok(Sdk::No),
            },
            _ => Ok(Sdk::No),
        }
    }

    /// `getApiLevel`: `Ok(None)` for `ApiLevel.NONE`.
    fn api_level(&mut self, e: u32, depth: u32) -> Result<Option<u32>, ()> {
        let f = self.f;
        let tree = f.tree;
        if depth > 8 {
            return Err(());
        }
        match tree.k(e) {
            K::Parenthesized => match tree.first_child(e) {
                Some(c) => self.api_level(c, depth + 1),
                None => Ok(None),
            },
            K::IntConst => Ok(self.level(int_literal(f.text(e)))),
            K::NameRef | K::DotQualified | K::SafeQualified => {
                let name_node = match tree.k(e) {
                    K::NameRef => e,
                    _ => match qualified_parts(f, e) {
                        Some((_, s)) if tree.k(s) == K::NameRef => s,
                        // A call: no reference's resolved name, no constant greenlight can evaluate.
                        _ => return Err(()),
                    },
                };
                let name = f.text_str(name_node);
                // `ApiLevel.get(resolvedName)`: a name with `_<digit>` at the end is a minor
                // version.
                if let Some(u) = name.rfind('_') {
                    if name[u + 1..].starts_with(|c: char| c.is_ascii_digit()) {
                        let major = &name[..u];
                        if api_by_build_code(major).is_some() {
                            return Err(());
                        }
                        return self.constant(e, name_node, depth);
                    }
                }
                if let Some(l) = api_by_build_code(name) {
                    self.codes.push(name_node);
                    // Codes past the platform greenlight compiles against may not resolve.
                    return if l > 35 { Err(()) } else { Ok(Some(l)) };
                }
                self.constant(e, name_node, depth)
            }
            _ => Ok(None),
        }
    }

    /// A literal's value as an API level (`None` for 0 or no value), noting a full SDK int.
    fn level(&mut self, v: Option<i64>) -> Option<u32> {
        let v = v.filter(|&v| v != 0)?;
        if v >= 100_000 {
            self.full = true;
        }
        Some(v as u32)
    }

    /// `ConstantEvaluator.evaluate` of a name, as an API level.
    fn constant(&mut self, e: u32, name_node: u32, depth: u32) -> Result<Option<u32>, ()> {
        let f = self.f;
        let tree = f.tree;
        if tree.k(e) != K::NameRef {
            return Err(());
        }
        match self.resolve(e, f.text(name_node)) {
            Some(d) if tree.k(d) == K::Property && f.own_token(d, T::Var).is_none() => match initializer(f, d) {
                Some(i) if tree.k(deparenthesize(f, i)) == K::IntConst => {
                    Ok(self.level(int_literal(f.text(deparenthesize(f, i)))))
                }
                Some(i) if depth < 4 && matches!(tree.k(deparenthesize(f, i)), K::NameRef) => self.api_level(deparenthesize(f, i), depth + 1),
                _ => Err(()),
            },
            _ => Err(()),
        }
    }

    /// `getVersionCheckConditional(binary)`.
    fn conditional(&mut self, b: u32) -> R {
        let f = self.f;
        let tree = f.tree;
        if tree.k(b) != K::Binary {
            return Ok(None);
        }
        let (Some(left), Some(right)) = (tree.first_child(b), tree.last_child(b)) else { return Ok(None) };
        let op = f.op_kind(b);
        let cmp = match op {
            T::Gt | T::GtEq | T::LtEq | T::Lt | T::EqEq | T::EqEqEq | T::ExclEq | T::ExclEqEq => true,
            T::In => false,
            _ => return Ok(None),
        };
        if cmp {
            let (level_side, flip) = match self.sdk_lookup(left, 0)? {
                Sdk::Yes => (right, false),
                Sdk::No => match self.sdk_lookup(right, 0)? {
                    Sdk::Yes => (left, true),
                    Sdk::No => return Ok(None),
                },
            };
            let Some(level) = self.api_level(level_side, 0)? else { return Ok(None) };
            let op = if flip {
                match op {
                    T::Gt => T::Lt,
                    T::GtEq => T::LtEq,
                    T::LtEq => T::GtEq,
                    T::Lt => T::Gt,
                    o => o,
                }
            } else {
                op
            };
            let iv = match op {
                T::GtEq => Iv::span(level, INF),
                T::Gt => Iv::span(level + 1, INF),
                T::LtEq => Iv::span(1, level + 1),
                T::Lt => Iv::span(1, level),
                T::EqEq | T::EqEqEq => Iv::span(level, level + 1),
                _ => Iv::span(level, level + 1).not(),
            };
            return Ok(Some(C::of(iv)));
        }
        // `SDK_INT in a..b`.
        if self.sdk_lookup(left, 0)? != Sdk::Yes {
            return Ok(None);
        }
        let range = deparenthesize(f, right);
        if tree.k(range) != K::Binary {
            return Ok(None);
        }
        self.range(range)
    }

    /// `getSdkIntConstraintFromExpression`: `a..b`, `a until b`, `a..<b`.
    fn range(&mut self, range: u32) -> R {
        let f = self.f;
        let tree = f.tree;
        let (Some(lo), Some(hi)) = (tree.first_child(range), tree.last_child(range)) else { return Ok(None) };
        let (Some(lo), Some(hi)) = (self.api_level(lo, 0)?, self.api_level(hi, 0)?) else { return Ok(None) };
        let end = if f.op_text(range) == b".." { hi + 1 } else { hi };
        Ok(Some(C::of(Iv::span(lo, end))))
    }

    /// `getVersionCheckConstraint(element, prev)`.
    fn constraint(&mut self, e: u32, prev: Option<u32>, depth: u32) -> R {
        let f = self.f;
        let tree = f.tree;
        if depth >= 10 {
            return Ok(None);
        }
        match tree.k(e) {
            K::Binary => {
                if f.op_kind(e) == T::Elvis {
                    return Ok(None);
                }
                if let Some(c) = self.conditional(e)? {
                    return Ok(Some(c));
                }
                match f.op_kind(e) {
                    T::AndAnd => self.anded(e, prev, depth),
                    T::OrOr => Ok(self.ored(e, prev, depth)?.map(|c| c.not())),
                    _ => Ok(None),
                }
            }
            K::Prefix if f.op_kind(e) == T::Excl => {
                let Some(operand) = tree.last_child(e) else { return Ok(None) };
                match self.constraint(operand, None, depth)? {
                    Some(c) if c.neg => Ok(Some(c.not())),
                    _ => Ok(None),
                }
            }
            K::Parenthesized => match tree.first_child(e) {
                Some(c) => self.constraint(c, Some(e), depth),
                None => Ok(None),
            },
            K::Call => self.version_call(e),
            K::DotQualified | K::SafeQualified => {
                let Some((_, sel)) = qualified_parts(f, e) else { return Ok(None) };
                match tree.k(sel) {
                    K::Call => self.version_call(sel),
                    K::NameRef => {
                        self.note(b'p', f.text(sel));
                        Ok(None)
                    }
                    _ => Ok(None),
                }
            }
            K::NameRef => {
                let t = f.text(e);
                match self.resolve(e, t) {
                    Some(d) => match tree.k(d) {
                        K::Property => {
                            if has_checks_sdk(f, d) || f.own_token(d, T::Var).is_some() && !is_local(f, d) || f.tree.child(d, K::PropertyAccessor).is_some() {
                                return Err(());
                            }
                            match initializer(f, d) {
                                Some(i) => self.constraint(deparenthesize(f, i), None, depth + 1),
                                // An abstract one is its getter to lint, which goes by the name.
                                None if min_sdk_from_method_name(f.text_str(e)).is_some() => Err(()),
                                None => Ok(None),
                            }
                        }
                        K::ValueParameter => {
                            if has_checks_sdk(f, d) {
                                Err(())
                            } else {
                                Ok(None)
                            }
                        }
                        _ => Err(()),
                    },
                    None => {
                        self.note(b'p', t);
                        Ok(None)
                    }
                }
            }
            _ => Ok(None),
        }
    }

    /// `getValidVersionCall`: a call in a condition.
    fn version_call(&mut self, call: u32) -> R {
        let f = self.f;
        let Some(name) = callee_name(f, call) else { return Ok(None) };
        if min_sdk_from_method_name(std::str::from_utf8(name).unwrap_or("")).is_some() {
            // lint's answer depends on the method's annotations, which greenlight cannot see.
            return Err(());
        }
        // A function of this file: its annotations and one-line body would be read.
        if (0..f.tree.len()).any(|n| f.tree.k(n) == K::Fun && f.name(n) == Some(name)) {
            return Err(());
        }
        self.note(b'f', name);
        Ok(None)
    }

    /// `getAndedWithConstraint(element, before)`.
    fn anded(&mut self, e: u32, before: Option<u32>, depth: u32) -> R {
        let f = self.f;
        let tree = f.tree;
        let (Some(left), Some(right)) = (tree.first_child(e), tree.last_child(e)) else { return Ok(None) };
        if before != Some(left) {
            let lc = self.constraint(left, None, depth)?;
            if before != Some(right) {
                let rc = self.constraint(right, None, depth)?;
                let one_missing = lc.is_none() || rc.is_none();
                let m = max_opt(lc, rc);
                return Ok(match m {
                    Some(m) if one_missing => Some(m.non_negatable()),
                    m => m,
                });
            }
            return Ok(lc.map(|c| c.non_negatable()));
        }
        Ok(self.conditional(e)?.map(|c| c.non_negatable()))
    }

    /// `getOredWithConstraint(element, before)`.
    fn ored(&mut self, e: u32, before: Option<u32>, depth: u32) -> R {
        let f = self.f;
        let tree = f.tree;
        let (Some(left), Some(right)) = (tree.first_child(e), tree.last_child(e)) else { return Ok(None) };
        if before != Some(left) {
            let lc = self.constraint(left, None, depth)?;
            if before != Some(right) {
                let rc = self.constraint(right, None, depth)?;
                return Ok(max_opt(lc.map(|c| c.not()), rc.map(|c| c.not())));
            }
            return Ok(lc.map(|c| c.not()));
        }
        Ok(self.conditional(e)?.map(|c| c.not()))
    }

    /// `ConstantEvaluator.evaluate(e) as? Boolean`, for `isTrue` / `isFalse`.
    fn bool_constant(&mut self, e: u32) -> Result<Option<bool>, ()> {
        let f = self.f;
        let tree = f.tree;
        let e = deparenthesize(f, e);
        match tree.k(e) {
            K::BoolConst => Ok(Some(f.text(e) == b"true")),
            K::NameRef => match self.resolve(e, f.text(e)) {
                Some(_) => Err(()),
                None => {
                    self.note(b'p', f.text(e));
                    Ok(None)
                }
            },
            K::DotQualified | K::SafeQualified => match qualified_parts(f, e) {
                Some((_, s)) if tree.k(s) == K::NameRef => {
                    self.note(b'p', f.text(s));
                    Ok(None)
                }
                _ => Ok(None),
            },
            K::Prefix | K::Binary | K::If | K::BinaryWithType => {
                // Constant folding of literals (`!true`, `1 > 2`) and of what holds one (`!on` with
                // `val on = true`): not decided.
                if self.may_be_constant(e) {
                    Err(())
                } else {
                    Ok(None)
                }
            }
            _ => Ok(None),
        }
    }

    /// Whether `ConstantEvaluator` may have a value for an expression: of a variable of this file,
    /// its initializer's; a name from elsewhere is noted.
    fn may_be_constant(&mut self, e: u32) -> bool {
        let f = self.f;
        let tree = f.tree;
        let e = deparenthesize(f, e);
        match tree.k(e) {
            K::NameRef => match self.resolve(e, f.text(e)) {
                Some(d) => tree.k(d) != K::ValueParameter || f.own_token(d, T::Eq).is_some(),
                None => {
                    self.note(b'p', f.text(e));
                    false
                }
            },
            K::DotQualified | K::SafeQualified => {
                let Some((recv, sel)) = qualified_parts(f, e) else { return true };
                if f.text(sel) == b"SDK_INT" && is_sdk_int(f, sel) {
                    return false;
                }
                if tree.k(sel) == K::NameRef {
                    self.note(b'p', f.text(sel));
                }
                self.may_be_constant(recv)
            }
            K::Prefix => tree.last_child(e).is_none_or(|x| self.may_be_constant(x)),
            K::BinaryWithType => tree.first_child(e).is_none_or(|x| self.may_be_constant(x)),
            K::Binary => {
                let (Some(l), Some(r)) = (tree.first_child(e), tree.last_child(e)) else { return true };
                let (l, r) = (self.may_be_constant(l), self.may_be_constant(r));
                // One side can decide these.
                if matches!(f.op_kind(e), T::AndAnd | T::OrOr) { l || r } else { l && r }
            }
            K::Call | K::When | K::Try | K::IsExpr | K::Postfix | K::ArrayAccess | K::This | K::Null => false,
            _ => true,
        }
    }

    /// `uncertain(expression, constant)` behind `uncertainAnd` (`is_false` false: `isTrue`) and
    /// `uncertainOr` (`is_false` true: `isFalse`).
    fn uncertain(&mut self, cond: Option<u32>, op: T, is_false: bool) -> Result<bool, ()> {
        let f = self.f;
        let tree = f.tree;
        let Some(cond) = cond else { return Ok(false) };
        let e = deparenthesize(f, cond);
        if tree.k(e) != K::Binary || f.op_kind(e) != op {
            return Ok(false);
        }
        let (Some(l), Some(r)) = (tree.first_child(e), tree.last_child(e)) else { return Ok(true) };
        for side in [l, r] {
            let side = deparenthesize(f, side);
            let constant = self.bool_constant(side)? == Some(!is_false);
            if !(constant || self.constraint(side, None, 0)?.is_some()) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `getWithinVersionCheckConditional(element)`: the constraint the code around `element`
    /// puts on SDK_INT.
    fn within(&mut self, element: u32) -> R {
        let f = self.f;
        let tree = f.tree;
        let mut prev = element;
        let mut cur = tree.parent_of(element);
        let mut constraint: Option<C> = None;
        // Whether the walk came up from a lambda or an object literal through argument nodes.
        let mut from_lambda = false;
        while let Some(c) = cur {
            match tree.k(c) {
                K::Fun | K::PropertyAccessor | K::SecondaryConstructor | K::PrimaryConstructor => {
                    let local = tree.k(c) == K::Fun && is_local_fun(f, c);
                    let member = if tree.k(c) == K::PropertyAccessor { tree.parent_of(c).unwrap_or(c) } else { c };
                    if !local && !in_object_literal(f, member) {
                        break;
                    }
                }
                K::Property if !is_local(f, c) && !in_object_literal(f, c) => break,
                K::File | K::Script => break,
                K::Binary if matches!(f.op_kind(c), T::AndAnd | T::OrOr) => {
                    let cc = if f.op_kind(c) == T::AndAnd { self.anded(c, Some(prev), 0)? } else { self.ored(c, Some(prev), 0)? };
                    constraint = max_opt(cc, constraint);
                }
                K::If => {
                    // `prev` is the container (`Condition`, `Then`, `Else`) we came through.
                    let cond = tree.child(c, K::Condition).and_then(|x| tree.first_child(x));
                    if tree.k(prev) != K::Condition {
                        let from_then = tree.k(prev) == K::Then;
                        let skip = if from_then { self.uncertain(cond, T::OrOr, true)? } else { self.uncertain(cond, T::AndAnd, false)? };
                        if !skip {
                            if let Some(cond) = cond {
                                let then = self.constraint(cond, None, 0)?;
                                let cc = then.map(|t| if from_then { t } else { t.not() });
                                constraint = max_opt(cc, constraint);
                            }
                        }
                    }
                }
                K::WhenEntry => {
                    if tree.child(c, K::WhenGuard).is_some() {
                        return Err(());
                    }
                    // From a condition: the earlier cases only; from the body: this one too.
                    let from_condition = matches!(tree.k(prev), K::WhenConditionExpr | K::WhenConditionInRange | K::WhenConditionIsPattern);
                    let cc = self.cumulative(c, !from_condition)?;
                    constraint = max_opt(cc, constraint);
                }
                K::Call => {
                    // A lambda (or object) passed to a function: lint looks for the lambda's
                    // invocation in the function's body.
                    if from_lambda && matches!(tree.k(prev), K::LambdaArgument | K::ValueArgumentList) {
                        if let Some(name) = callee_name(f, c) {
                            // Or in the constructor's.
                            self.note(if name[0].is_ascii_uppercase() { b'c' } else { b'f' }, name);
                        }
                    }
                }
                // The same of a constructor called for a superclass, by `this(…)` or for an enum entry.
                K::SuperTypeCallEntry | K::ConstructorDelegationCall | K::EnumEntry if from_lambda && tree.k(prev) == K::ValueArgumentList => {
                    let class = tree.child(c, K::TypeReference).map(|t| f.text(t)).filter(|t| t.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'_'));
                    match class {
                        Some(name) if !imports(f).any(|i| i.alias.is_some() && i.local_name() == name) => self.note(b'c', name),
                        _ => return Err(()),
                    }
                }
                _ => {}
            }
            from_lambda = match tree.k(c) {
                K::Lambda | K::ObjectLiteral => true,
                K::LambdaArgument | K::ValueArgument | K::ValueArgumentList | K::Parenthesized => from_lambda,
                _ => false,
            };
            prev = c;
            cur = tree.parent_of(c);
        }
        Ok(constraint)
    }

    /// `getCumulativeCaseConstraint(entry, includeCurrent)`.
    fn cumulative(&mut self, entry: u32, include_current: bool) -> R {
        let f = self.f;
        let tree = f.tree;
        let Some(when) = tree.parent_of(entry) else { return Ok(None) };
        let subject = tree.children(when).find(|&x| tree.k(x) != K::WhenEntry);
        if subject.is_some_and(|s| tree.k(s) == K::Property) {
            return Err(());
        }
        let levels = match subject {
            Some(s) => self.sdk_lookup(s, 0)? == Sdk::Yes,
            None => false,
        };
        let mut current: Option<C> = None;
        for e in tree.children(when).filter(|&x| tree.k(x) == K::WhenEntry) {
            let conds: Vec<u32> = tree.children(e).filter(|&x| matches!(tree.k(x), K::WhenConditionExpr | K::WhenConditionInRange | K::WhenConditionIsPattern)).collect();
            if tree.child(e, K::WhenGuard).is_some() {
                return Err(());
            }
            let case = self.case_constraint(&conds, levels)?;
            let first = conds.first().and_then(|&x| case_value(f, x));
            if e == entry {
                if !include_current {
                    return Ok(current);
                }
                if self.uncertain(first, T::OrOr, true)? {
                    return Ok(current);
                }
                return Ok(max_opt(case, current));
            }
            if let Some(case) = case {
                if self.uncertain(first, T::AndAnd, false)? {
                    continue;
                }
                current = max_opt(Some(case.not()), current);
            }
        }
        Ok(None)
    }

    /// `getCaseConstraint`.
    fn case_constraint(&mut self, conds: &[u32], levels: bool) -> R {
        let f = self.f;
        let tree = f.tree;
        if conds.is_empty() {
            return Ok(None);
        }
        if !levels {
            let Some(v) = case_value(f, conds[0]) else { return Ok(None) };
            return self.constraint(deparenthesize(f, v), None, 0);
        }
        let mut out: Option<C> = None;
        for &cnd in conds {
            let c = match tree.k(cnd) {
                K::WhenConditionInRange => {
                    if !tree.children(cnd).any(|x| tree.k(x) == K::OperationRef && f.text(x) == b"in") {
                        None
                    } else {
                        match tree.last_child(cnd).map(|r| deparenthesize(f, r)) {
                            Some(r) if tree.k(r) == K::Binary => self.range(r)?,
                            _ => None,
                        }
                    }
                }
                K::WhenConditionExpr => match case_value(f, cnd) {
                    Some(v) => self.api_level(deparenthesize(f, v), 0)?.map(|l| C::of(Iv::span(l, l + 1))),
                    None => None,
                },
                _ => None,
            };
            let Some(c) = c else { continue };
            out = Some(match out {
                Some(o) => c.or(&o),
                None => c,
            });
        }
        Ok(out)
    }
}

/// The expression of a `when` condition.
fn case_value(f: &KtFile, cond: u32) -> Option<u32> {
    match f.tree.k(cond) {
        K::WhenConditionExpr => f.tree.first_child(cond),
        _ => None,
    }
}

/// A function declared inside another function (a local function is no method in UAST).
fn is_local_fun(f: &KtFile, fun: u32) -> bool {
    f.tree.parent_of(fun).is_some_and(|p| f.tree.k(p) == K::Block)
}

/// `@ChecksSdkIntAtLeast` on a declaration.
fn has_checks_sdk(f: &KtFile, d: u32) -> bool {
    f.has_annotation(d, &[b"ChecksSdkIntAtLeast"])
}

/// A Kotlin integer literal's value (`Int` only: a `Long` literal is no `Int` to lint).
pub(super) fn int_literal(t: &[u8]) -> Option<i64> {
    let s: String = std::str::from_utf8(t).ok()?.chars().filter(|&c| c != '_').collect();
    if s.ends_with(['L', 'l', 'u', 'U']) {
        return None;
    }
    let v = if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        i64::from_str_radix(h, 16).ok()?
    } else if let Some(b) = s.strip_prefix("0b").or_else(|| s.strip_prefix("0B")) {
        i64::from_str_radix(b, 2).ok()?
    } else {
        s.parse().ok()?
    };
    (v <= i32::MAX as i64).then_some(v)
}

/// `VersionChecks.getMinSdkVersionFromMethodName`: `Some` when a method's name reads as a version
/// check (`isAtLeastQ`, `isRunningSOrLater`, `hasApi30`).
pub(super) fn min_sdk_from_method_name(name: &str) -> Option<i64> {
    const PREFIXES: &[&str] = &["isAtLeast", "isRunning", "is", "runningOn", "running", "has"];
    const SUFFIXES: &[&str] = &["OrLater", "OrAbove", "OrHigher", "OrNewer", "Sdk"];
    let prefix = PREFIXES.iter().find(|p| name.starts_with(**p))?;
    let lower = name.to_ascii_lowercase();
    let suffix = match SUFFIXES.iter().find(|s| lower.ends_with(&s.to_ascii_lowercase())) {
        Some(s) => *s,
        None if *prefix != "is" => "",
        None => return None,
    };
    if name.len() < prefix.len() + suffix.len() {
        return None;
    }
    let code = &name[prefix.len()..name.len() - suffix.len()];
    if let Some(v) = api_by_preview_name(code) {
        return Some(v);
    }
    if let Some(v) = api_by_build_code(code) {
        return Some(v as i64);
    }
    let mut chars = code.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_uppercase() {
            return Some(38);
        }
    }
    if code.len() >= 3 && code.is_char_boundary(3) && code[..3].eq_ignore_ascii_case("api") {
        let rest = &code[3..];
        let rest = rest.strip_prefix('_').unwrap_or(rest);
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            return digits.parse().ok();
        }
    }
    None
}

/// `SdkVersionInfo.getApiByPreviewName(name, false)`.
pub(super) fn api_by_preview_name(name: &str) -> Option<i64> {
    const CODE_NAMES: &[(u32, &str)] = &[
        (3, "Cupcake"), (4, "Donut"), (5, "Eclair"), (6, "Eclair"), (7, "Eclair"), (8, "Froyo"), (9, "Gingerbread"), (10, "Gingerbread"),
        (11, "Honeycomb"), (12, "Honeycomb"), (13, "Honeycomb"), (14, "IceCreamSandwich"), (15, "IceCreamSandwich"), (16, "Jelly Bean"),
        (17, "Jelly Bean"), (18, "Jelly Bean"), (19, "KitKat"), (20, "KitKat Wear"), (21, "Lollipop"), (22, "Lollipop"), (23, "Marshmallow"),
        (24, "Nougat"), (25, "Nougat"), (26, "Oreo"), (27, "Oreo"), (28, "Pie"), (29, "Q"), (30, "R"), (31, "S"), (32, "Sv2"), (33, "Tiramisu"),
        (34, "UpsideDownCake"), (35, "VanillaIceCream"), (36, "Baklava"), (37, "CinnamonBun"),
    ];
    let upper = if name.contains('_') {
        name.to_string()
    } else {
        // `camelCaseToUnderlines(name).toUpperCase()`.
        let mut s = String::new();
        let mut prev_upper = name.chars().next().is_some_and(|c| c.is_uppercase());
        for (i, c) in name.chars().enumerate() {
            let up = c.is_uppercase();
            if up && !prev_upper && i > 0 {
                s.push('_');
            }
            s.extend(c.to_lowercase());
            prev_upper = up;
        }
        s.to_uppercase()
    };
    let upper = upper.replace("KIT_KAT", "KITKAT");
    if let Some(v) = api_by_build_code(&upper) {
        return Some(v as i64);
    }
    for &(level, code) in CODE_NAMES {
        if code.eq_ignore_ascii_case(&upper) || code.eq_ignore_ascii_case(name) {
            return Some(level as i64);
        }
    }
    name.eq_ignore_ascii_case("KeyLimePie").then_some(19)
}

// ---------------------------------------------------------------------------------------------
// UnusedAttribute, NewApi, InlinedApi

/// Attributes that Android lint's `ApiDetector.visitAttribute` exempts from `UnusedAttribute` by
/// name. In lint 9.6 these are exactly `isBenignUnusedAttribute`'s fifteen, `RtlDetector`'s
/// `isRtlAttributeName` (the `…Start` / `…End` halves of its `ATTRIBUTES` pairs) and
/// `supportsRtl` (`tests/fixtures/lint-types/api/unused_attribute_benign` has each of them, and
/// `unused_attribute_reported` the names greenlight used to exempt besides, which lint reports).
/// `layout_width`, `layout_height` and `id`, which it exempts too, are of API level 1.
///
/// `fontFamily` (API level 16) is greenlight's own: in a project that depends on AppCompat lint
/// adds "Did you mean `app:fontFamily` ?" to the message, which greenlight cannot tell; left to
/// lint.
fn is_unused_attr_exempt(local: &str) -> bool {
    matches!(
        local,
        // `isBenignUnusedAttribute`
        "labelFor"
            | "importantForAutofill"
            | "layout_marginVertical"
            | "fullBackupContent"
            | "textIsSelectable"
            | "roundIcon"
            | "requestLegacyExternalStorage"
            | "foregroundServiceType"
            | "dataExtractionRules"
            | "autofilledHighlight"
            | "paddingVertical"
            | "layout_marginHorizontal"
            | "textAlignment"
            | "autofillHints"
            | "paddingHorizontal"
            // `RtlDetector.isRtlAttributeName`, and `supportsRtl`
            | "layout_alignParentStart"
            | "layout_alignParentEnd"
            | "layout_marginStart"
            | "layout_marginEnd"
            | "paddingStart"
            | "paddingEnd"
            | "drawableStart"
            | "drawableEnd"
            | "listPreferredItemPaddingStart"
            | "listPreferredItemPaddingEnd"
            | "layout_toStartOf"
            | "layout_toEndOf"
            | "layout_alignStart"
            | "layout_alignEnd"
            | "supportsRtl"
            // greenlight's: see above
            | "fontFamily"
    )
}

/// lint's `isAlreadyWarnedDrawableFile`: an attribute of API level 21 in a drawable whose element,
/// or one around it, is a `<ripple>`, `<vector>`, `<animated-vector>` or `<animated-selector>`
/// (which the drawable checks already report below API level 21).
/// lint's `ApiDetector.isAttributeOfGradientOrGradientItem`: the element is a `<gradient>` (by
/// its node name), or an `<item>` whose parent's local name is `gradient`.
fn is_attribute_of_gradient_or_gradient_item(f: &XmlFile, e: u32) -> bool {
    match f.name(e) {
        b"gradient" => true,
        b"item" => f.parent(e).is_some_and(|p| {
            let name = f.name(p);
            let local = name.iter().position(|&b| b == b':').map_or(name, |i| &name[i + 1..]);
            local == b"gradient"
        }),
        _ => false,
    }
}

fn is_already_warned_drawable(f: &XmlFile, e: u32, since: u32) -> bool {
    let folder = f.folder();
    if since != 21 || !(folder == "drawable" || folder.starts_with("drawable-")) {
        return false;
    }
    let mut cur = Some(e);
    while let Some(el) = cur {
        if matches!(f.name(el), b"ripple" | b"vector" | b"animated-vector" | b"animated-selector") {
            return true;
        }
        cur = f.parent(el);
    }
    false
}

/// Extract `-vNN` API level from a resource folder name (e.g., `"layout-v26"` -> `Some(26)`).
fn folder_api_level(folder: &str) -> Option<u32> {
    for part in folder.split('-').skip(1) {
        if let Some(rest) = part.strip_prefix('v') {
            if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
                return rest.parse::<u32>().ok();
            }
        }
    }
    None
}

/// Parse `tools:targetApi="26"` or `tools:targetApi="o"` / `"lollipop"`.
fn parse_target_api_attr(raw: &str) -> Option<u32> {
    let s = raw.trim();
    if let Ok(n) = s.parse::<u32>() {
        return Some(n);
    }
    api_by_preview_name(s).and_then(|v| u32::try_from(v).ok())
}

/// `UExpression.isUnconditionalReturn`: a `return` or `throw`, a block that ends in one, an `if`
/// whose branches both do, a `when` whose every case does, and a call of Kotlin's `error(…)` or
/// `TODO(…)`.
fn unconditionally_exits(f: &KtFile, node: u32) -> bool {
    let tree = f.tree;
    match tree.k(node) {
        K::Return | K::Throw => true,
        K::Block => tree.last_child(node).is_some_and(|last| unconditionally_exits(f, last)),
        K::Then | K::Else | K::Parenthesized => tree.first_child(node).is_some_and(|c| unconditionally_exits(f, c)),
        K::If => match (tree.child(node, K::Then), tree.child(node, K::Else)) {
            (Some(t), Some(e)) => unconditionally_exits(f, t) && unconditionally_exits(f, e),
            _ => false,
        },
        K::When => tree.children(node).filter(|&e| tree.k(e) == K::WhenEntry).all(|e| when_entry_body(f, e).is_some_and(|b| unconditionally_exits(f, b))),
        K::Call => matches!(callee_name(f, node), Some(b"error" | b"TODO")),
        _ => false,
    }
}

/// Whether a declaration is a member of an object literal (`UAnonymousClass`): the checks around
/// the object hold in it.
fn in_object_literal(f: &KtFile, member: u32) -> bool {
    f.tree.parent_of(member).and_then(|b| f.tree.parent_of(b)).is_some_and(|o| {
        f.tree.k(o) == K::ObjectDeclaration && f.tree.parent_of(o).is_some_and(|l| f.tree.k(l) == K::ObjectLiteral)
    })
}

/// The expression a `when` entry runs: what follows its conditions.
fn when_entry_body(f: &KtFile, entry: u32) -> Option<u32> {
    f.tree.last_child(entry).filter(|&b| !matches!(f.tree.k(b), K::WhenConditionExpr | K::WhenConditionInRange | K::WhenConditionIsPattern | K::WhenGuard))
}

/// What a constructor runs before `at`, an `init` block or a secondary constructor come through
/// from `child`: to UAST its body is the superclass's call, every `init` block and its own block in one.
fn initialized_before(f: &KtFile, at: u32, child: u32) -> Vec<u32> {
    let tree = f.tree;
    let Some(body) = tree.parent_of(at).filter(|&b| tree.k(b) == K::ClassBody) else { return Vec::new() };
    let Some(class) = tree.parent_of(body) else { return Vec::new() };
    match tree.k(at) {
        K::ClassInitializer => {}
        // The `init` blocks are in the primary constructor, else in each one that calls no other
        // of the class.
        K::SecondaryConstructor => {
            let to_this = tree.child(at, K::ConstructorDelegationCall).is_some_and(|d| f.tok(f.tok_range(d).start).kind == T::This);
            if to_this || tree.k(child) == K::ConstructorDelegationCall || tree.child(class, K::PrimaryConstructor).is_some() {
                return Vec::new();
            }
        }
        _ => return Vec::new(),
    }
    let supers = tree.child(class, K::SuperTypeList).into_iter().flat_map(|l| tree.children(l)).filter(|&s| tree.k(s) == K::SuperTypeCallEntry);
    supers.chain(tree.children(body).take_while(|&m| tree.k(at) != K::ClassInitializer || m != at).filter(|&m| tree.k(m) == K::ClassInitializer)).collect()
}

/// Every `if` and `when` that ends before `node`, however deep, in the outermost function,
/// accessor, initializer or property around it.
fn checks_before(f: &KtFile, node: u32) -> Vec<u32> {
    let tree = f.tree;
    // The outermost function, accessor, initializer or property around `node`.
    let mut top = None;
    let mut cur = tree.parent_of(node);
    while let Some(p) = cur {
        if matches!(tree.k(p), K::Fun | K::PropertyAccessor | K::SecondaryConstructor | K::ClassInitializer | K::Property | K::ScriptInitializer) {
            top = Some(p);
        }
        cur = tree.parent_of(p);
    }
    let Some(top) = top else { return Vec::new() };
    let mut before: Vec<u32> = Vec::new();
    let mut child = node;
    let mut cur = tree.parent_of(node);
    while let Some(p) = cur {
        let mut earlier: Vec<u32> = tree.children(p).take_while(|&s| s != child).collect();
        earlier.extend(initialized_before(f, p, child));
        earlier.reverse();
        // Depth first, in source order: every `if` and `when` of what comes before.
        while let Some(n) = earlier.pop() {
            if matches!(tree.k(n), K::If | K::When) {
                before.push(n);
            }
            let at = earlier.len();
            earlier.extend(tree.children(n));
            earlier[at..].reverse();
        }
        if p == top {
            break;
        }
        child = p;
        cur = tree.parent_of(p);
    }
    before
}

/// `VersionChecks.findPrecedingVersionCheckExitConstraints`: narrows `env` by every version check
/// before `node` that leaves when it fails (`if (SDK_INT < 26) return`, an `if` whose `else`
/// leaves, a `when` whose failing cases leave). lint walks up through every expression around
/// `node` (out of lambdas, local functions and local classes too, to the outermost function or
/// property) and, at each, looks at every `if` and `when` that ends before `node`, however deep
/// (`VersionCheckWithExitFinder`). `Err` when one of them cannot be decided.
fn preceding_exits(cx: &mut Cx, node: u32, env: &mut C) -> Result<(), ()> {
    let f = cx.f;
    let tree = f.tree;
    let mut narrow = |c: C| {
        if c.sdk == 0 && !c.is_empty() {
            *env = env.and(&c);
        }
    };
    for n in checks_before(f, node) {
        if tree.k(n) == K::If {
            let Some(cond) = tree.child(n, K::Condition).and_then(|c| tree.first_child(c)) else { continue };
            let leaves = |branch: K| tree.child(n, branch).is_some_and(|b| unconditionally_exits(f, b));
            let (then_leaves, else_leaves) = (leaves(K::Then), leaves(K::Else));
            if !then_leaves && !else_leaves {
                continue;
            }
            let Some(c) = cx.constraint(cond, None, 0)? else { continue };
            if then_leaves && c.neg {
                narrow(c.not());
            }
            if else_leaves {
                narrow(c);
            }
            continue;
        }
        // `visitSwitchExpression`: what is known after the `when`, from the cases that leave.
        let entries: Vec<u32> = tree.children(n).filter(|&x| tree.k(x) == K::WhenEntry).collect();
        if !entries.iter().any(|&e| when_entry_body(f, e).is_some_and(|b| unconditionally_exits(f, b))) {
            continue;
        }
        let subject = tree.children(n).find(|&x| tree.k(x) != K::WhenEntry);
        if subject.is_some_and(|s| tree.k(s) == K::Property) {
            return Err(());
        }
        let levels = match subject {
            Some(s) => {
                if cx.sdk_lookup(s, 0)? != Sdk::Yes {
                    continue;
                }
                true
            }
            None => false,
        };
        let (mut fallthrough, mut current): (Option<C>, Option<C>) = (None, None);
        for e in entries {
            if tree.child(e, K::WhenGuard).is_some() {
                return Err(());
            }
            let conds: Vec<u32> = tree.children(e).filter(|&x| matches!(tree.k(x), K::WhenConditionExpr | K::WhenConditionInRange | K::WhenConditionIsPattern)).collect();
            let leaves = when_entry_body(f, e).is_some_and(|b| unconditionally_exits(f, b));
            let case = cx.case_constraint(&conds, levels)?;
            if let Some(case) = &case {
                if leaves {
                    fallthrough = max_opt(Some(case.not()), fallthrough);
                }
                current = max_opt(Some(case.not()), current);
            }
            if conds.is_empty() && leaves {
                if let Some(c) = current.take() {
                    fallthrough = max_opt(fallthrough, Some(c.not()));
                }
                break;
            }
        }
        if let Some(c) = fallthrough {
            narrow(c);
        }
    }
    Ok(())
}

/// Compute the `(min_inclusive, max_exclusive)` API bounds guaranteed at `node` by enclosing
/// `if`/`when`/`&&`/`||` version checks, early-return `if` guards, and `@RequiresApi`/`@TargetApi`
/// (independent of module `minSdk`). Returns `None` if an unmodelled guard is present.
fn effective_bounds_at(f: &KtFile, node: u32) -> Option<(u32, Option<u32>)> {
    let mut cx = Cx { f, names: Vec::new(), full: false, codes: Vec::new() };
    let outer = cx.within(node).ok()?;
    let target = target_annotation(&mut cx, node).ok()?;
    if !cx.names.is_empty() || cx.full {
        return None;
    }
    let mut env = C::at_least(1);
    if let Some(o) = outer.filter(|o| o.sdk == 0) {
        if !o.is_empty() {
            env = env.and(&o);
        }
    }
    if let Some(t) = target {
        env = env.and(&C::at_least(t));
    }
    preceding_exits(&mut cx, node, &mut env).ok()?;
    if !cx.names.is_empty() || cx.full || env.is_empty() {
        return None;
    }
    let min_val = u32::try_from(env.iv.from_inclusive().max(1)).ok()?;
    let max_excl = if env.is_open_ended() { None } else { Some(env.iv.to_exclusive()) };
    Some((min_val, max_excl))
}

/// Compute the effective minimum API level guaranteed at `node` in `f` from `min_sdk`,
/// enclosing `if`/`when`/`&&`/`||` version checks, early-return `if` guards, and
/// `@RequiresApi`/`@TargetApi`. Returns `None` if an unmodelled guard is present (stay silent).
pub(super) fn effective_min_at(f: &KtFile, node: u32, min_sdk: u32) -> Option<u32> {
    let (guard_min, guard_max) = effective_bounds_at(f, node)?;
    let base = min_sdk.max(1);
    if guard_max.is_some_and(|u| u <= base) {
        return None;
    }
    Some(base.max(guard_min))
}

/// Whether `node` runs only from API level `api` up, as detectors outside lint ask it, each
/// question by itself: a version check around it (`VersionChecks.isWithinVersionCheckConditional`),
/// one before it that leaves (`isPrecededByVersionCheckExit`), or a `@RequiresApi` or
/// `@TargetApi` on any declaration around it, not only the nearest as in `effective_min_at`.
/// With `api` 0 any version check or annotation will do. The module's `minSdk` is not asked.
///
/// `None`: not certain. With `false` come the names (for `unsure_names`) lint would have looked
/// into had the project declared them, and the nodes read as a constant of `Build.VERSION_CODES` by
/// their name alone.
pub(super) fn guarded_at(f: &KtFile, node: u32, api: u32) -> Option<(bool, Vec<u8>, Vec<u32>)> {
    // lint goes by the name of the variable: a local `SDK_INT` is a version check too, a member not
    // always.
    let own = |n: u32| f.tree.k(n) == K::NameRef && f.text(n) == b"SDK_INT" && matches!(super::tile_service_activity::types::resolve_name_scoped(f, n, b"SDK_INT"), (super::tile_service_activity::types::Found::Decl(_), _));
    let outermost = std::iter::successors(Some(node), |&n| f.tree.parent_of(n)).take_while(|&n| f.tree.parent_of(n).is_some()).last();
    if outermost.is_some_and(|d| f.tree.descendants(d).any(own)) {
        return None;
    }
    let mut cx = Cx { f, names: Vec::new(), full: false, codes: Vec::new() };
    let covers = |c: &C| c.is_empty() || c.iv.from_inclusive() >= i64::from(api);
    let mut guarded = cx.within(node).ok()?.is_some_and(|c| covers(&c));
    let all = C::at_least(0);
    let mut env = all.clone();
    preceding_exits(&mut cx, node, &mut env).ok()?;
    guarded |= env.iv != all.iv && covers(&env);
    let mut at = Some(node);
    while let Some(n) = at {
        let mut from = target_annotation_on(&mut cx, n).ok()?;
        // An `init` block and a superclass's arguments are in the constructor to UAST.
        if matches!(f.tree.k(n), K::ClassInitializer | K::SuperTypeCallEntry) {
            let class = f.tree.parent_of(n).and_then(|l| f.tree.parent_of(l));
            if let Some(c) = class.and_then(|c| f.tree.child(c, K::PrimaryConstructor)) {
                from = from.max(target_annotation_on(&mut cx, c).ok()?);
            }
        }
        guarded |= from.is_some_and(|l| l >= api);
        at = f.tree.parent_of(n);
    }
    if cx.full {
        return None;
    }
    Some((guarded, cx.noted(), cx.codes))
}

/// The branches of the version checks before `node` that `unconditionally_exits` does not take for
/// leaving. lint does where one calls a function that returns `Nothing`, which takes types to tell:
/// a caller of `guarded_at` that has them asks here.
pub(super) fn staying_branches(f: &KtFile, node: u32) -> Vec<u32> {
    let tree = f.tree;
    let on_level = |cond: u32| {
        let mut cx = Cx { f, names: Vec::new(), full: false, codes: Vec::new() };
        !matches!(cx.constraint(cond, None, 0), Ok(None)) || !cx.names.is_empty()
    };
    let mut out = Vec::new();
    for n in checks_before(f, node) {
        if tree.k(n) == K::If {
            if tree.child(n, K::Condition).and_then(|c| tree.first_child(c)).is_some_and(on_level) {
                out.extend([K::Then, K::Else].into_iter().filter_map(|b| tree.child(n, b)));
            }
            continue;
        }
        let entries: Vec<u32> = tree.children(n).filter(|&x| tree.k(x) == K::WhenEntry).collect();
        let subject = tree.children(n).any(|x| tree.k(x) != K::WhenEntry);
        let on = |e: u32| tree.children(e).filter(|&c| tree.k(c) == K::WhenConditionExpr).filter_map(|c| tree.first_child(c)).any(on_level);
        if subject || entries.iter().any(|&e| on(e)) {
            out.extend(entries.iter().filter_map(|&e| when_entry_body(f, e)));
        }
    }
    out.retain(|&b| !unconditionally_exits(f, b));
    out
}

/// Compute the effective inclusive upper-bound API level guaranteed by enclosing `SDK_INT`
/// version checks around `node` (`VersionChecks.getOuterVersionCheckConstraint`), or `None` if
/// unbounded or an unmodelled guard is present.
pub(super) fn outer_max_at(f: &KtFile, node: u32) -> Option<u32> {
    let mut cx = Cx { f, names: Vec::new(), full: false, codes: Vec::new() };
    let outer = cx.within(node).ok()?;
    let target = target_annotation(&mut cx, node).ok()?;
    let mut env = C::at_least(1);
    if let Some(o) = outer.filter(|o| o.sdk == 0) {
        if !o.is_empty() {
            env = env.and(&o);
        }
    }
    if let Some(t) = target {
        env = env.and(&C::at_least(t));
    }
    preceding_exits(&mut cx, node, &mut env).ok()?;
    if !cx.names.is_empty() || cx.full || env.is_empty() || env.is_open_ended() {
        return None;
    }
    env.iv.to_exclusive().checked_sub(1)
}

pub(super) fn jvm_type_desc(t: &Ty) -> Option<String> {
    match t {
        Ty::Class { fq, args, .. } => match &**fq {
            "kotlin.Boolean" | "java.lang.Boolean" => Some("Z".to_string()),
            "kotlin.Byte" | "java.lang.Byte" => Some("B".to_string()),
            "kotlin.Char" | "java.lang.Character" => Some("C".to_string()),
            "kotlin.Short" | "java.lang.Short" => Some("S".to_string()),
            "kotlin.Int" | "java.lang.Integer" => Some("I".to_string()),
            "kotlin.Long" | "java.lang.Long" => Some("J".to_string()),
            "kotlin.Float" | "java.lang.Float" => Some("F".to_string()),
            "kotlin.Double" | "java.lang.Double" => Some("D".to_string()),
            "kotlin.Unit" => Some("V".to_string()),
            "kotlin.Any" => Some("Ljava/lang/Object;".to_string()),
            "kotlin.String" => Some("Ljava/lang/String;".to_string()),
            "kotlin.CharSequence" => Some("Ljava/lang/CharSequence;".to_string()),
            "kotlin.IntArray" => Some("[I".to_string()),
            "kotlin.LongArray" => Some("[J".to_string()),
            "kotlin.ByteArray" => Some("[B".to_string()),
            "kotlin.CharArray" => Some("[C".to_string()),
            "kotlin.ShortArray" => Some("[S".to_string()),
            "kotlin.FloatArray" => Some("[F".to_string()),
            "kotlin.DoubleArray" => Some("[D".to_string()),
            "kotlin.BooleanArray" => Some("[Z".to_string()),
            "kotlin.Array" => {
                let elem = args.first()?;
                Some(format!("[{}", jvm_type_desc(&elem.ty)?))
            }
            "kotlin.collections.List" | "kotlin.collections.MutableList" => Some("Ljava/util/List;".to_string()),
            "kotlin.collections.Set" | "kotlin.collections.MutableSet" => Some("Ljava/util/Set;".to_string()),
            "kotlin.collections.Map" | "kotlin.collections.MutableMap" => Some("Ljava/util/Map;".to_string()),
            "kotlin.collections.Collection" | "kotlin.collections.MutableCollection" => Some("Ljava/util/Collection;".to_string()),
            "kotlin.collections.Iterable" | "kotlin.collections.MutableIterable" => Some("Ljava/lang/Iterable;".to_string()),
            other => Some(format!("L{};", other.replace('.', "/"))),
        },
        _ => None,
    }
}

fn jvm_param_desc(params: &[crate::sem::SParam]) -> Option<String> {
    let mut s = String::from("(");
    for p in params {
        s.push_str(&jvm_type_desc(&p.ty)?);
    }
    s.push(')');
    Some(s)
}

/// API 35 JDK-21 methods whose names collide with Kotlin stdlib extensions (`isEmpty`, `reversed`,
/// `getFirst`, `getLast`, `removeFirst`, `removeLast`), where Kotlin compiles/desugars them safely.
fn is_kotlin_stdlib_api35_overlap(owner: &str, name: &str, since: u32) -> bool {
    if since < 35 {
        return false;
    }
    matches!(
        (owner, name),
        ("java.lang.CharSequence", "isEmpty")
            | ("java.util.List" | "java.util.Deque" | "java.util.ArrayList" | "java.util.LinkedList" | "java.util.LinkedHashSet" | "java.util.LinkedHashMap",
               "getFirst" | "getLast" | "removeFirst" | "removeLast" | "reversed")
    )
}

/// The methods D8 backports (`DesugaredMethodLookup.defaultDesugaredMethods`, R8's
/// `BackportedMethodList`): `owner#name(parameters)`, sorted. Written by
/// `tools/lint/d8-backports.py`. The Android Gradle plugin hands lint the list of the build's own
/// D8, which may be longer or shorter than this one, of lint's own copy.
const D8_BACKPORTS: &str = include_str!("d8_backports.txt");

/// `DesugaredMethodLookup.isDesugaredMethod` over lint's own list: whether D8 backports the
/// method `name` of `owner` with the JVM parameter descriptor `desc` (`(II)`). Class names are
/// compared with dots throughout, as lint's `compare` takes `.`, `/` and `$` for one another.
fn is_d8_backported(owner: &str, name: &str, desc: &str) -> bool {
    static ROWS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    let rows = ROWS.get_or_init(|| D8_BACKPORTS.lines().filter(|l| !l.is_empty()).collect());
    let key = format!("{owner}#{name}{desc}").replace(['/', '$'], ".");
    rows.binary_search(&key.as_str()).is_ok()
}

/// `ApiDetector.isBenignConstantUsage`: a use of a constant newer than the minSdkVersion that
/// lint lets pass, as the value is copied into the class file. Constants written to mean the
/// same on older platforms, and a constant that is a `when` case's value or in an `if`'s
/// condition (that branch is not taken where the constant means nothing). lint looks at the
/// nearest `when` case or `if` around the use, within its function: one that holds the use
/// elsewhere (a case's body, an `if`'s branch) ends the search.
fn is_benign_constant_usage(f: &KtFile, node: u32, owner: &str, name: &str) -> bool {
    match (owner, name) {
        ("android.view.ViewGroup.LayoutParams", "MATCH_PARENT")
        | ("android.widget.AbsListView", "CHOICE_MODE_NONE" | "CHOICE_MODE_MULTIPLE" | "CHOICE_MODE_SINGLE")
        | ("android.view.Gravity", "START" | "END")
        | ("android.app.PendingIntent", "FLAG_MUTABLE" | "FLAG_IMMUTABLE")
        | ("android.provider.MediaStore.MediaColumns", _) => return true,
        _ => {}
    }
    let tree = f.tree;
    let mut prev = node;
    let mut cur = tree.parent_of(node);
    while let Some(p) = cur {
        match tree.k(p) {
            K::WhenEntry => return matches!(tree.k(prev), K::WhenConditionExpr | K::WhenConditionInRange | K::WhenConditionIsPattern),
            K::If => return tree.k(prev) == K::Condition,
            // `a ?: b` is an `if` to lint (`if (tmp != null) tmp else b`): `b` is its branch.
            K::Binary if f.op_kind(p) == T::Elvis && tree.last_child(p) == Some(prev) => return false,
            // A method or a class ends the search; a local function is no method in UAST.
            K::Fun if !is_local_fun(f, p) => return false,
            K::PropertyAccessor | K::SecondaryConstructor | K::PrimaryConstructor | K::Class | K::ObjectDeclaration | K::File | K::Script => return false,
            _ => {}
        }
        prev = p;
        cur = tree.parent_of(p);
    }
    false
}

fn check_new_api_callee(api: &ApiDb, callee: &Callee, guard_min: u32) -> Option<Option<(u32, String, String)>> {
    let sig = &callee.sig;
    if sig.decl.is_some() {
        return Some(None);
    }
    match sig.kind {
        SigKind::Fun if sig.member => {}
        SigKind::Ctor => {}
        _ => return Some(None),
    }
    let owner = &*sig.owner;
    let class_info = match api.class(owner) {
        Some(c) => c,
        None => return Some(None),
    };
    let desc = jvm_param_desc(&sig.params)?;
    let info = match sig.kind {
        SigKind::Ctor => api.method(owner, "<init>", &desc).unwrap_or(class_info),
        SigKind::Fun => api.method(owner, &sig.name, &desc)?,
        SigKind::Prop => return Some(None),
    };
    if info.sdks.is_some() {
        return Some(None);
    }
    let since = info.since.major() as u32;
    if since <= guard_min {
        return Some(None);
    }
    if sig.kind == SigKind::Fun && is_kotlin_stdlib_api35_overlap(owner, &sig.name, since) {
        return Some(None);
    }
    // "Builtin R8 desugaring, such as rewriting compare calls": D8 backports the method, whatever
    // the minSdkVersion and without core library desugaring.
    if sig.kind == SigKind::Fun && is_d8_backported(owner, &sig.name, &desc) {
        return Some(None);
    }
    let target = match sig.kind {
        SigKind::Ctor => format!("{owner}()"),
        SigKind::Fun => format!("{owner}#{}", sig.name),
        SigKind::Prop => unreachable!(),
    };
    Some(Some((since, owner.to_string(), target)))
}

fn check_new_api_call(cx: &mut Typed, api: &ApiDb, call: u32, out: &mut Sink) {
    let f = cx.f;
    if cx.sem.call_cannot_be_api(call, api) {
        return;
    }
    // Check the callee against `ApiDb` with baseline min=1 before computing enclosing version guards
    // (`effective_bounds_at` walks ancestors/preceding exits and is only needed on `since > 1` hits).
    let Some(Some((since, owner, target))) = cx.for_all_callees(call, |_, callee| check_new_api_callee(api, callee, 1)) else {
        return;
    };
    let Some((guard_min, guard_max)) = effective_bounds_at(f, call) else { return };
    if since <= guard_min {
        return;
    }
    let max_bytes = guard_max.map(|u| u.to_string()).unwrap_or_default();
    out.fact(
        NEW_API_FACT,
        call,
        f.span(call).0,
        target.as_bytes(),
        owner.as_bytes(),
        max_bytes.as_bytes(),
        ((since as u64) << 32) | (guard_min as u64),
    );
}

fn check_inlined_api_field(cx: &mut Typed, api: &ApiDb, node: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let Some(recv) = tree.first_child(node) else { return };
    let Some(sel) = tree.last_child(node) else { return };
    if sel == recv || tree.k(sel) != K::NameRef {
        return;
    }
    let field_name = f.text_str(sel).trim_matches('`');
    // Cheap filter: Android SDK constants are UPPER_CASE or at least have a letter.
    if field_name.is_empty() {
        return;
    }
    let recv_text = f.text_str(recv).trim();
    let recv_simple = recv_text.rsplit('.').next().unwrap_or(recv_text).trim_matches('`');
    if !api.has_class_simple(recv_simple) && cx.imported(recv_simple.as_bytes()).is_none() && cx.sem.w.classifier(recv_text).is_none() {
        // Only a project typealias with a different simple name could still resolve to an ApiDb class.
        let is_local_alias = cx.sem.fs.decls.iter().any(|d| d.kind == crate::sem::stub::DeclKind::TypeAlias && &*d.name == recv_simple);
        if !is_local_alias {
            return;
        }
    }
    let owner = if cx.sem.class(recv_text).is_some() {
        recv_text.to_string()
    } else if tree.k(recv) == K::NameRef {
        match cx.sem.resolve_value(recv, recv_text.as_bytes()) {
            Val::Classifier(fq) => fq.to_string(),
            _ => return,
        }
    } else {
        return;
    };
    if owner == "android.os.Build.VERSION_CODES" || owner == "android.os.Build.VERSION_CODES_FULL" {
        return;
    }
    let Some(Cls::Lib(lib)) = cx.sem.class(&owner) else { return };
    let is_static_field = lib.members.iter().any(|m| {
        matches!(m.kind, CallableKind::Prop | CallableKind::JavaField)
            && &*m.name == field_name
            && (m.flags & crate::classpath::callable_flags::STATIC != 0 || lib.kind == ClassKind::Object)
    });
    if !is_static_field {
        return;
    }
    let Some(info) = api.field(&owner, field_name) else { return };
    if info.sdks.is_some() {
        return;
    }
    let since = info.since.major() as u32;
    let Some((guard_min, guard_max)) = effective_bounds_at(f, node) else { return };
    if since <= guard_min {
        return;
    }
    if is_benign_constant_usage(f, node, &owner, field_name) {
        return;
    }
    let target = format!("{owner}#{field_name}");
    let max_bytes = guard_max.map(|u| u.to_string()).unwrap_or_default();
    out.fact(
        INLINED_API_FACT,
        node,
        f.span(node).0,
        target.as_bytes(),
        b"",
        max_bytes.as_bytes(),
        ((since as u64) << 32) | (guard_min as u64),
    );
}

// ---------------------------------------------------------------------------------------------
// NioDesugaring (`ApiDetector.ApiVisitor.handleNioDesugaringSpecialCases`)

const BY_LIB_DESUGARING: &str = " by core library desugaring on API levels lower than 26";
const WITH_LIB_DESUGARING: &str = "With core library desugaring on API levels lower than 26, ";

fn nio_call_location_node(f: &KtFile, call: u32) -> u32 {
    if let Some(p) = f.tree.parent_of(call) {
        if matches!(f.tree.k(p), K::DotQualified | K::SafeQualified) && f.tree.last_child(p) == Some(call) {
            return p;
        }
    }
    call
}

fn check_nio_desugaring_call(cx: &mut Typed, call: u32, min_sdk: u32, out: &mut Sink) {
    if min_sdk >= 26 {
        return;
    }
    let f = cx.f;
    let Some(callee) = f.tree.first_child(call).filter(|&c| f.tree.k(c) == K::NameRef) else {
        return;
    };
    let cname = f.text_str(callee).trim_matches('`');
    // Fast pre-filter: only the `java.nio.*` methods/classes handled below can ever report.
    let may_be_nio = matches!(
        cname,
        "newWatchService"
            | "getUserPrincipalLookupService"
            | "getPosixFilePermissions"
            | "setPosixFilePermissions"
            | "createLink"
            | "createSymbolicLink"
            | "lookupPrincipalByName"
            | "lookupPrincipalByGroupName"
            | "fromString"
            | "asFileAttribute"
            | "open"
            | "size"
            | "truncate"
            | "force"
            | "lock"
            | "tryLock"
            | "read"
            | "write"
            | "close"
            | "isOpen"
            | "toString"
            | "AsynchronousFileChannel"
            | "UserPrincipalLookupService"
            | "PosixFilePermissions"
    ) || (cname == "copy" && {
        let s = f.text(call);
        crate::classpath::contains(s, b"ATOMIC_MOVE") || crate::classpath::contains(s, b"COPY_ATTRIBUTES")
    });
    if !may_be_nio {
        return;
    }
    let Some(Some((owner, method_name))) = cx.for_all_callees(call, |_, callee| {
        let sig = &callee.sig;
        if sig.decl.is_some() || !sig.owner.starts_with("java.nio.") {
            return Some(None);
        }
        Some(Some((sig.owner.to_string(), sig.name.to_string())))
    }) else {
        return;
    };
    let Some(effective_min) = effective_min_at(f, call, min_sdk) else { return };
    if effective_min >= 26 {
        return;
    }

    let loc_node = nio_call_location_node(f, call);
    let loc_off = f.span(loc_node).0;

    if owner == "java.nio.channels.AsynchronousFileChannel" {
        let msg = format!("Using `AsynchronousFileChannel` is not supported{BY_LIB_DESUGARING}");
        out.fact(NIO_FINDING, loc_node, loc_off, msg.as_bytes(), b"", b"", 0);
        return;
    }
    if method_name == "newWatchService" && owner == "java.nio.file.FileSystem" {
        let msg = format!("Using a `WatchService` is not supported{BY_LIB_DESUGARING}");
        out.fact(NIO_FINDING, loc_node, loc_off, msg.as_bytes(), b"", b"", 0);
        return;
    }
    if (method_name == "getUserPrincipalLookupService" && owner == "java.nio.file.FileSystem")
        || owner == "java.nio.file.attribute.UserPrincipalLookupService"
        || owner == "java.nio.file.attribute.PosixFilePermissions"
        || ((method_name == "getPosixFilePermissions" || method_name == "setPosixFilePermissions") && owner == "java.nio.file.Files")
    {
        let msg = format!("POSIX file features are not supported{BY_LIB_DESUGARING}");
        out.fact(NIO_FINDING, loc_node, loc_off, msg.as_bytes(), b"", b"", 0);
        return;
    }
    if owner == "java.nio.file.spi.FileSystemProvider" && (method_name == "createLink" || method_name == "createSymbolicLink") {
        let msg = format!("Creating links is not supported{BY_LIB_DESUGARING}");
        out.fact(NIO_FINDING, loc_node, loc_off, msg.as_bytes(), b"", b"", 0);
        return;
    }
    if method_name == "copy" && owner == "java.nio.file.Files" {
        for arg in value_args(f, call) {
            let Some(e) = arg_expression(f, arg) else { continue };
            let Some(field) = resolved_option_field_name(cx, e) else { continue };
            match field.as_str() {
                "ATOMIC_MOVE" => {
                    let msg = format!("{WITH_LIB_DESUGARING}file move with the `ATOMIC_MOVE` option uses file renaming. Linux does not guarantee renaming to be atomic, though it usually is, and the desugaring implementation will have the semantics of the OS.");
                    out.fact(NIO_FINDING, e, f.span(e).0, msg.as_bytes(), b"", b"", 1);
                }
                "COPY_ATTRIBUTES" => {
                    let msg = format!("{WITH_LIB_DESUGARING}file copy with the `COPY_ATTRIBUTES` option does not copy attributes, though it is usually not important to copy basic attributes");
                    out.fact(NIO_FINDING, e, f.span(e).0, msg.as_bytes(), b"", b"", 1);
                }
                _ => {}
            }
        }
        return;
    }
    if method_name == "open" && owner == "java.nio.channels.FileChannel" {
        for arg in value_args(f, call) {
            let Some(e) = arg_expression(f, arg) else { continue };
            let Some(field) = resolved_option_field_name(cx, e) else { continue };
            match field.as_str() {
                "SPARSE" => {
                    let msg = format!("Option `SPARSE` is ignored{BY_LIB_DESUGARING}");
                    out.fact(NIO_FINDING, e, f.span(e).0, msg.as_bytes(), b"", b"", 0);
                }
                "DELETE_ON_CLOSE" => {
                    let msg = format!("{WITH_LIB_DESUGARING}`DELETE_ON_CLOSE` is only partially supported; the file is only closed when FileChannel is closed");
                    out.fact(NIO_FINDING, e, f.span(e).0, msg.as_bytes(), b"", b"", 1);
                }
                _ => {}
            }
        }
    }
}

/// Resolve an enum-constant / static-field argument name (`StandardCopyOption.ATOMIC_MOVE`,
/// imported `ATOMIC_MOVE`, etc.), verifying that the expression resolves to a known type.
fn resolved_option_field_name(cx: &mut Typed, expr: u32) -> Option<String> {
    let f = cx.f;
    let tree = f.tree;
    let mut e = expr;
    while tree.k(e) == K::Parenthesized {
        e = tree.first_child(e)?;
    }
    let name = match tree.k(e) {
        K::DotQualified => {
            let (_, sel) = qualified_parts(f, e)?;
            if tree.k(sel) != K::NameRef {
                return None;
            }
            let ty = cx.sem.type_of(e);
            if matches!(ty, Ty::Unknown) {
                return None;
            }
            f.text_str(sel).trim_matches('`').to_string()
        }
        K::NameRef => {
            let raw = f.text_str(e).trim_matches('`');
            match cx.sem.resolve_value(e, raw.as_bytes()) {
                Val::EnumEntry(_) => raw.to_string(),
                _ => {
                    // Explicitly imported enum constant (`import java.nio.file.StandardCopyOption.ATOMIC_MOVE`).
                    let imp = imports(f).find(|i| !i.star && i.alias.unwrap_or_else(|| i.last()) == raw.as_bytes())?;
                    std::str::from_utf8(imp.last()).ok()?.to_string()
                }
            }
        }
        _ => return None,
    };
    Some(name)
}

fn check_nio_desugaring_catch(cx: &mut Typed, catch_node: u32, min_sdk: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    let Some(param_list) = tree.child(catch_node, K::ValueParameterList) else { return };
    let Some(param) = tree.child(param_list, K::ValueParameter) else { return };
    let Some(type_ref) = tree.child(param, K::TypeReference) else { return };
    let ty = cx.sem.type_of_ref(type_ref);
    if crate::sem::ty::fq_of(&ty) != Some("java.nio.file.NoSuchFileException") {
        return;
    }
    let Some(effective_min) = effective_min_at(f, catch_node, min_sdk) else { return };
    if effective_min >= 26 {
        return;
    }
    // Check whether the enclosing `try` also catches `java.io.IOException`.
    if let Some(try_node) = tree.parent_of(catch_node).filter(|&p| tree.k(p) == K::Try) {
        for sib in tree.children(try_node) {
            if tree.k(sib) != K::Catch {
                continue;
            }
            if let Some(pl) = tree.child(sib, K::ValueParameterList) {
                if let Some(vp) = tree.child(pl, K::ValueParameter) {
                    if let Some(tr) = tree.child(vp, K::TypeReference) {
                        let st = cx.sem.type_of_ref(tr);
                        if crate::sem::ty::fq_of(&st) == Some("java.io.IOException") {
                            return;
                        }
                    }
                }
            }
        }
    }
    out.fact(
        NIO_FINDING,
        type_ref,
        f.span(type_ref).0,
        b"When using core library desugaring on API levels lower than 26, file operations sometimes raise `java.io.FileNotFoundException` instead of `java.nio.file.NoSuchFileException` when a file is not found. They are both subclasses of `java.io.IOException`, so the issue can be mitigated by catching `java.io.IOException` instead.",
        b"",
        b"",
        0,
    );
}

/// Whether `owner` belongs to the standard `desugar_jdk_libs` core-library desugared APIs
/// (`java.time.*`, `java.util.stream.*`, `java.util.function.*`, `java.util.Optional*`, etc.).
fn is_core_lib_desugared_api(owner: &str) -> bool {
    owner.starts_with("java.time.")
        || owner.starts_with("java.util.stream.")
        || owner.starts_with("java.util.function.")
        || matches!(
            owner,
            "java.util.Optional"
                | "java.util.OptionalInt"
                | "java.util.OptionalLong"
                | "java.util.OptionalDouble"
                | "java.util.StringJoiner"
                | "java.util.DoubleSummaryStatistics"
                | "java.util.IntSummaryStatistics"
                | "java.util.LongSummaryStatistics"
                | "java.util.Comparator"
                | "java.util.Spliterator"
                | "java.util.Spliterators"
                | "java.util.Date"
                | "java.util.Calendar"
                | "java.util.TimeZone"
        )
}

/// Whether `module` enables Android core library desugaring (`desugar_jdk_libs*`): what the
/// model recorded of the configured build (`desugar`, which sees a convention plugin's setting
/// too), else what the module's own build script says.
fn module_has_core_lib_desugaring(p: &Project, module: u32) -> bool {
    let dir = if module == u32::MAX { "" } else { p.modules.get(module as usize).map(String::as_str).unwrap_or("") };
    if let Some(on) = p.model.as_deref().and_then(|m| m.find_module(dir)).and_then(|mm| mm.desugaring) {
        return on;
    }
    let base = if dir.is_empty() { p.root.clone() } else { p.root.join(dir) };
    let script = std::fs::read_to_string(base.join("build.gradle.kts"))
        .or_else(|_| std::fs::read_to_string(base.join("build.gradle")))
        .unwrap_or_default();
    if script_enables_core_lib_desugaring(&script) {
        return true;
    }
    if let Some(model) = p.model.as_deref() {
        if let Some(mm) = model.find_module(dir) {
            let has_art = mm
                .classpaths
                .iter()
                .flat_map(|(_, idxs)| idxs.iter())
                .filter_map(|&i| model.artifacts.get(i))
                .any(|a| a.coordinates.contains("desugar_jdk_libs"));
            if has_art {
                return true;
            }
        }
    }
    false
}

fn script_enables_core_lib_desugaring(script: &str) -> bool {
    script.lines().any(|line| {
        let code = line.split("//").next().unwrap_or("");
        for key in ["isCoreLibraryDesugaringEnabled", "coreLibraryDesugaringEnabled"] {
            let mut search = code;
            while let Some(pos) = search.find(key) {
                let prev_ok = pos == 0 || !search.as_bytes()[pos - 1].is_ascii_alphanumeric() && search.as_bytes()[pos - 1] != b'_';
                let after = &search[pos + key.len()..];
                if prev_ok {
                    let rest = after.trim_start();
                    let rest = rest.strip_prefix('=').unwrap_or(rest).trim_start();
                    if rest.starts_with("true") && rest[4..].bytes().next().is_none_or(|b| !b.is_ascii_alphanumeric() && b != b'_') {
                        return true;
                    }
                }
                search = after;
            }
        }
        false
    })
}

/// Whether `module` enables core library desugaring with `desugar_jdk_libs_nio` (from its
/// `build.gradle.kts` / `build.gradle`, version catalog, or `.greenlight/model`).
fn module_has_nio_desugaring(p: &Project, module: u32) -> bool {
    let dir = if module == u32::MAX { "" } else { p.modules.get(module as usize).map(String::as_str).unwrap_or("") };
    // The model's record of the configured build: whether desugaring is on, and with which library.
    if let Some(mm) = p.model.as_deref().and_then(|m| m.find_module(dir)) {
        if let Some(on) = mm.desugaring {
            return on && mm.desugaring_libs.iter().any(|l| l.contains("desugar_jdk_libs_nio"));
        }
    }
    let base = if dir.is_empty() { p.root.clone() } else { p.root.join(dir) };
    let script = std::fs::read_to_string(base.join("build.gradle.kts"))
        .or_else(|_| std::fs::read_to_string(base.join("build.gradle")))
        .unwrap_or_default();
    if script.is_empty() {
        return false;
    }
    if !script_enables_core_lib_desugaring(&script) {
        return false;
    }
    if script.contains("desugar_jdk_libs_nio") {
        return true;
    }
    if script.contains("coreLibraryDesugaring") {
        if let Some(model) = p.model.as_deref() {
            if let Some(mm) = model.find_module(dir) {
                let has_nio_art = mm
                    .classpaths
                    .iter()
                    .flat_map(|(_, idxs)| idxs.iter())
                    .filter_map(|&i| model.artifacts.get(i))
                    .any(|a| a.coordinates.contains("desugar_jdk_libs_nio"));
                if has_nio_art {
                    return true;
                }
            }
        }
        // Check version catalogs for a `desugar_jdk_libs_nio` library entry.
        if p.has_version_catalog {
            if let Ok(cat) = std::fs::read_to_string(p.root.join("gradle/libs.versions.toml")) {
                if cat.contains("desugar_jdk_libs_nio") {
                    return true;
                }
            }
        }
    }
    false
}
