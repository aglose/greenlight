plugins {
    id("com.android.library")
}

android {
    namespace = "test.enabled_feature"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
    }
    buildFeatures {
        androidResources = true
    }
    lint {
        checkOnly += listOf("IconDensities", "IconMissingDensityFolder")
        abortOnError = false
        xmlReport = true
    }
}
