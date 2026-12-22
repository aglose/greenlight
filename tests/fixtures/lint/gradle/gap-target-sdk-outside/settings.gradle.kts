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
include(":plain")
include(":included")
include(":function")
include(":aarfile")
include(":aartree")
include(":hooked")
include(":hooked2")
include(":catalog")
include(":computed")
include(":scripted")
include(":wear")
listOf("wear").forEach { project(":$it").projectDir = file("modules/x-$it") }
includeBuild("other")
apply(from = "more.settings.gradle.kts")
gradle.rootProject {
    subprojects {
        if (name == "hooked") {
            plugins.withId("com.android.application") { dependencies.add("implementation", project(":wearlib")) }
        }
    }
}
dependencyResolutionManagement {
    versionCatalogs {
        create("outer") { from(files("catalogs/outer.versions.toml")) }
    }
}
