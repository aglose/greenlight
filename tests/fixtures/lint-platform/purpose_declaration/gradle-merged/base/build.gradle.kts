plugins {
    id("com.android.application")
}

android {
    namespace = "test.base"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
        targetSdk = 41
    }
    dynamicFeatures += ":feature"
    lint {
        checkOnly += "MissingPurpose"
        checkOnly += "InvalidPurposeString"
        abortOnError = false
        xmlReport = true
    }
}
