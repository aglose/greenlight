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
include(":fine", ":moved", ":renamed", ":renamed2")
if (System.getenv("NOPE1") != null) {
    println("one")
} else if (System.getenv("NOPE2") != null)
    include(":elseif")
if (System.getenv("NOPE1") != null) println("one") else if (System.getenv("NOPE2") != null)
    include(":chain")
for (x in emptyList<String>()) if (x != "")
    include(":forif")
System.getenv("PATH") ?:
    include(":elvis")
project(":moved").setProjectDir(file("elsewhere"))
project(":renamed").buildFileName = "renamed.gradle.kts"
project(":renamed2").buildFileName = "renamed2.gradle.kts"
