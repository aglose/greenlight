pluginManagement {
    includeBuild("build-logic")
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
rootProject.name = "ported-gradle-lint-conventions"
include(":app", ":styled", ":direct", ":jvm", ":lintjvm")
includeBuild("included")
