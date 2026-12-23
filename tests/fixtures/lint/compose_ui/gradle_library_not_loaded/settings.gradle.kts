pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fixture"
include(":conf-exclude")
include(":test-build-type")
include(":is-default")
include(":no-debug")
include(":baseline")
include(":force")
include(":own-version")
include(":with-dependencies")
include(":constraint")
include(":compose-bom")
include(":tests-bom")
