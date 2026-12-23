plugins {
    id("com.android.application")
}

android {
    namespace = "test.compileonly"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
        targetSdk = 31
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    compileOnly("com.google.android.horologist:horologist-compose-layout:0.8.4-alpha@aar")
}
