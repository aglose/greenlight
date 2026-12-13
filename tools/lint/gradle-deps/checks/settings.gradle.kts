// The reference detectors of docs/CUSTOM-RULES.md section 5 ("Gradle dependency declarations"):
// the original Kotlin of examples/ported/sample_only_dependency.rs and a probe, run by the real
// lint on tests/fixtures/ported-gradle-lint by tools/lint/gradle-deps/regenerate.sh. Nothing here
// runs in cargo test or in CI.
pluginManagement {
    repositories {
        gradlePluginPortal()
        mavenCentral()
    }
}
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "gradle-deps-checks"
