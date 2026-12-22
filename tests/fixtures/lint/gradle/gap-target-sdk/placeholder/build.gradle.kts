plugins {
    id("com.android.application")
}

android {
    namespace = "test.placeholder"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 29
    }
    defaultConfig.manifestPlaceholders["feature"] = "android.hardware.type.watch"
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
