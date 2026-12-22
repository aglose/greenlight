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
enableFeaturePreview("TYPESAFE_PROJECT_ACCESSORS")
include(":wearlib")
include(":coreUI")
include(":plain")
include(":looped")
include(":named")
include(":concat")
include(":mapped")
include(":pathed")
include(":accessor")
include(":subs")
include(":found")
include(":function")
include(":defaultdep")
include(":defaultdebug")
include(":defaultrelease")
include(":nodebug")
include(":testtype")
include(":moved29")
include(":moved31")
include(":moved3")
include(":root31")
include(":added")
