plugins {
    id("com.android.application")
}

android {
    namespace = "test.by_build_src"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
    }
    keepDensity()
    lint {
        checkOnly += listOf("IconDensities", "IconMissingDensityFolder")
        abortOnError = false
        xmlReport = true
    }
}
