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
    versionCatalogs {
        create("deps") { from(files("gradle/deps.versions.toml")) }
    }
}
rootProject.name = "ported-gradle-lint"
include(":app", ":samples:demo", ":samples:nested:deep", ":features:samples:other")
include(":variants", ":aliases", ":comments", ":suppress", ":ignored", ":undelivered", ":legacy", ":forms", ":crlf", ":calls")
