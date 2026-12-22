//! Androidx work-runtime lint (WorkManagerIssueRegistry): the checks that ship inside the library's AAR (its `lint.jar`).
//!
//! Source: androidx `work/work-lint`, checked against work-runtime 2.12.0's `lint.jar`.
//! Issues:
//! - WorkerHasAPublicModifier (kotlin-syntactic)
//! - InvalidPeriodicWorkRequestInterval (kotlin-syntactic)
//! - BadConfigurationProvider (kotlin-semantic)
//! - IdleBatteryChargingConstraints (kotlin-semantic)
//! - RemoveWorkManagerInitializer (kotlin-semantic + manifest)
//! - SpecifyForegroundServiceType (kotlin-semantic + manifest)
//! - SpecifyJobSchedulerIdRange (kotlin-semantic)
//! - UseRxSetProgress2 (kotlin-semantic)
//!
//! `BadPeriodicWorkRequestEnqueue` remains in `UNPORTED`: `work-runtime 2.12.0`'s
//! `PeriodicEnqueueIssueDetector` locates its finding at the method called and not at the call
//! (`context.getLocation(method)`), so lint 9.6 reports each one, without a line, on
//! `WorkManager.class` in the library's `classes.jar` (from a Gradle build, in its cache of
//! transformed artifacts), a file outside the project.
//!
//! WorkerHasAPublicModifier: every class or object extending `androidx.work.ListenableWorker`
//! (`applicableSuperClasses`), not abstract and not an interface, that is not public on the JVM
//! (`private` or `protected`: a Kotlin `internal` class is public there), at its name, unless the
//! code calls `setWorkerFactory` on a `Configuration.Builder`. greenlight follows the superclass chain
//! through the project's own classes to the library's workers (`WORKERS`); a chain through
//! another library's class is not decided and not reported. It takes any `setWorkerFactory(…)`
//! call (or `workerFactory = …` assignment) anywhere in the project to be that one, so it reports
//! nothing then (lint's state is per module and per receiver type: a superset, never more than
//! lint reports).
//!
//! InvalidPeriodicWorkRequestInterval (`visitConstructor` of `PeriodicWorkRequest.Builder`): the
//! argument for `repeatInterval`, a `long` (with `repeatIntervalTimeUnit`, a `TimeUnit` constant)
//! or a `Duration` made by `Duration.ofNanos/ofMillis/ofSeconds/ofMinutes/ofHours/ofDays(n)`,
//! comes to less than 15 minutes (`TimeUnit.MINUTES.convert`: truncated), at the constructor
//! call. lint's `evaluate()` is reproduced for what greenlight can evaluate: an integer literal (a
//! Kotlin literal passed for a `long` is a `Long`), `-` before one, parentheses, and a `const val`
//! of this file whose initializer is one; anything else (another file's constant, arithmetic,
//! which lint evaluates as an `Int` and so leaves alone) is not decided. The overload is told by
//! the arguments: two of them is `Duration`; three or five is `long` when the interval is such a
//! constant and `Duration` when it is a `Duration.ofX(…)` call.
//!
//! Java sources are not parsed.

use super::androidx_appcompat::resolve_name;
use super::androidx_webkit::{encode_supertypes, qualified_name, Hierarchy, Kind};
use super::chrome_os_source::{call_start, visit_count};
use super::deprecated_since_api::qualified_call_offset;
use super::types::Typed;
use crate::rules::prelude::*;
use crate::sem::infer::{Qual, Val};
use crate::sem::stub::{flag, DeclId, DeclKind};
use crate::sem::{ty, Local, SigKind};
use crate::xml::XmlDoc;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

pub const IMPLEMENTED: bool = true;

