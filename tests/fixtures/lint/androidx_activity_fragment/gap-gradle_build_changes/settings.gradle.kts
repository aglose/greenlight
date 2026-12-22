pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fixture"
include(":plain")
include(":excluded")
include(":convention")
include(":applied")
include(":nontransitive")
include(":cp-nontransitive")
