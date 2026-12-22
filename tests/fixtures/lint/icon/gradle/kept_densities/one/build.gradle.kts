plugins {
    id("com.android.application")
}

android {
    namespace = "test.one"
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
