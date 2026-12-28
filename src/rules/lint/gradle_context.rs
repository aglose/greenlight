//! GradleDetector checks that require a client, an editor snapshot, a model
//! flag or a historical clock. The normal Gradle client has none of these.
//! Options in lint.xml describe one snapshot, never inferred from local state.

use super::gradle::dsl::{self, EXPIRING_TARGET_SDK_VERSION as EXPIRING};
use super::groovy_gradle;

use crate::engine::FileKind;
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

const fn issue(id: &'static str, set: &'static str, severity: Severity) -> RuleMeta {
    RuleMeta {
        id,
        origin: Origin::Lint,
        set,
        severity,
        default_active: true,
        default_excludes: &[],
        aliases: &[],
    }
}

static DEV: RuleMeta = issue("DevModeObsolete", "Performance", Severity::Warning);
static EDITED: RuleMeta = issue("EditedTargetSdkVersion", "Correctness", Severity::Error);
static R8: RuleMeta = issue("R8GradualApi", "Correctness", Severity::Warning);
pub static ISSUES: &[&RuleMeta] = &[&DEV, &EDITED, &R8];
pub static UNPORTED: &[(&str, &str)] = &[];

// TargetSdkCheck.kt in lint 9.6. Both Wear thresholds are 30.
pub(super) const PREVIOUS: u64 = 31;
const WARNING: &str = "Google Play will soon require that apps target API level 33 or higher. This will be required for new apps and updates starting on August 31, 2023.";

pub(super) fn before_deadline(cfg: &RuleConfig) -> bool {
    cfg.lint_option(EXPIRING.id, "beforeDeadline") == Some("true")
}

#[derive(Default)]
pub struct Check {
    dev: bool,
    previous: Option<(String, i32)>,
    historical: bool,
    r8: bool,
    r8_file: Option<String>,
}

impl Check {
    fn active(&self) -> bool {
        self.dev || self.previous.is_some() || self.historical || self.r8
    }

    fn uses_script(&self, path: &str) -> bool {
        self.dev
            || self.historical
            || self.previous.as_ref().is_some_and(|(file, _)| file == path)
            || self.r8 && self.r8_file.as_deref().is_none_or(|file| file == path)
    }

    fn property(&self, path: &str, parent: &[u8], name: &[u8], value: &[u8], mut emit: impl FnMut(&'static RuleMeta, String)) {
        match (parent, name) {
            (b"dev", b"minSdk" | b"minSdkVersion") if self.dev && value == b"21" => {
                emit(
                    &DEV,
                    "You no longer need a `dev` mode to enable multi-dexing during development, and this can break API version checks"
                        .into(),
                );
            }
            (b"optimization", b"packageScope") if self.r8 && self.r8_file.as_deref().is_none_or(|file| file == path) => {
                emit(
                    &R8,
                    "Cannot use optimization.packageScope without setting android.r8.gradual.support=true flag.".into(),
                );
            }
            (b"defaultConfig", b"targetSdk" | b"targetSdkVersion") => {
                self.target(path, &String::from_utf8_lossy(name), value, emit);
            }
            _ => {}
        }
    }

    fn target(&self, path: &str, name: &str, value: &[u8], mut emit: impl FnMut(&'static RuleMeta, String)) {
        let Some(version) = dsl::decode(value).and_then(|n| i32::try_from(n).ok()).filter(|&n| n > 0) else {
            return;
        };
        if self.historical && (PREVIOUS..33).contains(&(version as u64)) {
            emit(&EXPIRING, WARNING.into());
        }
        if let Some((file, old)) = &self.previous {
            if path == file && version > *old {
                emit(&EDITED, format!("It looks like you just edited the `{name}` from {old} to {version} in the editor. Be sure to consult the documentation on the behaviors that change as result of this. The Android SDK Upgrade Assistant can help with safely migrating."));
            }
        }
    }

    fn catalogs(&self, p: &Project, out: &mut ProjectSink) {
        if !self.historical && !self.previous.as_ref().is_some_and(|(path, _)| path.ends_with(".versions.toml")) {
            return;
        }
        for catalog in p.version_catalogs() {
            let Some(file) = p.files.iter().position(|f| f.rel == catalog.path) else {
                continue;
            };
            let mut source = None;
            for entry in &catalog.versions {
                // GradleDetector.tomlKeyMatches compares suffixes at separator boundaries.
                let key = entry.alias.to_ascii_lowercase().replace(['.', '-'], "_");
                if !["targetsdk", "targetsdkversion", "target_sdk_version"].iter().any(|suffix| {
                    key.strip_suffix(suffix)
                        .is_some_and(|prefix| prefix.is_empty() || prefix.ends_with('_'))
                }) {
                    continue;
                }
                let Some(value) = &entry.version.require else {
                    continue;
                };
                // The catalog resolver also exposes require fields inside rich
                // constraints. Lint only accepts a scalar SDK version here.
                let text = source.get_or_insert_with(|| std::fs::read_to_string(p.root.join(&catalog.path)).unwrap_or_default());
                let lines: Vec<_> = text.lines().collect();
                let at = entry.version.at;
                let Some(line) = lines.get(at.line.saturating_sub(1) as usize) else {
                    continue;
                };
                let prefix: String = line.chars().take(at.col.saturating_sub(1) as usize).collect();
                if !prefix
                    .split_once('=')
                    .is_some_and(|(key, rhs)| key.trim().trim_matches(['\'', '"']) == entry.alias && rhs.trim().is_empty())
                {
                    continue;
                }
                self.target(&catalog.path, &entry.alias, value.as_bytes(), |issue, msg| {
                    super::gradle::report_catalog_location(&lines, out, issue, file as u32, entry.version.at, &msg);
                });
            }
        }
    }
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.dev = cfg.is_enabled(&DEV) && matches!(cfg.lint_option(DEV.id, "client"), Some("studio" | "cli"));
        if cfg.is_enabled(&EDITED) {
            // A file and its initial value stand in for Studio's per-file editor history.
            let file = cfg.lint_option(EDITED.id, "file");
            let old = cfg
                .lint_option(EDITED.id, "previousTargetSdkVersion")
                .and_then(|s| s.parse::<i32>().ok());
            self.previous = file.zip(old.filter(|&n| n > 0)).map(|(file, n)| (file.to_owned(), n));
        }

        self.r8 = cfg.is_enabled(&R8) && cfg.lint_option(R8.id, "highlightGradualR8Api") == Some("true");
        self.r8_file = cfg.lint_option(R8.id, "file").map(str::to_owned);
    }

    fn wants_project(&self) -> bool {
        self.active()
    }

    fn gradle_kinds(&self) -> &'static [K] {
        if self.active() {
            &[K::File]
        } else {
            &[]
        }
    }

