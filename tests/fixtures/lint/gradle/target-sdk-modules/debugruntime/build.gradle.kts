plugins {
    id("com.android.application")
}

android {
    namespace = "test.debugruntime"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 32
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    debugRuntimeOnly(project(":wearlib"))
}
