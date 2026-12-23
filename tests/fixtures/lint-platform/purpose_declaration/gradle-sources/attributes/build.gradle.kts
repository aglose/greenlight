plugins {
    id("com.android.application")
}

android {
    namespace = "test.attributes"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
        targetSdk = 41
    }
    lint {
        checkOnly += "MissingPurpose"
        checkOnly += "InvalidPurposeString"
        abortOnError = false
        xmlReport = true
    }
}
