plugins {
    id("com.android.application")
}

android {
    namespace = "test.base2"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
        targetSdk = 29
    }
    dynamicFeatures += setOf(":own", ":over")
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
