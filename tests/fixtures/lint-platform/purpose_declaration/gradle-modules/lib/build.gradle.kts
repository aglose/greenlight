plugins {
    id("com.android.library")
}

android {
    namespace = "test.lib"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
    }
    lint {
        targetSdk = 40
        checkOnly += "MissingPurpose"
        checkOnly += "InvalidPurposeString"
        abortOnError = false
        xmlReport = true
    }
}
