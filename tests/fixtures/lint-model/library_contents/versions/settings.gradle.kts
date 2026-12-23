// The first flavor has a version lint knows to be fine, the default one an older version with a problem.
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
