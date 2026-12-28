//! GradleDetector's offline Play SDK Index. ExportSdkIndex.java groups versions
//! by advisory using lint's bundled snapshot and its own message formatter.
use super::dsl;
use crate::rules::prelude::*;
use std::collections::HashMap;
use std::sync::LazyLock;

struct Row {
    kind: String,
    message: String,
    versions: String,
}

static INDEX: LazyLock<HashMap<String, Vec<Row>>> = LazyLock::new(|| {
    // GZIPOutputStream writes a fixed ten-byte header and the size in the trailer.
    let gzip = include_bytes!("sdk_index.tsv.gz");
    let mut data = vec![0; u32::from_le_bytes(gzip[gzip.len() - 4..].try_into().unwrap()) as usize];
    let n = crate::classpath::inflate::inflate(&gzip[10..], &mut data).unwrap();
    assert_eq!(n, data.len());
    let mut index = HashMap::<String, Vec<Row>>::new();
    for line in std::str::from_utf8(&data).unwrap().lines() {
        let mut fields = line.split('\t');
        let ga = fields.next().unwrap();
        let kind = fields.next().unwrap().to_owned();
        let mut message = String::new();
        let mut chars = fields.next().unwrap().chars();
        while let Some(c) = chars.next() {
            message.push(if c == '\\' {
                match chars.next().unwrap() { 'n' => '\n', 'r' => '\r', 't' => '\t', c => c }
            } else { c });
        }
        let versions = fields.next().unwrap().to_owned();
        index.entry(ga.into()).or_default().push(Row { kind, message, versions });
    }
    index
});

fn stable(version: &str) -> Option<Vec<u32>> {
    version.split('.').map(|s| s.parse().ok()).collect()
}

pub(super) fn check(p: &Project, out: &mut ProjectSink, facts: &[Fact]) {
    if ![&dsl::REMOTE, &dsl::KTX, &dsl::DEPENDENCY, &dsl::SDK_DEPRECATED, &dsl::GENERIC, &dsl::POLICY, &dsl::RISKY, &dsl::VULNERABILITY, &dsl::OUTDATED]
        .iter().any(|m| out.is_enabled(m)) {
        return;
    }
    let homes = crate::model::portable::Homes::from_env();
    let cache = homes.get("GRADLE_USER_HOME").map(|h| std::path::Path::new(h).join("caches/modules-2/files-2.1"));
    let mut releases = HashMap::new();
    for f in facts {
        let ga = format!("{}:{}", p.str(f.a), p.str(f.b));
        let version = p.str(f.c);
        if f.n & 1 != 0 && out.is_enabled(&dsl::KTX) && has_ktx(&ga, version) && main_uses_kotlin(p, f) {
            out.report(&dsl::KTX, f, "Add suffix `-ktx` to enable the Kotlin extensions for this library");
        }
        let rows = INDEX.get(&ga).map(Vec::as_slice).unwrap_or_default();
        let matches = |row: &Row| row.versions.split(',').any(|v| v == version);
        let blocking = rows.iter().any(|row| row.kind == "blocking" && matches(row));
        // Lint 8.2.2's default SDK Index hides policy issues. Only a blocking
        // critical advisory together with an outdated version produced the
        // aggregate error. Modern lint reports the individual issues instead.
        let quotes = (f.n >> 1) as u32;
        if quotes != 0 && blocking
            && rows.iter().any(|r| r.kind == "critical" && matches(r))
            && rows.iter().any(|r| r.kind == "outdated" && matches(r))
            && !out.suppressed_at(&dsl::GENERIC, f)
        {
            let at = Fact { col: f.col + quotes, off: f.off + quotes, ..*f };
            out.report(&dsl::GENERIC, &at, format!("{ga} version {version} has one or more issues that will block publishing of your app to Play Console"));
            continue;
        }
        let mut advised = false;
        for row in rows {
            let issue = match row.kind.as_str() {
                "deprecated" => &dsl::SDK_DEPRECATED,
                "policy" if matches(row) => &dsl::POLICY,
                "critical" if matches(row) => &dsl::RISKY,
                "vulnerability" if matches(row) => &dsl::VULNERABILITY,
                "outdated" if matches(row) => &dsl::OUTDATED,
                _ => continue,
            };
            if out.is_enabled(issue) && !out.suppressed_at(issue, f) {
                let msg = row.message.replace("{}", &format!("{ga} version {version}"));
                out.report_with(issue, f, Some(if blocking { Severity::Error } else { Severity::Warning }), msg);
                advised = true;
            }
        }
        if advised || !(out.is_enabled(&dsl::DEPENDENCY) || out.is_enabled(&dsl::REMOTE)) {
            continue;
        }
        let Some(current) = stable(version) else { continue };
        let remote = if out.is_enabled(&dsl::REMOTE) {
            cached_maven(p, f).filter(|(v, _)| v > &current)
        } else { None };
        let issue = if remote.is_some() { &dsl::REMOTE } else { &dsl::DEPENDENCY };
        if !out.is_enabled(issue) || (remote.is_none() && rows.is_empty()) {
            continue;
        }
        let best = releases.entry(ga.clone()).or_insert_with(|| newest(rows, cache.as_deref(), &ga));
        let Some((new, latest)) = best.as_ref().max(remote.as_ref()) else { continue };
        if new <= &current {
            continue;
        }
        let msg = match ga.as_str() {
            "androidx.slidingpanelayout:slidingpanelayout" => "Upgrade `androidx.slidingpanelayout` for keyboard and mouse support".into(),
            "androidx.compose.foundation:foundation" => "Upgrade `androidx.compose.foundation` for keyboard and mouse support".into(),
            "com.google.android.gms:play-services-maps" => continue,
            _ => format!("A newer version of {ga} than {version} is available: {latest}"),
        };
        out.report(issue, f, msg);
    }
}

