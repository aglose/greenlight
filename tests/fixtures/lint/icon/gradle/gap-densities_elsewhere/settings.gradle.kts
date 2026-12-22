pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fix"
include(":by_root", ":by_groovy", ":by_build_src", ":finalized", ":all")
