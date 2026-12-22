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
include(":coordinate")
include(":old")
include(":alias")
include(":renamed")
include(":bundle")
include(":library")
include(":module")
include(":applied")
include(":compileonly")
include(":phonedata")
include(":input")
include(":appliedblock")
