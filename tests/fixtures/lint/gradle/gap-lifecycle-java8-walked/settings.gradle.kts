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
include(":app")
// include(":old")
val skipped = listOf("skipped")
file("features").list()!!.filter { it !in skipped }.sorted().forEach { include(":features:$it") }
