pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fixture"
include(":implementation")
include(":manifest")
include(":manifest-of-testing")
include(":manifest-of-api")
include(":manifest-1-5")
include(":both-1-5")
include(":tests")
include(":debug")
include(":android-test-only")
include(":test-only")
include(":release-only")
include(":compile-only")
include(":runtime-only")
include(":debug-api")
include(":v1-2")
include(":v1-2-5")
include(":v1-3")
include(":v1-4")
include(":v1-6")
include(":catalog")
