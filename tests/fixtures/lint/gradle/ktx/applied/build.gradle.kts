// The plugin's old name, applied by a call below the dependencies.
plugins {
    id("com.android.library")
}

android {
    namespace = "test.applied"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += listOf("KtxExtensionAvailable")
        abortOnError = false
        xmlReport = true
    }
}

val probe by configurations.creating

dependencies {
    probe("androidx.core:core:1.12.0")
}

apply(plugin = "kotlin-android")
