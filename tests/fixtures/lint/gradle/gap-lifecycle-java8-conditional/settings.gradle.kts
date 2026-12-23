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
if (providers.gradleProperty("extra").isPresent) include(":extra")
if (providers.gradleProperty("extra").isPresent)
    include(":extra2")
if (providers.gradleProperty("extra").isPresent) {
    include(":extra3")
}
fun more() {
    include(":extra4")
}
providers.gradleProperty("extra").orNull?.let { include(":extra5") }
/* include(":extra6") */
