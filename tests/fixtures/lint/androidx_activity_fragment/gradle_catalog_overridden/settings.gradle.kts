pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fixture"
dependencyResolutionManagement {
    versionCatalogs { create("libs") { version("fragment", "1.2.0") } }
}
include(":literal")
include(":accessor")
include(":benchmark-alias")
