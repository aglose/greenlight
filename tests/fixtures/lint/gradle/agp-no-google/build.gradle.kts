buildscript { repositories { mavenCentral() } }
plugins { id("com.android.application") version "9.6.0-alpha08" }
android {
    namespace = "demo.app"
    compileSdk = 35
    defaultConfig { minSdk = 24 }
    lint {
        checkOnly += setOf("AndroidGradlePluginVersion")
        abortOnError = false
        absolutePaths = false
    }
}
val probe by configurations.creating
dependencies {
    probe("com.android.tools.build:gradle:8.0.0")
}
