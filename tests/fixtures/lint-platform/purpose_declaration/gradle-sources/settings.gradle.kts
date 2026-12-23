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
include(":placeholder")
include(":attributes")
include(":skipped")
include(":shared")
include(":sharing")
include(":flavors")
include(":values")
