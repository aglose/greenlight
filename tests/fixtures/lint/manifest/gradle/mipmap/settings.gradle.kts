pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fix"
include(":app", ":none", ":locales", ":special", ":odd", ":one", ":lib", ":res_configs", ":res_config", ":added", ":added_all", ":cleared", ":removed", ":filters", ":tests")
