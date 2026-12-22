plugins {
    id("com.android.application")
}

android {
    namespace = "test.app"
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

androidComponents {
    beforeVariants { it.minSdk = 40 }
}
