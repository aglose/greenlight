pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fix"
include(":finalized", ":by_function", ":aliased", ":own_set", ":own_function", ":returned", ":cleared_in_flavors", ":flavor_clears", ":spread", ":as_set", ":default_type", ":test_type", ":no_debug", ":moved", ":rooted", ":formats")
