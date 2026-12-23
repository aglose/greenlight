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
include(":both", ":jsonly", ":groovy", ":real", ":gplugin", ":war", ":jvmtoo", ":kmplib", ":kmplibjvm")
