plugins {
    id("com.android.library")
}

android {
    namespace = "test.names"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations.addAll(listOf("xxxhdpi", "hdpi"))
    }
    lint {
        checkOnly += listOf("IconDensities", "IconMissingDensityFolder")
        abortOnError = false
        xmlReport = true
    }
}
