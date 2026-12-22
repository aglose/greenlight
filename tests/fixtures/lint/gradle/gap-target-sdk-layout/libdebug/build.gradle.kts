plugins {
    id("com.android.library")
}

android {
    namespace = "test.libdebug"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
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
