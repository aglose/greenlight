plugins {
    id("com.android.library")
}

android {
    namespace = "test.library_off"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
    }
    androidResources {
        enable = false
    }
    lint {
        checkOnly += listOf("IconDensities", "IconMissingDensityFolder")
        abortOnError = false
        xmlReport = true
    }
}
