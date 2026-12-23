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
include(":literal")
include(":parts")
include(":aliased")
include(":bundled")
include(":mid")
include(":through")
include(":file")
include(":phone")
include(":base")
include(":both")
include(":base2")
include(":own")
include(":over")
