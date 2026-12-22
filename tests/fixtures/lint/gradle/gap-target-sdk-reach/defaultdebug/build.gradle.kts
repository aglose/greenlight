plugins {
    id("com.android.application")
}

android {
    namespace = "test.defaultdebug"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 29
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
