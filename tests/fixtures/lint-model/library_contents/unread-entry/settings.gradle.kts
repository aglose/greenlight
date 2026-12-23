// The catalog's finding is about an AAR the model has no unpacked copy of (`compileOnly`).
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
