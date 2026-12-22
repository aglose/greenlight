plugins {
    id("com.android.library")
}

android {
    namespace = "test.stray"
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
