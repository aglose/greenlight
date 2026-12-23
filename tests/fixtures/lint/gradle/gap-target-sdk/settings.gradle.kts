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
include(":both")
include(":removedebug")
include(":removeall")
include(":replace")
include(":removelib")
include(":libremove")
include(":placeholder")
include(":flavordep")
include(":flavordep2")
include(":flavorset")
include(":flavorset2")
include(":base2")
include(":feature2")
include(":convapp")
include(":convwear")
include(":convown")
include(":adddep")
include(":stringdep")
include(":srcset")
