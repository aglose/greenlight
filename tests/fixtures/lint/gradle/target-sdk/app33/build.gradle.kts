plugins {
    id("com.android.application")
}

android {
    namespace = "test.app33"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 33
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