// Read only the existing lintDebug cache. NetworkCache expires Maven data
// after seven days. Unknown or stale metadata cannot establish an update.
fn cached_maven(p: &Project, f: &Fact) -> Option<(Vec<u32>, String)> {
    let (group, artifact) = (p.str(f.a), p.str(f.b));
    let safe = |s: &str| !s.is_empty() && s != "." && s != ".." &&
        s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'));
    if !group.split('.').all(safe) || !safe(artifact) || group.starts_with("androidx.")
        || group.starts_with("com.android.") || group.starts_with("com.google.android.")
        || artifact.ends_with(".gradle.plugin") {
        return None;
    }
    let module = p.root.join(&p.files[f.file as usize].rel);
    let path = module.parent()?.join("build/intermediates/lint-cache/lintAnalyzeDebug/maven-versions/repo1.maven.org")
        .join(group.replace('.', "/")).join(artifact).join("maven-metadata.xml");
    let info = path.metadata().ok()?;
    if !info.is_file() || info.len() > 4 * 1024 * 1024 || info.modified().ok()?.elapsed().ok()?.as_secs() >= 7 * 86400 {
        return None;
    }
    let src = std::fs::read(path).ok()?;
    let mut doc = crate::xml::XmlDoc::default();
    doc.parse(&src);
    if doc.errors != 0 { return None }
    let xml = XmlFile { path: "", src: &src, doc: &doc, kind: XmlKind::Other };
    let mut best = None;
    for e in 0..doc.elems.len() as u32 {
        if xml.name(e) == b"version" {
            let text = xml.text_content(e);
            let version = std::str::from_utf8(&text).ok()?.trim();
            if let Some(number) = stable(version) {
                best = best.max(Some((number, version.to_owned())));
            }
        }
    }
    best
}

// The coordinate comes from the bundled index or a validated Maven cache key.
fn newest(rows: &[Row], cache: Option<&std::path::Path>, ga: &str) -> Option<(Vec<u32>, String)> {
    let mut best = rows.iter().filter(|r| matches!(r.kind.as_str(), "latest" | "maven"))
        .flat_map(|r| r.versions.split(',')).filter_map(|v| Some((stable(v)?, v.to_string()))).max();
    if let (Some(home), Some((group, artifact))) = (cache, ga.split_once(':')) {
        if let Ok(entries) = home.join(group).join(artifact).read_dir() {
            for entry in entries.flatten() {
                let Ok(name) = entry.file_name().into_string() else { continue };
                let Some(candidate) = stable(&name) else { continue };
                if best.as_ref().is_none_or(|(v, _)| candidate > *v) && entry.path().is_dir() {
                    best = Some((candidate, name));
                }
            }
        }
    }
    best
}

fn main_uses_kotlin(p: &Project, f: &Fact) -> bool {
    let Some(model) = p.model.as_deref() else { return false };
    let Some(module) = model.find_module(&p.modules[p.module(f.file) as usize]) else { return false };
    module.classpaths.iter().any(|(name, ids)| {
        name.ends_with("CompileClasspath") && !name.to_ascii_lowercase().contains("test") &&
            ids.iter().any(|&i| model.artifacts.get(i).is_some_and(|a| a.coordinates.starts_with("org.jetbrains.kotlin:kotlin-stdlib:")))
    })
}

// Intersect GradleDetector.libraryHasKtxExtension with each -ktx artifact's
// versions-offline group-index.xml in sdk-common 32.6.0-alpha08.
fn has_ktx(ga: &str, version: &str) -> bool {
    match ga {
        "androidx.activity:activity" => matches!(version, "1.8.0"),
        "androidx.collection:collection" => matches!(version, "1.2.0" | "1.3.0-alpha04"),
        "androidx.core:core" => matches!(version, "0.3" | "1.10.1" | "1.12.0-alpha01"),
        "androidx.dynamicanimation:dynamicanimation" => matches!(version, "1.0.0-alpha03"),
        "androidx.fragment:fragment" => matches!(version, "1.5.6" | "1.6.0-alpha08"),
        "androidx.lifecycle:lifecycle-livedata-core" => matches!(version, "2.6.1"),
        "androidx.lifecycle:lifecycle-livedata" => matches!(version, "2.6.1"),
        "androidx.lifecycle:lifecycle-reactivestreams" => matches!(version, "2.6.1"),
        "androidx.lifecycle:lifecycle-runtime" => matches!(version, "2.6.1"),
        "androidx.lifecycle:lifecycle-viewmodel" => matches!(version, "2.6.1"),
        "androidx.navigation:navigation-runtime" => matches!(version, "2.6.0" | "2.7.0-beta02"),
        "androidx.navigation:navigation-fragment" => matches!(version, "2.6.0" | "2.7.0-beta02"),
        "androidx.navigation:navigation-ui" => matches!(version, "2.6.0" | "2.7.0-beta02"),
        "androidx.paging:paging-common" => matches!(version, "2.1.2" | "3.1.1" | "3.2.0-alpha04"),
        "androidx.paging:paging-runtime" => matches!(version, "2.1.2" | "3.1.1" | "3.2.0-alpha04"),
        "androidx.paging:paging-rxjava2" => matches!(version, "2.1.2" | "3.1.1" | "3.2.0-alpha04"),
        "androidx.palette:palette" => matches!(version, "1.0.0"),
        "androidx.preference:preference" => matches!(version, "1.2.0"),
        "androidx.slice:slice-builders" => matches!(version, "1.0.0-alpha08"),
        "androidx.sqlite:sqlite" => matches!(version, "2.3.1" | "2.4.0-alpha01"),
        "com.google.android.play:core" => matches!(version, "1.8.1"),
        _ => false,
    }
}