pub static WORKER_HAS_A_PUBLIC_MODIFIER: RuleMeta = RuleMeta {
    id: "WorkerHasAPublicModifier",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static INVALID_PERIODIC_WORK_REQUEST_INTERVAL: RuleMeta = RuleMeta {
    id: "InvalidPeriodicWorkRequestInterval",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static BAD_CONFIGURATION_PROVIDER: RuleMeta = RuleMeta {
    id: "BadConfigurationProvider",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static IDLE_BATTERY_CHARGING_CONSTRAINTS: RuleMeta = RuleMeta {
    id: "IdleBatteryChargingConstraints",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMOVE_WORK_MANAGER_INITIALIZER: RuleMeta = RuleMeta {
    id: "RemoveWorkManagerInitializer",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static SPECIFY_FOREGROUND_SERVICE_TYPE: RuleMeta = RuleMeta {
    id: "SpecifyForegroundServiceType",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static SPECIFY_JOB_SCHEDULER_ID_RANGE: RuleMeta = RuleMeta {
    id: "SpecifyJobSchedulerIdRange",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static USE_RX_SET_PROGRESS_2: RuleMeta = RuleMeta {
    id: "UseRxSetProgress2",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[
    &WORKER_HAS_A_PUBLIC_MODIFIER,
    &INVALID_PERIODIC_WORK_REQUEST_INTERVAL,
    &BAD_CONFIGURATION_PROVIDER,
    &IDLE_BATTERY_CHARGING_CONSTRAINTS,
    &REMOVE_WORK_MANAGER_INITIALIZER,
    &SPECIFY_FOREGROUND_SERVICE_TYPE,
    &SPECIFY_JOB_SCHEDULER_ID_RANGE,
    &USE_RX_SET_PROGRESS_2,
];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[(
    "BadPeriodicWorkRequestEnqueue",
    "reported on no file of the project: work-runtime 2.12.0's detector (and androidx-main's) calls context.getLocation(method) and not getLocation(node), so lint 9.6 puts every finding, without a line, on work-runtime's classes.jar!/androidx/work/WorkManager.class (measured on the command line and in a Gradle build, where the path is in the Gradle home's transforms cache)",
)];

/// The work library's own `ListenableWorker` and its subclasses that users extend.
const WORKERS: &[&str] = &[
    "androidx.work.ListenableWorker",
    "androidx.work.Worker",
    "androidx.work.CoroutineWorker",
    "androidx.work.RxWorker",
    "androidx.work.rxjava3.RxWorker",
    "androidx.work.multiprocess.RemoteListenableWorker",
    "androidx.work.multiprocess.RemoteCoroutineWorker",
];

const INTERVAL_MSG: &str = "Interval duration for `PeriodicWorkRequest`s must be at least 15 minutes.";
const BAD_CONFIG_PROVIDER_MSG: &str = "Expected Application subtype to implement Configuration.Provider";
const IDLE_CHARGING_MSG: &str = "Constraints may not be met for some devices";
const REMOVE_WM_INIT_MSG: &str = "Remove androidx.work.WorkManagerInitializer from your AndroidManifest.xml when using on-demand initialization.";
const JOB_ID_RANGE_MSG: &str = "Specify a valid range of job id's for `WorkManager` to use.";
const RX_SET_PROGRESS_MSG: &str = "`setProgress` is deprecated. Use `setCompletableProgress` instead.";

const CLS_APPLICATION: &str = "android.app.Application";
const CLS_CONFIG_PROVIDER: &str = "androidx.work.Configuration.Provider";
const CLS_CONFIG_BUILDER: &str = "androidx.work.Configuration.Builder";
const CLS_CONSTRAINTS_BUILDER: &str = "androidx.work.Constraints.Builder";
const CLS_FOREGROUND_INFO: &str = "androidx.work.ForegroundInfo";
const CLS_JOB_SERVICE: &str = "android.app.job.JobService";
const CLS_SYSTEM_JOB_SERVICE: &str = "androidx.work.impl.background.systemjob.SystemJobService";
const CLS_RX_WORKER: &str = "androidx.work.RxWorker";
const CLS_SERVICE_INFO: &str = "android.content.pm.ServiceInfo";

const SERVICE_TYPE_MAPPING: &[(i32, &str)] = &[
    (1, "dataSync"),
    (2, "mediaPlayback"),
    (4, "phoneCall"),
    (8, "location"),
    (16, "connectedDevice"),
    (32, "mediaProjection"),
];

/// Facts. A class or object with supertypes: `a` its qualified name, `b` its supertypes
/// (`encode_supertypes`), `n` `CLASS_*` flags.
const CLASS: u16 = 1;
/// A `setWorkerFactory(…)` call or `workerFactory = …` assignment.
const SET_FACTORY: u16 = 2;
/// Semantic concrete class inheriting `Application` (bit 0) and/or `Configuration.Provider` (bit 1).
const APP_OR_PROVIDER: u16 = 3;
/// Manifest `<application>` initializer state for `RemoveWorkManagerInitializer`:
/// recorded at the location element (`<application>`, `<provider>`, or `<meta-data>`),
/// `n` bit 0 = `removedDefaultInitializer`, bit 1 = found provider/meta-data element.
const MANIFEST_WM_INIT: u16 = 4;
/// Manifest `<service android:name="...SystemForegroundService" android:foregroundServiceType="...">`:
/// `a` = raw `foregroundServiceType` attribute value.
const FG_MANIFEST_TYPES: u16 = 5;
/// Semantic `ForegroundInfo(id, notif, type)` call with evaluated `type > 0` in `n`.
const FG_CALL: u16 = 6;
/// Semantic `JobService` subclass (other than `JobService` / `SystemJobService`), at name offset.
const JOB_SERVICE: u16 = 7;
/// Semantic `Configuration.Builder.setJobSchedulerJobIdRange(...)` call.
const SET_JOB_ID_RANGE: u16 = 8;

/// Not public on the JVM: `private` or `protected`.
const CLASS_NOT_PUBLIC: u64 = 1;
/// Abstract or an interface: never reported.
const CLASS_EXEMPT: u64 = 2;
/// Unused here (no method is looked for).
const NO_METHOD: u64 = 1 << 40;

#[derive(Default)]
pub struct Check {
    classpath: Vec<PathBuf>,
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.classpath = cfg.classpath.to_vec();
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Class, K::ObjectDeclaration, K::Call, K::Binary]
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Manifest]
    }

    fn wants_xml_file(&self) -> bool {
        true
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        if f.kind != XmlKind::Manifest {
            return;
        }
        let check_init = out.is_enabled(&REMOVE_WORK_MANAGER_INITIALIZER);
        let check_fg = out.is_enabled(&SPECIFY_FOREGROUND_SERVICE_TYPE);
        if !check_init && !check_fg {
            return;
        }
        for e in 0..f.doc.elems.len() as u32 {
            match f.name(e) {
                b"application" if check_init => record_manifest_application(f, e, out),
                b"service" if check_fg => record_manifest_service(f, e, out),
                _ => {}
            }
        }
    }

    fn wants_sem_file(&self) -> bool {
        true
    }

    fn sem_file(&self, cx: &mut Typed, out: &mut Sink) {
        if self.classpath.is_empty() {
            return;
        }
        sem_check_file(cx, out);
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        match f.tree.k(n) {
            K::Class | K::ObjectDeclaration => class(f, n, out),
            K::Call => match callee_name(f, n) {
                Some(b"setWorkerFactory") => out.fact(SET_FACTORY, n, f.span(n).0, b"", b"", b"", 0),
                Some(b"Builder") => periodic_builder(f, n, out),
                _ => {}
            },
            _ => {
                // `builder.workerFactory = …`: UAST's call of the setter.
                if f.op_kind(n) == T::Eq {
                    if let Some(left) = f.tree.first_child(n) {
                        if matches!(f.tree.k(left), K::DotQualified | K::SafeQualified)
                            && f.tree.last_child(left).is_some_and(|s| f.tree.k(s) == K::NameRef && f.text(s) == b"workerFactory")
                        {
                            out.fact(SET_FACTORY, n, f.span(n).0, b"", b"", b"", 0);
                        }
                    }
                }
            }
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        finish_worker_public(p, out);
        if self.classpath.is_empty() {
            return;
        }
        if out.is_enabled(&BAD_CONFIGURATION_PROVIDER) {
            finish_bad_configuration_provider(p, out);
        }
        if out.is_enabled(&REMOVE_WORK_MANAGER_INITIALIZER) {
            finish_remove_work_manager_initializer(p, out);
        }
        if out.is_enabled(&SPECIFY_FOREGROUND_SERVICE_TYPE) {
            finish_specify_foreground_service_type(p, out);
        }
        if out.is_enabled(&SPECIFY_JOB_SCHEDULER_ID_RANGE) {
            finish_specify_job_scheduler_id_range(p, out);
        }
    }
}

fn finish_worker_public(p: &Project, out: &mut ProjectSink) {
    if !p.own(SET_FACTORY).is_empty() {
        return;
    }
    let classes = p.own(CLASS);
    let mut h = Hierarchy::new(p, classes, WORKERS, NO_METHOD);
    for (i, fact) in classes.iter().enumerate() {
        if fact.n & CLASS_NOT_PUBLIC == 0 || fact.n & CLASS_EXEMPT != 0 {
            continue;
        }
        let name = p.s(fact.a);
        if name.is_empty() || WORKERS.iter().any(|w| w.as_bytes() == name) {
            continue;
        }
        if let Kind::Sub { .. } = h.classify(i, 0) {
            out.report(&WORKER_HAS_A_PUBLIC_MODIFIER, fact, format!("{} needs to be public", String::from_utf8_lossy(name)));
        }
    }
}

fn class(f: &KtFile, n: u32, out: &mut Sink) {
    let Some(supers) = encode_supertypes(f, n, WORKERS) else { return };
    let Some(name) = f.name_node(n) else { return };
    let fq = qualified_name(f, n);
    if fq.is_empty() {
        return;
    }
    let mut flags = 0;
    if f.has_modifier(n, Soft::Private) || f.has_modifier(n, Soft::Protected) {
        flags |= CLASS_NOT_PUBLIC;
    }
    if f.tree.k(n) == K::Class && (is_interface(f, n) || f.has_modifier(n, Soft::Abstract) || f.has_modifier(n, Soft::Sealed)) {
        flags |= CLASS_EXEMPT;
    }
    out.fact(CLASS, n, f.span(name).0, &fq, &supers, b"", flags);
}

// --- InvalidPeriodicWorkRequestIntervalDetector ------------------------------------------------

/// `PeriodicWorkRequest.Builder(…)`, `androidx.work.PeriodicWorkRequest.Builder(…)`, or
/// `Builder(…)` imported from there.
fn is_periodic_builder(f: &KtFile, call: u32) -> bool {
    match f.tree.parent_of(call) {
        Some(q) if f.tree.k(q) == K::DotQualified && f.tree.last_child(q) == Some(call) => {
            let Some(recv) = f.tree.first_child(q) else { return false };
            match f.tree.k(recv) {
                K::NameRef => {
                    let r = f.text(recv);
                    r == b"PeriodicWorkRequest" && refers_to(f, r, "androidx.work.PeriodicWorkRequest")
                }
                K::DotQualified => f.text(recv) == b"androidx.work.PeriodicWorkRequest",
                _ => false,
            }
        }
        Some(q) if f.tree.k(q) == K::SafeQualified && f.tree.last_child(q) == Some(call) => false,
        _ => refers_to(f, b"Builder", "androidx.work.PeriodicWorkRequest.Builder"),
    }
}

fn periodic_builder(f: &KtFile, call: u32, out: &mut Sink) {
    if !is_periodic_builder(f, call) {
        return;
    }
    let args: Vec<u32> = value_args(f, call).collect();
    if args.len() < 2 || f.tree.children(call).any(|c| f.tree.k(c) == K::LambdaArgument) {
        return;
    }
    // Each argument's parameter: by name, or by position in the overload.
    let named = |name: &[u8]| -> Option<u32> {
        args.iter().copied().find(|&a| f.tree.child(a, K::ValueArgumentName).is_some_and(|nm| f.text(nm) == name)).and_then(|a| arg_expression(f, a))
    };
    let positional = |i: usize| -> Option<u32> { args.get(i).copied().filter(|&a| !is_named_arg(f, a)).and_then(|a| arg_expression(f, a)) };
    let Some(interval) = named(b"repeatInterval").or_else(|| positional(1)) else { return };
    let interval = deparenthesize(f, interval);
    let minutes = if let Some(value) = evaluate_long(f, interval) {
        // The `long` overloads: (Class/KClass, long, TimeUnit[, long, TimeUnit]).
        if args.len() != 3 && args.len() != 5 {
            return;
        }
        let Some(unit) = named(b"repeatIntervalTimeUnit").or_else(|| positional(2)) else { return };
        let Some(unit) = time_unit(f, deparenthesize(f, unit)) else { return };
        to_minutes(value, unit)
    } else if let Some((unit, value)) = duration_call(f, interval) {
        // The `Duration` overloads: (Class/KClass, Duration[, Duration]).
        if args.len() != 2 && args.len() != 3 {
            return;
        }
        let unit = match unit {
            b"ofNanos" => b"NANOSECONDS".as_slice(),
            b"ofMillis" => b"MILLISECONDS",
            b"ofSeconds" => b"SECONDS",
            b"ofMinutes" => b"MINUTES",
            b"ofHours" => b"HOURS",
            b"ofDays" => b"DAYS",
            _ => return,
        };
        let Some(value) = value else { return };
        to_minutes(value, unit)
    } else {
        return;
    };
    let Some(minutes) = minutes else { return };
    if minutes < 15 {
        let Some(k) = visit_count(f, call) else { return };
        for _ in 0..k {
            out.report(&INVALID_PERIODIC_WORK_REQUEST_INTERVAL, call, call_start(f, call), INTERVAL_MSG);
        }
    }
}

/// `TimeUnit.MINUTES.convert(value, unit)`: truncated toward zero, saturated.
fn to_minutes(value: i64, unit: &[u8]) -> Option<i64> {
    Some(match unit {
        b"NANOSECONDS" => value / 60_000_000_000,
        b"MICROSECONDS" => value / 60_000_000,
        b"MILLISECONDS" => value / 60_000,
        b"SECONDS" => value / 60,
        b"MINUTES" => value,
        b"HOURS" => value.saturating_mul(60),
        b"DAYS" => value.saturating_mul(1440),
        _ => return None,
    })
}

/// A `java.util.concurrent.TimeUnit` constant: `TimeUnit.X`, fully qualified, or `X` imported.
fn time_unit<'a>(f: &KtFile<'a>, e: u32) -> Option<&'a [u8]> {
    match f.tree.k(e) {
        K::DotQualified => {
            let (recv, sel) = qualified_parts(f, e)?;
            if f.tree.k(sel) != K::NameRef {
                return None;
            }
            let ok = match f.tree.k(recv) {
                K::NameRef => f.text(recv) == b"TimeUnit" && refers_to(f, b"TimeUnit", "java.util.concurrent.TimeUnit"),
                K::DotQualified => f.text(recv) == b"java.util.concurrent.TimeUnit",
                _ => false,
            };
            ok.then(|| f.text(sel))
        }
        K::NameRef => {
            let name = f.text(e);
            let path = imported(f, name)?;
            (path.strip_prefix(b"java.util.concurrent.TimeUnit.") == Some(name)).then_some(name)
        }
        _ => None,
    }
}

/// `Duration.ofX(n)` (or `java.time.Duration.ofX(n)`, or `ofX(n)` imported from it): the method's
/// name and its argument's value, if greenlight can evaluate it.
fn duration_call<'a>(f: &KtFile<'a>, e: u32) -> Option<(&'a [u8], Option<i64>)> {
    let call = match f.tree.k(e) {
        K::Call => {
            let name = callee_name(f, e)?;
            let path = imported(f, name)?;
            if path.strip_prefix(b"java.time.Duration.") != Some(name) {
                return None;
            }
            e
        }
        K::DotQualified => {
            let (recv, sel) = qualified_parts(f, e)?;
            let ok = match f.tree.k(recv) {
                K::NameRef => f.text(recv) == b"Duration" && refers_to(f, b"Duration", "java.time.Duration"),
                K::DotQualified => f.text(recv) == b"java.time.Duration",
                _ => false,
            };
            if !ok || f.tree.k(sel) != K::Call {
                return None;
            }
            sel
        }
        _ => return None,
    };
    let name = callee_name(f, call)?;
    let value = value_args(f, call).next().and_then(|a| arg_expression(f, a)).and_then(|a| evaluate_long(f, deparenthesize(f, a)));
    Some((name, value))
}

/// lint's `evaluate()` of an argument for a `long` parameter, taken `as? Long`: what greenlight can
/// evaluate is integer literals, `-`, `+ - * / %` and parentheses, and a `const val` of this
/// file. Kotlin's types decide: a literal (or `-literal`) standing for the whole argument is a
/// `Long` (its expected type); inside arithmetic it is an `Int` unless it has an `L` or does not
/// fit, and an `Int` result is not a `Long` (measured: `5 * 2` is not reported, `14 * 60 * 1000 *
/// 1000L` is).
fn evaluate_long(f: &KtFile, e: u32) -> Option<i64> {
    match evaluate(f, e, true)? {
        (v, true) => Some(v),
        _ => None,
    }
}

/// The value and whether it is a `Long` (else an `Int`, kept in `i32` range).
fn evaluate(f: &KtFile, e: u32, whole: bool) -> Option<(i64, bool)> {
    let e = deparenthesize(f, e);
    match f.tree.k(e) {
        K::IntConst => {
            let (v, long) = parse_int(f.text(e))?;
            Some((v, long || whole))
        }
        K::Prefix if matches!(f.op_kind(e), T::Minus | T::Plus) => {
            let inner = f.tree.last_child(e)?;
            let (v, long) = evaluate(f, inner, false)?;
            let v = if f.op_kind(e) == T::Minus { v.wrapping_neg() } else { v };
            let literal = f.tree.k(deparenthesize(f, inner)) == K::IntConst;
            Some(if long { (v, true) } else if whole && literal { (v, true) } else { (v as i32 as i64, false) })
        }
        K::Binary => {
            let op = f.op_kind(e);
            if !matches!(op, T::Plus | T::Minus | T::Mul | T::Div | T::Perc) {
                return None;
            }
            let l = f.tree.first_child(e)?;
            let r = f.tree.last_child(e)?;
            let (a, la) = evaluate(f, l, false)?;
            let (b, lb) = evaluate(f, r, false)?;
            let long = la || lb;
            let v = if long {
                match op {
                    T::Plus => a.wrapping_add(b),
                    T::Minus => a.wrapping_sub(b),
                    T::Mul => a.wrapping_mul(b),
                    T::Div => a.checked_div(b)?,
                    _ => a.checked_rem(b)?,
                }
            } else {
                let (a, b) = (a as i32, b as i32);
                (match op {
                    T::Plus => a.wrapping_add(b),
                    T::Minus => a.wrapping_sub(b),
                    T::Mul => a.wrapping_mul(b),
                    T::Div => a.checked_div(b)?,
                    _ => a.checked_rem(b)?,
                }) as i64
            };
            Some((v, long))
        }
        K::NameRef => {
            let name = f.text(e);
            // Not a local or member of this name (`resolve_name`), but a top-level `const val`.
            if resolve_name(f, e).is_some() || imported(f, name).is_some() {
                return None;
            }
            let decl = f.tree.children(0).find(|&d| f.tree.k(d) == K::Property && f.name(d) == Some(name) && f.has_modifier(d, Soft::Const))?;
            let declared_long = match declared_type(f, decl) {
                Some(t) => match f.text(t) {
                    b"Long" => true,
                    b"Int" => false,
                    _ => return None,
                },
                None => false,
            };
            let (v, long) = evaluate(f, initializer(f, decl)?, declared_long)?;
            Some((v, long))
        }
        _ => None,
    }
}

/// A Kotlin integer literal: decimal, `0x`, `0b`, `_` separators, an `L` suffix (no `u`).
/// Its value and whether it is a `Long` by itself (an `L`, or too large for an `Int`).
fn parse_int(text: &[u8]) -> Option<(i64, bool)> {
    let long = text.ends_with(b"L");
    let t = text.strip_suffix(b"L").unwrap_or(text);
    if t.iter().any(|&b| b == b'u' || b == b'U') {
        return None;
    }
    let digits: Vec<u8> = t.iter().copied().filter(|&b| b != b'_').collect();
    let s = std::str::from_utf8(&digits).ok()?;
    let v = if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        i64::from_str_radix(h, 16).ok()?
    } else if let Some(b) = s.strip_prefix("0b").or_else(|| s.strip_prefix("0B")) {
        i64::from_str_radix(b, 2).ok()?
    } else {
        s.parse::<i64>().ok()?
    };
    Some((v, long || v > i32::MAX as i64))
}

// --- Manifest scanners (RemoveWorkManagerInitializer & SpecifyForegroundServiceType) -----------

fn xml_descendants(f: &XmlFile, root: u32) -> Vec<u32> {
    fn walk(f: &XmlFile, e: u32, out: &mut Vec<u32>) {
        for c in f.children(e) {
            out.push(c);
            walk(f, c, out);
        }
    }
    let mut out = Vec::new();
    walk(f, root, &mut out);
    out
}

fn record_manifest_application(f: &XmlFile, app: u32, out: &mut Sink) {
    let desc = xml_descendants(f, app);
    let mut loc = app;
    let mut found_child = false;
    let mut removed = false;

    if let Some(&prov) = desc.iter().find(|&&e| {
        f.name(e) == b"provider"
            && f.attr_uri(e, ANDROID_URI, b"name").is_some_and(|a| f.value(a).as_ref() == b"androidx.startup.InitializationProvider")
    }) {
        loc = prov;
        found_child = true;
        if f.attr_uri(prov, TOOLS_URI, b"node").is_some_and(|a| f.value(a).as_ref() == b"remove") {
            removed = true;
        }
    }

    if !removed {
        if let Some(&meta) = desc.iter().find(|&&e| {
            f.name(e) == b"meta-data"
                && f.attr_uri(e, ANDROID_URI, b"name").is_some_and(|a| f.value(a).as_ref() == b"androidx.work.WorkManagerInitializer")
        }) {
            loc = meta;
            found_child = true;
            if f.attr_uri(meta, TOOLS_URI, b"node").is_some_and(|a| f.value(a).as_ref() == b"remove") {
                removed = true;
            }
        }
    }

    let flags = (removed as u64) | ((found_child as u64) << 1);
    out.fact(MANIFEST_WM_INIT, loc, f.elem(loc).start, b"", b"", b"", flags);
}

fn record_manifest_service(f: &XmlFile, svc: u32, out: &mut Sink) {
    let Some(name_a) = f.attr_uri(svc, ANDROID_URI, b"name") else { return };
    if f.value(name_a).as_ref() != b"androidx.work.impl.foreground.SystemForegroundService" {
        return;
    }
    let Some(fg_a) = f.attr_uri(svc, ANDROID_URI, b"foregroundServiceType") else { return };
    let val = f.value(fg_a);
    if !val.is_empty() {
        out.fact(FG_MANIFEST_TYPES, svc, f.elem(svc).start, &val, b"", b"", 0);
    }
}

/// Scans an external/AAR manifest XML buffer (e.g. from `.greenlight/model` `module_manifests`)
/// for `SystemForegroundService` `foregroundServiceType` attributes and `InitializationProvider` /
/// `WorkManagerInitializer` `tools:node="remove"` entries.
fn scan_model_manifest_bytes(src: &[u8], fg_types: &mut HashSet<String>, removed_init: &mut bool) {
    let mut doc = XmlDoc::default();
    doc.parse(src);
    let f = XmlFile { path: "", src, doc: &doc, kind: XmlKind::Manifest };
    for e in 0..doc.elems.len() as u32 {
        match f.name(e) {
            b"service" => {
                if f.attr_uri(e, ANDROID_URI, b"name").is_some_and(|a| f.value(a).as_ref() == b"androidx.work.impl.foreground.SystemForegroundService") {
                    if let Some(fg_a) = f.attr_uri(e, ANDROID_URI, b"foregroundServiceType") {
                        for part in String::from_utf8_lossy(&f.value(fg_a)).split('|') {
                            let part = part.trim();
                            if !part.is_empty() {
                                fg_types.insert(part.to_string());
                            }
                        }
                    }
                }
            }
            b"provider" => {
                if f.attr_uri(e, ANDROID_URI, b"name").is_some_and(|a| f.value(a).as_ref() == b"androidx.startup.InitializationProvider")
                    && f.attr_uri(e, TOOLS_URI, b"node").is_some_and(|a| f.value(a).as_ref() == b"remove")
                {
                    *removed_init = true;
                }
            }
            b"meta-data" => {
                if f.attr_uri(e, ANDROID_URI, b"name").is_some_and(|a| f.value(a).as_ref() == b"androidx.work.WorkManagerInitializer")
                    && f.attr_uri(e, TOOLS_URI, b"node").is_some_and(|a| f.value(a).as_ref() == b"remove")
                {
                    *removed_init = true;
                }
            }
            _ => {}
        }
    }
}

// --- Semantic file pass ------------------------------------------------------------------------

fn unquote(b: &[u8]) -> &[u8] {
    if b.len() >= 2 && b[0] == b'`' && b[b.len() - 1] == b'`' {
        &b[1..b.len() - 1]
    } else {
        b
    }
}

fn sem_check_file(cx: &mut Typed, out: &mut Sink) {
    let want_bad_cfg = out.is_enabled(&BAD_CONFIGURATION_PROVIDER);
    let want_rm_init = out.is_enabled(&REMOVE_WORK_MANAGER_INITIALIZER);
    let want_job_id = out.is_enabled(&SPECIFY_JOB_SCHEDULER_ID_RANGE);
    let want_idle = out.is_enabled(&IDLE_BATTERY_CHARGING_CONSTRAINTS);
    let want_fg = out.is_enabled(&SPECIFY_FOREGROUND_SERVICE_TYPE);
    let want_rx = out.is_enabled(&USE_RX_SET_PROGRESS_2);

    if !want_bad_cfg && !want_rm_init && !want_job_id && !want_idle && !want_fg && !want_rx {
        return;
    }

    let is_test = cx.is_test_source();

    // 1. Class-hierarchy facts (`BadConfigurationProvider`, `RemoveWorkManagerInitializer`,
    //    `SpecifyJobSchedulerIdRange`).
    if !is_test && (want_bad_cfg || want_rm_init || want_job_id) {
        let decls: Vec<(u32, DeclKind, u32, Box<str>)> = cx
            .sem
            .fs
            .decls
            .iter()
            .filter(|d| matches!(d.kind, DeclKind::Class | DeclKind::Object | DeclKind::Companion) && !d.fq.is_empty())
            .map(|d| (d.node, d.kind, d.flags, d.fq.clone()))
            .collect();
        for (node, _kind, flags, fq) in decls {
            let lin = cx.sem.lin(&fq);
            if want_bad_cfg || want_rm_init {
                let is_abstract = flags & (flag::ABSTRACT | flag::SEALED) != 0;
                if !is_abstract && fq.as_ref() != CLS_APPLICATION && fq.as_ref() != CLS_CONFIG_PROVIDER {
                    let is_app = lin.items.iter().any(|t| ty::fq_of(t) == Some(CLS_APPLICATION));
                    let is_prov = lin.items.iter().any(|t| ty::fq_of(t) == Some(CLS_CONFIG_PROVIDER));
                    if is_app || is_prov {
                        let bits = (is_app as u64) | ((is_prov as u64) << 1);
                        out.fact(APP_OR_PROVIDER, node, cx.f.span(node).0, fq.as_bytes(), b"", b"", bits);
                    }
                }
            }
            if want_job_id && fq.as_ref() != CLS_JOB_SERVICE && fq.as_ref() != CLS_SYSTEM_JOB_SERVICE {
                if lin.items.iter().any(|t| ty::fq_of(t) == Some(CLS_JOB_SERVICE)) {
                    let name_off = cx.f.name_node(node).map_or_else(|| cx.f.span(node).0, |nm| cx.f.span(nm).0);
                    out.fact(JOB_SERVICE, node, name_off, fq.as_bytes(), b"", b"", 0);
                }
            }
        }
    }

    // 2. Call-site checks (`UseRxSetProgress2`, `IdleBatteryChargingConstraints`,
    //    `SpecifyForegroundServiceType`, `SpecifyJobSchedulerIdRange`).
    let f = cx.f;
    let tree = f.tree;

    for call in 0..tree.len() {
        if tree.k(call) != K::Call {
            continue;
        }
        let Some(raw) = callee_name(f, call) else { continue };
        match unquote(raw) {
            b"setProgress" if want_rx => {
                if is_member_in_class(cx, call, CLS_RX_WORKER) {
                    out.report(&USE_RX_SET_PROGRESS_2, call, qualified_call_offset(f, call), RX_SET_PROGRESS_MSG);
                }
            }
            b"setRequiresDeviceIdle" if want_idle => {
                check_idle_battery_charging(cx, call, out);
            }
            b"ForegroundInfo" if want_fg => {
                check_foreground_info_ctor(cx, call, out);
            }
            b"setJobSchedulerJobIdRange" if want_job_id => {
                if is_member_in_class(cx, call, CLS_CONFIG_BUILDER) {
                    out.fact(SET_JOB_ID_RANGE, call, f.span(call).0, b"", b"", b"", 0);
                }
            }
            _ => {}
        }
    }
}

fn is_member_in_class(cx: &mut Typed, call: u32, owner: &str) -> bool {
    cx.for_all_callees(call, |_, c| Some(c.sig.member && c.sig.owner.as_ref() == owner)) == Some(true)
}

// --- IdleBatteryChargingConstraints ------------------------------------------------------------

fn check_idle_battery_charging(cx: &mut Typed, idle_call: u32, out: &mut Sink) {
    let f = cx.f;
    let tree = f.tree;
    if !is_member_in_class(cx, idle_call, CLS_CONSTRAINTS_BUILDER) {
        return;
    }
    if !is_first_arg_true(cx, idle_call) {
        return;
    }
    let idle_ident = identifier_name(f, idle_call);
    let Some(block) = tree
        .ancestor(idle_call, &[K::Block])
        .or_else(|| tree.ancestor(idle_call, &[K::Fun, K::PropertyAccessor, K::Property]))
    else {
        return;
    };
    let mut reported = false;
    visit_idle_block(cx, block, idle_ident, &mut reported, out);
}

/// Walks `node` in UAST order matching `IdleBatteryChargingConstraintsDetector`'s visitor:
/// `visitCallExpression` always returns `true`, so arguments and trailing lambdas of calls
/// (such as `apply { ... }`) are not descended into from an outer block.
fn visit_idle_block(cx: &mut Typed, node: u32, idle_ident: Option<&[u8]>, reported: &mut bool, out: &mut Sink) {
    if *reported {
        return;
    }
    let f = cx.f;
    let tree = f.tree;
    if tree.k(node) == K::Call {
        if callee_name(f, node).map(unquote) == Some(b"setRequiresCharging")
            && is_first_arg_true(cx, node)
            && identifier_name(f, node) == idle_ident
            && is_constraints_builder_receiver(cx, node)
        {
            *reported = true;
            out.report(&IDLE_BATTERY_CHARGING_CONSTRAINTS, node, qualified_call_offset(f, node), IDLE_CHARGING_MSG);
        }
        return;
    }
    for c in tree.children(node) {
        visit_idle_block(cx, c, idle_ident, reported, out);
        if *reported {
            return;
        }
    }
}

fn is_first_arg_true(cx: &mut Typed, call: u32) -> bool {
    let f = cx.f;
    let Some(first_arg) = value_args(f, call).next() else { return false };
    let Some(expr) = arg_expression(f, first_arg) else { return false };
    eval_bool(cx, expr, 0) == Some(true)
}

/// Port of `IdleBatteryChargingConstraintsDetector.identifierName(call)`:
/// walks down `UQualifiedReferenceExpression.receiver` skipping parens until reaching a
/// `USimpleNameReferenceExpression` (or returns `None` when there is no explicit receiver or the
/// root receiver is not a simple name reference).
fn identifier_name<'a>(f: &KtFile<'a>, call: u32) -> Option<&'a [u8]> {
    let tree = f.tree;
    let parent = tree.parent_of(call)?;
    if !matches!(tree.k(parent), K::DotQualified | K::SafeQualified) || tree.last_child(parent) != Some(call) {
        return None;
    }
    let mut recv = deparenthesize(f, tree.first_child(parent)?);
    while matches!(tree.k(recv), K::DotQualified | K::SafeQualified) {
        let first = tree.first_child(recv)?;
        recv = deparenthesize(f, first);
    }
    (tree.k(recv) == K::NameRef).then(|| unquote(f.text(recv)))
}

