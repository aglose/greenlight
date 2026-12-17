plugins {
    alias(libs.plugins.android.application)
}

android {
    namespace = "test.pkg"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        targetSdk = 35
    }
    lint {
        checkOnly += "SimilarGradleDependency"
        abortOnError = false
        xmlReport = true
    }
}
