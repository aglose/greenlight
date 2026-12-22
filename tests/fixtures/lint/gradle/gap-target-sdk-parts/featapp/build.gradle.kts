plugins {
    id("com.android.application")
}

android {
    namespace = "test.featapp"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
        targetSdk = 31
    }
    dynamicFeatures += ":watchfeature"
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
