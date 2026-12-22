plugins {
    id("com.android.library")
}

android {
    namespace = "test.one_missing"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += listOf("en", "hdpi")
    }
    lint {
        checkOnly += listOf("IconDensities", "IconMissingDensityFolder")
        abortOnError = false
        xmlReport = true
    }
}
