plugins {
    id("com.android.library")
}

android {
    namespace = "test.fixlib"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
    }
    testFixtures.enable = true
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
