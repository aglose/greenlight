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
include(":applied", ":feature1", ":configured", ":feature2", ":conditional", ":feature3", ":reads", ":feature4")
