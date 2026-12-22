pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories { google(); mavenCentral() }
}
rootProject.name = "fixture"
dependencyResolutionManagement { versionCatalogs { create("deps") { from(files("gradle/deps.versions.toml")) } } }
include(":plain")
include(":moved")
include(":prefers")
include(":rejects")
include(":kept-create")
include(":kept-exclude")
include(":object-libs")
include(":multi-line")
include(":catalog")
include(":changing")
include(":libs-shadowed")
include(":libs-typed")
include(":libs-import")
include(":extends-from")
include(":clear-lines")
include(":clear-with")
include(":minus-assign")
include(":returns")
include(":local-shadows")
include(":local-fun")
project(":moved").projectDir = file("elsewhere")
