plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "test.pkg"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += "SimilarGradleDependency"
        abortOnError = false
        xmlReport = true
    }
}
