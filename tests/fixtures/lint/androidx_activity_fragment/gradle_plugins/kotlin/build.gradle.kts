plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.serialization") version "2.4.21"
    id("com.google.devtools.ksp") version "2.3.16"
    id("dev.zacsweers.metro") version "1.6.1"
    id("androidx.navigation.safeargs.kotlin") version "2.10.2"
    id("app.cash.sqldelight") version "2.4.1"
    id("org.jetbrains.kotlinx.kover") version "0.9.11"
    id("org.jetbrains.dokka") version "2.3.1"
}

android {
    namespace = "test.kotlin"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += "FragmentGradleConfiguration"
        disable += setOf("ObsoleteLintCustomCheck", "UnknownIssueId")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    debugImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing-manifest:1.9.2")
}
