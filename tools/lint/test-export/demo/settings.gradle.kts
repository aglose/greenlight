// The demonstration of docs/CUSTOM-RULES.md section 5, "Exporting lint-tests cases": a custom
// lint detector, its LintDetectorTest suite, and the greenlight export adapter. Run on demand by
// tools/lint/test-export/export.sh; nothing here runs in cargo test, greenlight check or CI.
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
rootProject.name = "lint-test-export-demo"
