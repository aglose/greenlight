plugins {
    id("com.android.application")
}

android {
    namespace = "test.appliedblock"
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

apply { from("../applied/wear.gradle.kts") }
