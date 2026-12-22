plugins {
    id("com.android.library")
}

android {
    namespace = "test.wear2"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
