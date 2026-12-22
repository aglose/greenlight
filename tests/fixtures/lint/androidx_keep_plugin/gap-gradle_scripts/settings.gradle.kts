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
include(":order-object")
include(":order-do-while")
include(":order-invoke")
include(":order-invoke-lambda")
include(":apply-other")
include(":pre-applied")
