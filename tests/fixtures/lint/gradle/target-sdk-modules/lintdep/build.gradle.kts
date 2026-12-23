plugins {
    id("com.android.application")
}

android {
    namespace = "test.lintdep"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 30
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    add("implementation", project(":plainlib"))
}
