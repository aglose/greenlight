plugins {
    id("com.android.library")
}

android {
    namespace = "test.enabled"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
    }
    androidResources {
        enable = true
    }
    lint {
        checkOnly += listOf("IconDensities", "IconMissingDensityFolder")
        abortOnError = false
        xmlReport = true
    }
}
