pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fixture"
dependencyResolutionManagement {
    defaultLibrariesExtensionName = "deps"
    versionCatalogs { create("libs") { from(files("gradle/other.toml")) } }
}
include(":literal")
include(":accessor")
