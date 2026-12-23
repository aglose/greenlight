plugins {
    id("test.application")
}

android {
    namespace = "test.convapp"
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
