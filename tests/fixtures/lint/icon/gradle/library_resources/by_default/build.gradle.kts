plugins {
    id("com.android.library")
}

android {
    namespace = "test.by_default"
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
