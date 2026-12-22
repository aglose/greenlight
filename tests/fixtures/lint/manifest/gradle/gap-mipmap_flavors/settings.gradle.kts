pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fix"
include(":own", ":every", ":first", ":last", ":chosen", ":computed", ":conditional", ":receiver", ":mixed")