fn is_constraints_builder_receiver(cx: &mut Typed, call: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    if let Some(parent) = tree.parent_of(call) {
        if matches!(tree.k(parent), K::DotQualified | K::SafeQualified) && tree.last_child(parent) == Some(call) {
            if let Some(recv) = tree.first_child(parent).filter(|&r| r != call) {
                let rty = cx.sem.type_of(recv);
                return ty::fq_of(&rty) == Some(CLS_CONSTRAINTS_BUILDER);
            }
        }
    }
    is_member_in_class(cx, call, CLS_CONSTRAINTS_BUILDER)
}

fn eval_bool(cx: &mut Typed, expr: u32, depth: u8) -> Option<bool> {
    if depth > 8 {
        return None;
    }
    let f = cx.f;
    let e = deparenthesize(f, expr);
    match f.tree.k(e) {
        K::BoolConst => match f.text(e) {
            b"true" => Some(true),
            b"false" => Some(false),
            _ => None,
        },
        K::Prefix if f.op_kind(e) == T::Excl => {
            let inner = f.tree.last_child(e)?;
            Some(!eval_bool(cx, inner, depth + 1)?)
        }
        K::Binary => {
            let l = f.tree.first_child(e)?;
            let r = f.tree.last_child(e)?;
            match f.op_kind(e) {
                T::AndAnd => Some(eval_bool(cx, l, depth + 1)? && eval_bool(cx, r, depth + 1)?),
                T::OrOr => Some(eval_bool(cx, l, depth + 1)? || eval_bool(cx, r, depth + 1)?),
                T::EqEq => Some(eval_bool(cx, l, depth + 1)? == eval_bool(cx, r, depth + 1)?),
                T::ExclEq => Some(eval_bool(cx, l, depth + 1)? != eval_bool(cx, r, depth + 1)?),
                _ => None,
            }
        }
        K::NameRef => {
            let name = unquote(f.text(e));
            match cx.sem.resolve_value(e, name) {
                Val::Local(Local::Var(prop)) => {
                    if f.tree.k(prop) == K::Property && f.has_modifier(prop, Soft::Const) {
                        eval_bool(cx, initializer(f, prop)?, depth + 1)
                    } else {
                        None
                    }
                }
                Val::Top(sigs) if sigs.len() == 1 => eval_const_decl_bool(cx, sigs[0].decl?, depth + 1),
                Val::Member(m) => eval_const_decl_bool(cx, m.sig.decl?, depth + 1),
                _ => None,
            }
        }
        _ => None,
    }
}

