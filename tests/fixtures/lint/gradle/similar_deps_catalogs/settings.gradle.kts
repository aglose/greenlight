pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
    versionCatalogs {
        create("foo") { from(files("gradle/foo.versions.toml")) }
    }
}
rootProject.name = "fix"
include(":app")
