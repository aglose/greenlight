//! GradleDetector.checkDependency and maybeReportAgpVersionIssue for the AGP artifact.
use crate::rules::prelude::*;

pub(super) static ISSUE: RuleMeta = RuleMeta {
    id: "AndroidGradlePluginVersion",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

// sdk-common 32.6.0-alpha08, versions-offline/com/android/tools/build/group-index.xml,
// <gradle>. Highest stable patch per major.minor from the minimum supported AGP on.
// There is no preview newer than the last stable release in this index.
const STABLE: &[(u32, u32, u32)] = &[
    (7, 3, 1),
    (7, 4, 2),
    (8, 0, 2),
    (8, 1, 0),
    (8, 2, 2),
    (8, 3, 1),
    (8, 4, 0),
    (8, 5, 0),
    (8, 6, 0),
    (8, 7, 0),
    (8, 8, 0),
    (8, 9, 0),
    (8, 10, 1),
    (8, 11, 0),
    (8, 12, 0),
    (8, 13, 0),
];

fn message(version: &str) -> Option<String> {
    // Compare literal versions only. A missing component sorts before zero, and
    // a preview sorts before the corresponding stable release.
    let (base, stable) = match version.split_once('-') {
        Some((base, suffix)) if !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') => (base, false),
        Some(_) => return None,
        None => (version, true),
    };
    if !base.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    let mut parts = base.split('.').map(str::parse::<u32>);
    let major = parts.next()?.ok()?;
    let minor = parts.next().transpose().ok()?;
    let patch = parts.next().transpose().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let current = (major, minor, patch, stable);
    let release = |(a, b, c)| (a, Some(b), Some(c), true);
    let &latest = STABLE.last()?;
    // Older versions are handled by GradlePluginVersion instead.
    if current < release((7, 3, 0)) || current >= release(latest) {
        return None;
    }
    let (a, b, c) = latest;
    let mut msg = format!("A newer version of com.android.tools.build:gradle than {version} is available: {a}.{b}.{c}");
    if let Some(&(x, y, z)) = STABLE.iter().find(|&&(x, y, _)| x == major && Some(y) == minor) {
        if (x, y, z) != latest && current < release((x, y, z)) {
            msg.push_str(&format!(
                ". (There is also a newer version of {x}.{y}.𝑥 available, if upgrading to {a}.{b}.{c} is difficult: {x}.{y}.{z})"
            ));
        }
    }
    Some(msg)
}

pub(super) fn check(p: &Project, out: &mut ProjectSink, facts: &[Fact]) {
    if !out.is_enabled(&ISSUE) {
        return;
    }
    for fact in facts {
        if p.str(fact.a) == "com.android.tools.build" && p.str(fact.b) == "gradle" {
            if let Some(msg) = message(p.str(fact.c)) {
                out.report(&ISSUE, fact, msg);
            }
        }
    }
}