    fn gradle_node(&self, f: &KtFile, _: u32, out: &mut Sink) {
        if f.path.rsplit('/').next() != Some("build.gradle.kts") || !self.uses_script(f.path) {
            return;
        }
        let mut pending = Vec::new();
        let linted = dsl::context_properties(f, |parent, name, value, property, statement| {
            self.property(f.path, parent, name, f.text(value), |issue, msg| {
                let at = if std::ptr::eq(issue, &R8) { property } else { statement };
                pending.push((issue, statement, f.span(at).0, msg));
            });
        });
        if linted {
            for (issue, node, at, msg) in pending {
                out.report(issue, node, at, msg);
            }
        }
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        if self.active() {
            self.catalogs(p, out);
            self.groovy(p, out);
        }
    }
}

pub(super) fn historical_inputs(p: &Project, out: &mut ProjectSink, standalone_catalog: bool) {
    let snapshot = Check { historical: true, ..Check::default() };
    // Studio can lint a standalone catalog even without an Android Gradle module.
    if standalone_catalog && p.own(super::gradle::WATCH).is_empty() {
        snapshot.catalogs(p, out);
    }
    snapshot.groovy(p, out);
}

impl Check {
    fn groovy(&self, p: &Project, out: &mut ProjectSink) {
        for (i, file) in p.files.iter().enumerate() {
            if file.kind != FileKind::Text || file.rel.rsplit('/').next() != Some("build.gradle") || !self.uses_script(&file.rel) {
                continue;
            }
            let Ok(src) = std::fs::read_to_string(p.root.join(&file.rel)) else {
                continue;
            };
            let watch = self.historical && !p.own(super::gradle::WATCH).is_empty();
            groovy_gradle::scan(&src, i as u32, out, |blocks, tokens, findings| {
                let (Some(parent), Some((name, args))) = (blocks.last(), tokens.split_first()) else {
                    return;
                };
                let args = match args {
                    [eq, rest @ ..] if eq.text == "=" => rest,
                    [open, rest @ .., close] if open.text == "(" && close.text == ")" => rest,
                    [token, ..] if matches!(token.text, "." | "?" | "[") => return,
                    _ => args,
                };
                let (Some(first), Some(last)) = (args.first(), args.last()) else {
                    return;
                };
                let value = &src.as_bytes()[first.at..last.at + last.text.len()];
                self.property(&file.rel, parent.as_bytes(), name.text.as_bytes(), value, |issue, msg| {
                    if !watch || !std::ptr::eq(issue, &EXPIRING) {
                        findings.push((name.at, (issue, name.at, msg)));
                    }
                });
            });
        }
    }
}
