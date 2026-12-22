pluginManagement {
    includeBuild("logic")
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fixture"
include(":plain")
include(":convention")
include(":applied-src")
