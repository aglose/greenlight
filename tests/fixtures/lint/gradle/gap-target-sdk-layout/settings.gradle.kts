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
include(":mid")
include(":plain")
include(":sure29")
include(":excl29")
include(":trans29")
include(":conf29")
include(":cond29")
include(":swap29")
include(":empty")
include(":clear29")
include(":libdebug")
include(":deb29")
include(":base")
include(":gfeature")
include(":gdep")
include(":remapdep")
include(":nesteddep")
include(":gmid")
include(":gapp")
include(":gplain")
include(":remap")
project(":remap").projectDir = file("libs/remapped")
include(":group:deep")
includeBuild("other")
