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
include(":plain")
include(":scoped")
include(":part")
include(":getter")
include(":spaced")
include(":found")
include(":othername")
include(":split")
dependencyResolutionManagement {
    versionCatalogs {
        create("deps") { from(files("gradle/second.versions.toml")) }
    }
}
