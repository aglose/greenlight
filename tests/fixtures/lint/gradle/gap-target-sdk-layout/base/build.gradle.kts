plugins {
    id("com.android.application")
}

android {
    namespace = "test.base"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 31
    }
    dynamicFeatures += ":gfeature"
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
