pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fix"
include(":kept", ":plugin", ":function", ":script", ":a_project", ":by_project", ":nested:inner", ":moved")
