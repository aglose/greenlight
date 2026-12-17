pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement { repositories { google(); mavenCentral() } }
rootProject.name = "dimens"
include(":app", ":lib", ":lib2", ":lib4", ":ds", ":other", ":dbg", ":rel")
