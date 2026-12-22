plugins {
    id("com.android.application")
}

androidComponents {
    finalizeDsl { it.defaultConfig.resourceConfigurations.clear() }
}

android {
    namespace = "test.finalized"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "xhdpi"
    }
    lint {
        checkOnly += listOf("IconDensities", "IconMissingDensityFolder")
        abortOnError = false
        xmlReport = true
    }
}
