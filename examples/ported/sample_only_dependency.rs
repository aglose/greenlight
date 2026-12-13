//! A lint `GradleScanner` ported to `greenlight::api::lint`: "this dependency is for the samples
//! only". A dependency declaration in a module's `build.gradle.kts`.
//!
//! The original (Kotlin, lint 8.x):
//!
//! ```kotlin
//! class SampleOnlyDependencyDetector : Detector(), GradleScanner {
//!     override fun checkDslPropertyAssignment(
//!         context: GradleContext, property: String, value: String, parent: String,
//!         parentParent: String?, propertyCookie: Any, valueCookie: Any, statementCookie: Any,
//!     ) {
//!         if (parent != "dependencies") return
//!         if (value !in SAMPLE_ONLY) return
//!         val root = context.client.getRootDir() ?: return
//!         val path = context.file.toRelativeString(root).replace(File.separatorChar, '/')
//!         if (path.startsWith("samples/")) return
//!         context.report(ISSUE, valueCookie, context.getLocation(valueCookie),
//!             "`$value` is for the samples only: declare it in a module under `samples/`")
//!     }
//!
//!     companion object {
//!         private val SAMPLE_ONLY = setOf("libs.example.images")
//!         val ISSUE = Issue.create("SampleOnlyDependency", "Sample-only dependency outside the samples", "…",
//!             Category.CORRECTNESS, 6, Severity.ERROR, Implementation(SampleOnlyDependencyDetector::class.java, Scope.GRADLE_SCOPE))
//!     }
//! }
//! ```

use greenlight::api::lint::*;

pub static ISSUE: Issue = Issue::create(
    "SampleOnlyDependency",
    "Sample-only dependency outside the samples",
    "Some libraries are for the sample apps only (large assets, demo data). A module outside `samples/` must not depend on them.",
    Category::CORRECTNESS,
    6,
    Severity::Error,
);

static ISSUES: &[&Issue] = &[&ISSUE];

/// The catalog accessors only the samples may use, as written in a build script.
const SAMPLE_ONLY: &[&str] = &["libs.example.images"];

pub struct SampleOnlyDependencyDetector;

impl Detector for SampleOnlyDependencyDetector {
    fn issues(&self) -> &'static [&'static Issue] {
        ISSUES
    }

    // lint's `GradleScanner`: greenlight hands over only what is asked for.
    fn wants_gradle_dependencies(&self) -> bool {
        true
    }

    fn check_dsl_property_assignment(&self, cx: &mut GradleContext, dep: &GradleDependency) {
        if dep.parent != "dependencies" || !SAMPLE_ONLY.contains(&dep.value) {
            return;
        }
        // `dep.path` is relative to the project's root already, `/`-separated.
        if dep.path.starts_with("samples/") {
            return;
        }
        let at = cx.value_location(dep);
        cx.report(&ISSUE, at, format!("`{}` is for the samples only: declare it in a module under `samples/`", dep.value));
    }
}
