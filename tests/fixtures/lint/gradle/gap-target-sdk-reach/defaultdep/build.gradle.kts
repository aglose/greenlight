plugins {
    id("com.android.application")
}

android {
    namespace = "test.defaultdep"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 31
    }
    buildTypes {
        release {
            isDefault = true
        }
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    releaseImplementation(project(":wearlib"))
}
