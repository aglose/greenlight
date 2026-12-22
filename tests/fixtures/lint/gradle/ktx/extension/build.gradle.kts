// `kotlin("android")` is not a plugin id lint reads.
plugins {
    id("com.android.library")
    kotlin("android")
}

android {
    namespace = "test.extension"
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
