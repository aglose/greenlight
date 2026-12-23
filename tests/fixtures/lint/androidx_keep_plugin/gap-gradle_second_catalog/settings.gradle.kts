pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
    versionCatalogs { create("more") { from(files("gradle/more.versions.toml")) } }
}
rootProject.name = "fixture"
include(":both")
include(":plain")
