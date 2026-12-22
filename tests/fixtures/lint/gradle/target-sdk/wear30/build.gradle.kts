plugins {
    id("com.android.application")
}

android {
    namespace = "test.wear30"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 30
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
