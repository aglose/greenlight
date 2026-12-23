plugins {
    id("com.android.application")
}

android {
    namespace = "test.placeholder"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
        targetSdk = 41
        manifestPlaceholders["permission"] = "PLAIN"
    }
    lint {
        checkOnly += "MissingPurpose"
        checkOnly += "InvalidPurposeString"
        abortOnError = false
        xmlReport = true
    }
}
