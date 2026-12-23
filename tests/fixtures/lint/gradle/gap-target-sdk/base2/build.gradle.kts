plugins {
    id("com.android.application")
}

android {
    namespace = "test.base2"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 29
    }
    dynamicFeatures += ":feature2"
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
