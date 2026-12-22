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
include(":plainlib")
include(":runtimeonly")
include(":debugruntime")
include(":apidep")
include(":debugcompile")
include(":lintdep")
include(":removelib")
include(":flavormain")
include(":base")
include(":feature")
include(":wearfeature")
include(":testmod")
