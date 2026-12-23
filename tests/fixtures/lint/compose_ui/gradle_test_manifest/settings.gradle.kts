pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fixture"
include(":implementation")
include(":api")
include(":compile-only")
include(":runtime-only")
include(":debug")
include(":debug-api")
include(":debug-and-tests")
include(":android-test-only")
include(":test-only")
include(":release-only")
include(":v1-1")
include(":v1-2")
include(":v1-3")
include(":v1-5")
include(":bom")
include(":catalog")
