// Excluding the whole group takes the Kotlin standard library away too.
plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "test.nostdlib"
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

configurations.matching { it.name.startsWith("debug") || it.name.startsWith("release") }.configureEach {
    exclude(group = "org.jetbrains.kotlin")
}

val probe by configurations.creating

dependencies {
    probe("androidx.core:core:1.12.0")
}
