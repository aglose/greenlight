pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fixture"
include(":through-project")
include(":api")
include(":compile-only")
include(":excluded")
include(":impl")
include(":through-impl")
include(":function-literals")
include(":version-variable")
