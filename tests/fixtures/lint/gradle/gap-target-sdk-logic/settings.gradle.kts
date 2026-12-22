pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "fixture"
include(":plain")
include(":constant")
include(":extra1")
include(":conv")
include(":applyid")
include(":applytype")
