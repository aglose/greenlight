plugins {
    id("com.android.application")
}

android {
    namespace = "test.adddep"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 29
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    add("implementation", project(":wearlib"))
}
