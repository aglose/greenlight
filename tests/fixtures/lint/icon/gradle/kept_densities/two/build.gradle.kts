plugins {
    id("com.android.library")
}

android {
    namespace = "test.two"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resConfigs("xxxhdpi", "hdpi", "ldpi")
    }
    lint {
        checkOnly += listOf("IconDensities", "IconMissingDensityFolder")
        abortOnError = false
        xmlReport = true
    }
}
