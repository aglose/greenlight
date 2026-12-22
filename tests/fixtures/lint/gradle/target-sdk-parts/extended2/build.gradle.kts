plugins {
    id("com.android.application")
}

android {
    namespace = "test.extended2"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
        targetSdk = 31
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    testImplementation(project(":wearlib"))
}

configurations.debugImplementation {
    extendsFrom(configurations.testImplementation.get())
}
