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
include(":wearlib")
include(":wearlib2")
include(":plain")
include(":selector")
include(":evaluated")
include(":fixlib")
include(":fixtures")
include(":extended")
include(":extended2")
include(":charref")
include(":featapp")
include(":watchfeature")
include(":transformed")
