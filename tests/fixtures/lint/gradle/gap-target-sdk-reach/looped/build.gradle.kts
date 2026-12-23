plugins {
    id("com.android.application")
}

android {
    namespace = "test.looped"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 31
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    listOf(":wearlib").forEach { implementation(project(it)) }
}
