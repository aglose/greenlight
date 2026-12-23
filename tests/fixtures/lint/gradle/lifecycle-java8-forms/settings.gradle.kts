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
include(":shadow", ":cont", ":forms1", ":crlf", ":lintonly", ":kmp", ":jvmrel", ":other")
