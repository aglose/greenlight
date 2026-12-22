plugins {
    id("com.android.library")
}

android {
    namespace = "test.library"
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

dependencies {
    api("com.google.android.horologist:horologist-compose-layout:0.8.4-alpha@aar")
}
