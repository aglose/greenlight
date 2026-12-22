pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
plugins {
    id("com.gradle.develocity") version "4.6.2"
    id("org.gradle.toolchains.foojay-resolver-convention") version "1.0.0"
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fixture"
include(":kotlin")
include(":compose")
include(":tools")
include(":more")
include(":app")
include(":gradle")