fn eval_const_decl_bool(cx: &mut Typed, id: DeclId, depth: u8) -> Option<bool> {
    let decl = &cx.sem.w.files[id.0 as usize].decls[id.1 as usize];
    if decl.flags & flag::CONST == 0 {
        return None;
    }
    if std::ptr::eq(&cx.sem.w.files[id.0 as usize], cx.sem.fs) {
        let init = initializer(cx.f, decl.node)?;
        return eval_bool(cx, init, depth + 1);
    }
    // Cross-file `const val` with simple boolean literal initializer.
    let fs = &cx.sem.w.files[id.0 as usize];
    let mut ws = crate::kotlin::KtWorkspace::default();
    ws.parse(&fs.src);
    let other = KtFile::new("", &fs.src, &ws.lexed, &ws.tree);
    let init = deparenthesize(&other, initializer(&other, decl.node)?);
    if other.tree.k(init) == K::BoolConst {
        return match other.text(init) {
            b"true" => Some(true),
            b"false" => Some(false),
            _ => None,
        };
    }
    None
}

// --- SpecifyForegroundServiceType --------------------------------------------------------------

fn check_foreground_info_ctor(cx: &mut Typed, call: u32, out: &mut Sink) {
    let f = cx.f;
    let is_fg_ctor = cx.for_all_callees(call, |_, c| Some(c.sig.kind == SigKind::Ctor && c.sig.owner.as_ref() == CLS_FOREGROUND_INFO));
    if is_fg_ctor != Some(true) {
        return;
    }
    let args: Vec<u32> = value_args(f, call).collect();
    if args.len() <= 2 {
        return;
    }
    // `SpecifyForegroundServiceTypeIssueDetector` evaluates `node.valueArguments[2]` directly.
    let Some(expr) = args.get(2).copied().and_then(|a| arg_expression(f, a)) else { return };
    let Some(val) = eval_int(cx, expr, 0) else { return };
    if val > 0 {
        out.fact(FG_CALL, call, qualified_call_offset(f, call), b"", b"", b"", val as u64);
    }
}

