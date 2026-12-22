plugins {
    id("com.android.application")
}

android {
    namespace = "test.phone"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = libs.versions.y.targetSdk.get().toInt()
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
