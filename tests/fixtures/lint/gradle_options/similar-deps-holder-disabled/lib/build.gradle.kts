plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "test.lib"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
    }
    lint {
        disable += "SimilarGradleDependency"
        abortOnError = false
        xmlReport = true
    }
}
