plugins {
    id("com.android.application")
}

android {
    namespace = "test.by_groovy"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += listOf("IconDensities", "IconMissingDensityFolder")
        abortOnError = false
        xmlReport = true
    }
}

apply(from = "../gradle/densities.gradle")