fn service_info_const(name: &[u8]) -> Option<i32> {
    Some(match name {
        b"FOREGROUND_SERVICE_TYPE_MANIFEST" => -1,
        b"FOREGROUND_SERVICE_TYPE_NONE" => 0,
        b"FOREGROUND_SERVICE_TYPE_DATA_SYNC" => 1,
        b"FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK" => 2,
        b"FOREGROUND_SERVICE_TYPE_PHONE_CALL" => 4,
        b"FOREGROUND_SERVICE_TYPE_LOCATION" => 8,
        b"FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE" => 16,
        b"FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION" => 32,
        b"FOREGROUND_SERVICE_TYPE_CAMERA" => 64,
        b"FOREGROUND_SERVICE_TYPE_MICROPHONE" => 128,
        b"FOREGROUND_SERVICE_TYPE_HEALTH" => 256,
        b"FOREGROUND_SERVICE_TYPE_REMOTE_MESSAGING" => 512,
        b"FOREGROUND_SERVICE_TYPE_SYSTEM_EXEMPTED" => 1024,
        b"FOREGROUND_SERVICE_TYPE_SHORT_SERVICE" => 2048,
        b"FOREGROUND_SERVICE_TYPE_MEDIA_PROCESSING" => 8192,
        b"FOREGROUND_SERVICE_TYPE_SPECIAL_USE" => 1_073_741_824,
        _ => return None,
    })
}

