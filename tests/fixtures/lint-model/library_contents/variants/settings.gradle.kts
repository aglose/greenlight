// Variants of names that hold the letters of `test`, and what else in a `dependencies { }` block lint takes
// for a declaration: the first string that names the library, in any call or assignment.
pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement {
    repositories {
        // The fixture's own libraries: AARs made for the case, some under names Google publishes.
        maven { url = uri("repo") }
        google()
        mavenCentral()
    }
}
rootProject.name = "fixture"
include(":flavors", ":types", ":mentions", ":crlf")
