plugins {
    id("com.android.application")
}

android {
    namespace = "test.function"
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

fun wear(path: String) = dependencies.add("implementation", dependencies.project(path))
wear(":wearlib")
