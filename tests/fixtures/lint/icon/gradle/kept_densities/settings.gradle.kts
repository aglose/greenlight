pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fix"
include(":all", ":nodpi", ":one", ":one_missing", ":two", ":names", ":library", ":library_off")
