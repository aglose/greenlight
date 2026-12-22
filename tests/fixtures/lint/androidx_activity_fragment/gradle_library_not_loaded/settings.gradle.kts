pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fixture"
include(":nontransitive")
include(":conf-exclude")
include(":force")
include(":each-dependency")
include(":test-build-type")
include(":staging")
include(":is-default")
include(":no-debug")
include(":flavors")
include(":release-default-all-variants")
include(":unrelated-exclude")
include(":unrelated-packaging")
include(":v1-2-2")
include(":v1-3-0-alpha01")
include(":benchmark")
include(":benchmark-implementation")
include(":replaced")
include(":removed")
include(":own-accessor")
include(":own-dependencies")
include(":both-scripts")
include(":enforced")
include(":bom")
include(":spring-management")
include(":exclude-template")
include(":exclude-escape")
