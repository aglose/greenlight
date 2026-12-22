pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fixture"
include(":order-delegate")
include(":order-getter")
include(":exports")
include(":through-project")
include(":version-variable")