fn eval_int(cx: &mut Typed, expr: u32, depth: u8) -> Option<i32> {
    if depth > 8 {
        return None;
    }
    let f = cx.f;
    let tree = f.tree;
    let e = deparenthesize(f, expr);
    match tree.k(e) {
        K::IntConst => {
            let (v, long) = parse_int(f.text(e))?;
            (!long).then_some(v as i32)
        }
        K::Prefix => {
            let inner = tree.last_child(e)?;
            let v = eval_int(cx, inner, depth + 1)?;
            match f.op_kind(e) {
                T::Minus => Some(v.wrapping_neg()),
                T::Plus => Some(v),
                _ => None,
            }
        }
        K::Binary => {
            let l = tree.first_child(e)?;
            let r = tree.last_child(e)?;
            let a = eval_int(cx, l, depth + 1)?;
            let b = eval_int(cx, r, depth + 1)?;
            match f.op_kind(e) {
                T::Plus => Some(a.wrapping_add(b)),
                T::Minus => Some(a.wrapping_sub(b)),
                T::Mul => Some(a.wrapping_mul(b)),
                T::Div => a.checked_div(b),
                T::Perc => a.checked_rem(b),
                T::Ident => {
                    let op = tree.child(e, K::OperationRef)?;
                    match unquote(f.text(op)) {
                        b"or" => Some(a | b),
                        b"and" => Some(a & b),
                        b"xor" => Some(a ^ b),
                        b"shl" => Some(a.wrapping_shl(b as u32)),
                        b"shr" => Some(a.wrapping_shr(b as u32)),
                        b"ushr" => Some(((a as u32).wrapping_shr(b as u32)) as i32),
                        _ => None,
                    }
                }
                _ => None,
            }
        }
        K::DotQualified => {
            let (recv, sel) = qualified_parts(f, e)?;
            if tree.k(sel) == K::Call && callee_name(f, sel).map(unquote) == Some(b"inv") && value_args(f, sel).next().is_none() {
                return Some(!eval_int(cx, recv, depth + 1)?);
            }
            if tree.k(sel) != K::NameRef {
                return None;
            }
            let name = unquote(f.text(sel));
            if let Qual::Class(fq) = cx.sem.qualifier(recv) {
                if fq.as_ref() == CLS_SERVICE_INFO {
                    return service_info_const(name);
                }
                let ty = cx.sem.self_type(&fq);
                let (mems, _) = cx.sem.members(&ty, std::str::from_utf8(name).ok()?);
                if let Some(m) = mems.into_iter().find(|m| m.sig.kind == SigKind::Prop) {
                    if let Some(id) = m.sig.decl {
                        return eval_const_decl_int(cx, id, depth + 1);
                    }
                }
            }
            None
        }
        K::NameRef => {
            let name = unquote(f.text(e));
            if let Some(path) = imported(f, name) {
                if path.strip_prefix(b"android.content.pm.ServiceInfo.") == Some(name) {
                    return service_info_const(name);
                }
            }
            match cx.sem.resolve_value(e, name) {
                Val::Local(Local::Var(prop)) => {
                    if tree.k(prop) == K::Property && f.has_modifier(prop, Soft::Const) {
                        eval_int(cx, initializer(f, prop)?, depth + 1)
                    } else {
                        None
                    }
                }
                Val::Member(m) => {
                    if m.sig.owner.as_ref() == CLS_SERVICE_INFO {
                        service_info_const(name)
                    } else {
                        eval_const_decl_int(cx, m.sig.decl?, depth + 1)
                    }
                }
                Val::Top(sigs) if sigs.len() == 1 => {
                    if sigs[0].owner.as_ref() == CLS_SERVICE_INFO {
                        service_info_const(name)
                    } else {
                        eval_const_decl_int(cx, sigs[0].decl?, depth + 1)
                    }
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn eval_const_decl_int(cx: &mut Typed, id: DeclId, depth: u8) -> Option<i32> {
    let decl = &cx.sem.w.files[id.0 as usize].decls[id.1 as usize];
    if decl.flags & flag::CONST == 0 {
        return None;
    }
    if std::ptr::eq(&cx.sem.w.files[id.0 as usize], cx.sem.fs) {
        let init = initializer(cx.f, decl.node)?;
        return eval_int(cx, init, depth + 1);
    }
    let fs = &cx.sem.w.files[id.0 as usize];
    let mut ws = crate::kotlin::KtWorkspace::default();
    ws.parse(&fs.src);
    let other = KtFile::new("", &fs.src, &ws.lexed, &ws.tree);
    let init = deparenthesize(&other, initializer(&other, decl.node)?);
    if other.tree.k(init) == K::IntConst {
        let (v, long) = parse_int(other.text(init))?;
        return (!long).then_some(v as i32);
    }
    None
}

// --- Project finish hooks ----------------------------------------------------------------------

fn finish_bad_configuration_provider(p: &Project, out: &mut ProjectSink) {
    if p.has_java() {
        return;
    }
    let mut by_mod: BTreeMap<u32, Vec<&crate::rules::Fact>> = BTreeMap::new();
    for fact in p.own_lint_order(APP_OR_PROVIDER) {
        by_mod.entry(p.module(fact.file)).or_default().push(fact);
    }
    for facts in by_mod.values() {
        let mut correct = false;
        let mut has_provider = false;
        let mut last_app_file: Option<u32> = None;
        for &fact in facts {
            if correct {
                break;
            }
            let is_app = fact.n & 1 != 0;
            let is_prov = fact.n & 2 != 0;
            if is_app {
                last_app_file = Some(fact.file);
            }
            if is_prov {
                has_provider = true;
            }
            if is_app && is_prov {
                correct = true;
            }
        }
        if let Some(file) = last_app_file {
            if has_provider && !correct {
                out.report_file(&BAD_CONFIGURATION_PROVIDER, file, BAD_CONFIG_PROVIDER_MSG);
            }
        }
    }
}

fn finish_remove_work_manager_initializer(p: &Project, out: &mut ProjectSink) {
    let mut app_implements_provider: HashSet<u32> = HashSet::new();
    for fact in p.own(APP_OR_PROVIDER) {
        if fact.n & 3 == 3 && !out.suppressed_at(&REMOVE_WORK_MANAGER_INITIALIZER, fact) {
            app_implements_provider.insert(p.module(fact.file));
        }
    }
    if app_implements_provider.is_empty() {
        return;
    }
    let mut by_mod: BTreeMap<u32, Vec<&crate::rules::Fact>> = BTreeMap::new();
    for fact in p.own_lint_order(MANIFEST_WM_INIT) {
        by_mod.entry(p.module(fact.file)).or_default().push(fact);
    }
    for (module, facts) in by_mod {
        if !app_implements_provider.contains(&module) {
            continue;
        }
        let mut location: Option<&crate::rules::Fact> = None;
        let mut removed = false;
        for &fact in &facts {
            if location.is_none() || (fact.n & 2 != 0 && !removed) {
                location = Some(fact);
            }
            if fact.n & 1 != 0 {
                removed = true;
            }
        }
        // Also check any external/AAR manifests from `.greenlight/model` for this module.
        if !removed {
            if let (Some(model), Some(dir)) = (p.model.as_deref(), p.modules.get(module as usize)) {
                if let Some(lib_manifests) = model.module_manifests(dir) {
                    let mut dummy_fg = HashSet::new();
                    for path in lib_manifests {
                        if let Ok(bytes) = std::fs::read(path) {
                            scan_model_manifest_bytes(&bytes, &mut dummy_fg, &mut removed);
                        }
                    }
                }
            }
        }
        if let Some(loc) = location {
            if !removed {
                out.report(&REMOVE_WORK_MANAGER_INITIALIZER, loc, REMOVE_WM_INIT_MSG);
            }
        }
    }
}

fn finish_specify_foreground_service_type(p: &Project, out: &mut ProjectSink) {
    let calls = p.own(FG_CALL);
    if calls.is_empty() {
        return;
    }
    let mut known_by_mod: HashMap<u32, HashSet<String>> = HashMap::new();
    for fact in p.own(FG_MANIFEST_TYPES) {
        let entry = known_by_mod.entry(p.module(fact.file)).or_default();
        for part in p.str(fact.a).split('|') {
            let part = part.trim();
            if !part.is_empty() {
                entry.insert(part.to_string());
            }
        }
    }
    // Include any AAR/merged manifests listed in `.greenlight/model` for each module.
    if let Some(model) = p.model.as_deref() {
        for (idx, dir) in p.modules.iter().enumerate() {
            if let Some(lib_manifests) = model.module_manifests(dir) {
                let entry = known_by_mod.entry(idx as u32).or_default();
                let mut dummy_rm = false;
                for path in lib_manifests {
                    if let Ok(bytes) = std::fs::read(path) {
                        scan_model_manifest_bytes(&bytes, entry, &mut dummy_rm);
                    }
                }
            }
        }
    }
    let empty = HashSet::new();
    for fact in calls {
        let v = fact.n as i32;
        let known = known_by_mod.get(&p.module(fact.file)).unwrap_or(&empty);
        for &(bit, name) in SERVICE_TYPE_MAPPING {
            if (v & bit) > 0 && !known.contains(name) {
                out.report(
                    &SPECIFY_FOREGROUND_SERVICE_TYPE,
                    fact,
                    format!("Missing {name} foregroundServiceType in the AndroidManifest.xml"),
                );
            }
        }
    }
}

fn finish_specify_job_scheduler_id_range(p: &Project, out: &mut ProjectSink) {
    if p.has_java() {
        return;
    }
    let mut has_range: HashSet<u32> = HashSet::new();
    for fact in p.own(SET_JOB_ID_RANGE) {
        has_range.insert(p.module(fact.file));
    }
    let mut reported_mod: HashSet<u32> = HashSet::new();
    for fact in p.own_lint_order(JOB_SERVICE) {
        let m = p.module(fact.file);
        if has_range.contains(&m) || !reported_mod.insert(m) {
            continue;
        }
        out.report(&SPECIFY_JOB_SCHEDULER_ID_RANGE, fact, JOB_ID_RANGE_MSG);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_manifest_scans_foreground_types_and_removed_initializer() {
        let xml = br#"<manifest xmlns:android="http://schemas.android.com/apk/res/android"
            xmlns:tools="http://schemas.android.com/tools" package="test">
            <application>
                <service android:name="androidx.work.impl.foreground.SystemForegroundService"
                    android:foregroundServiceType="dataSync|location" />
                <provider android:name="androidx.startup.InitializationProvider"
                    android:authorities="${applicationId}.androidx-startup"
                    tools:node="remove" />
            </application>
        </manifest>"#;
        let mut fg = HashSet::new();
        let mut removed = false;
        scan_model_manifest_bytes(xml, &mut fg, &mut removed);
        assert!(fg.contains("dataSync"));
        assert!(fg.contains("location"));
        assert!(!fg.contains("mediaPlayback"));
        assert!(removed);
    }

    #[test]
    fn model_manifest_scans_removed_workmanager_metadata() {
        let xml = br#"<manifest xmlns:android="http://schemas.android.com/apk/res/android"
            xmlns:tools="http://schemas.android.com/tools" package="test">
            <application>
                <provider android:name="androidx.startup.InitializationProvider"
                    android:authorities="${applicationId}.androidx-startup"
                    tools:node="merge">
                    <meta-data android:name="androidx.work.WorkManagerInitializer"
                        android:value="androidx.startup"
                        tools:node="remove" />
                </provider>
            </application>
        </manifest>"#;
        let mut fg = HashSet::new();
        let mut removed = false;
        scan_model_manifest_bytes(xml, &mut fg, &mut removed);
        assert!(fg.is_empty());
        assert!(removed);
    }
}
