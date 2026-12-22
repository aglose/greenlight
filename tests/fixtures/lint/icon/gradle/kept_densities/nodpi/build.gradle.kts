plugins {
    id("com.android.application")
}

android {
    namespace = "test.nodpi"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "nodpi"
    }
    lint {
        checkOnly += listOf("IconDensities", "IconMissingDensityFolder")
        abortOnError = false
        xmlReport = true
    }
}
