//! lint's `AppCompatResourceDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/AppCompatResourceDetector.java`.
//! Issues:
//! - AppCompatResource: Menu namespace (xml + project model / classpath)
//!
//! Checks `showAsAction`, `actionProviderClass`, and `actionViewClass` attributes in `res/menu*`
//! XML files:
//! - When the module depends on `androidx.appcompat:appcompat` or `com.android.support:appcompat-v7`
//!   (via `.greenlight/model` or the classpath in CLI layout), attributes in `android:` on folders
//!   below API 14 should use `app:`.
//! - When the module does not depend on appcompat, attributes in a non-`android:` namespace
//!   should use `android:`.
//! - Stays silent when whether the module depends on appcompat is unknown (e.g., a Gradle build
//!   with no `.greenlight/model`).

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static APP_COMPAT_RESOURCE: RuleMeta = RuleMeta {
    id: "AppCompatResource",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&APP_COMPAT_RESOURCE];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// Menu attribute candidate: `a` is the local attribute name, `n` packs `(is_android << 32) | api_version`.
const MENU_ATTR: u16 = 1;

#[derive(Default)]
pub struct Check;

fn folder_api_version(folder: &str) -> u32 {
    let (_, config) = split_folder(folder);
    for part in config.split('-') {
        if let Some(rest) = part.strip_prefix('v') {
            if let Ok(v) = rest.parse::<u32>() {
                return v;
            }
        }
    }
    0
}

/// Whether the run's classpath has AppCompat (`None`: there is no classpath).
pub(crate) fn cli_has_appcompat(p: &Project) -> Option<bool> {
    if p.classpath.is_empty() {
        return None;
    }
    let cp = crate::classpath::Classpath::open_cached(&p.classpath, None);
    let has = cp.class("androidx.appcompat.app.AppCompatActivity").is_some()
        || cp.class("android.support.v7.app.AppCompatActivity").is_some();
    Some(has)
}

/// lint's `dependsOnAppCompat(project)` for the module of `file`: from the model in a Gradle
/// build, from the classpath in lint's command-line layout; `None` where greenlight cannot tell.
pub(crate) fn module_depends_on_appcompat(p: &Project, file: u32, cli_cache: &mut Option<Option<bool>>) -> Option<bool> {
    if p.modules.is_empty() {
        return *cli_cache.get_or_insert_with(|| cli_has_appcompat(p));
    }
    let model = p.model.as_deref()?;
    let m = p.module(file);
    let dir = p.modules.get(m as usize).map(String::as_str).unwrap_or(".");
    let androidx = model.depends_on(dir, "androidx.appcompat:appcompat");
    let support = model.depends_on(dir, "com.android.support:appcompat-v7");
    match (androidx, support) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    }
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Menu]
    }

    fn attributes(&self) -> &'static [&'static str] {
        &["showAsAction", "actionProviderClass", "actionViewClass"]
    }

    fn attribute(&self, f: &XmlFile, e: u32, a: &Attr, out: &mut Sink) {
        let Some(local) = f.dom_local_name(a) else { return };
        let is_android = f.attr_ns_uri(e, a) == Some(ANDROID_URI);
        let api = folder_api_version(f.folder()) as u64;
        let packed = (u64::from(is_android) << 32) | api;
        out.fact(MENU_ATTR, e, a.name_start, local, b"", b"", packed);
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn wants_model(&self) -> bool {
        true
    }

    /// lint's command-line layout: whether AppCompat is a dependency comes from the classpath.
    fn reads_classpath(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        if !out.is_enabled(&APP_COMPAT_RESOURCE) {
            return;
        }
        let attrs = p.own(MENU_ATTR);
        if attrs.is_empty() {
            return;
        }
        let mut cli_cache: Option<Option<bool>> = None;
        for fact in attrs {
            let Some(has_appcompat) = module_depends_on_appcompat(p, fact.file, &mut cli_cache) else {
                continue;
            };
            let is_android = (fact.n >> 32) != 0;
            let folder_api = (fact.n & 0xffff_ffff) as u32;
            let local = p.str(fact.a);
            if is_android {
                if folder_api >= 14 {
                    continue;
                }
                if has_appcompat {
                    out.report(
                        &APP_COMPAT_RESOURCE,
                        fact,
                        format!("Should use `app:{local}` with the appcompat library with `xmlns:app=\"http://schemas.android.com/apk/res-auto\"`"),
                    );
                }
            } else if !has_appcompat {
                out.report(
                    &APP_COMPAT_RESOURCE,
                    fact,
                    format!("Should use `android:{local}` when not using the appcompat library"),
                );
            }
        }
    }
}
