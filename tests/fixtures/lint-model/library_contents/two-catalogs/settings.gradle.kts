// Each catalog gives its first library with a problem a finding: greenlight does not know which it reads first.
pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement {
    repositories {
        // The fixture's own libraries: AARs made for the case, some under names Google publishes.
        maven { url = uri("repo") }
        google()
        mavenCentral()
    }
    versionCatalogs {
        create("more") { from(files("gradle/more.versions.toml")) }
    }
}
rootProject.name = "fixture"
include(":lib", ":app")
