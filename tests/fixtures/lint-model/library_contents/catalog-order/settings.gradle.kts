// An entry without a version and one of a `runtimeOnly` library are passed over, and a comment suppresses nothing.
pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement {
    repositories {
        // The fixture's own libraries: AARs made for the case, some under names Google publishes.
        maven { url = uri("repo") }
        google()
        mavenCentral()
    }
}
rootProject.name = "fixture"
include(":lib")
