plugins {
    id("com.android.test")
}

android {
    namespace = "test.testmod"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 29
    }
    targetProjectPath = ":base"
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
