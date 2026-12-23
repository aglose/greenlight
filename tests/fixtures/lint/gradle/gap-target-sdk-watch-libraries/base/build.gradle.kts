plugins {
    id("com.android.application")
}

android {
    namespace = "test.base"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
        targetSdk = 29
    }
    dynamicFeatures += ":both"
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    implementation(project(":wearlib"))
}
