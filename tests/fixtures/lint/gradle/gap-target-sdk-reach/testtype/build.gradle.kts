plugins {
    id("com.android.application")
}

android {
    namespace = "test.testtype"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 29
    }
    testBuildType = "staging"
    buildTypes {
        create("staging") {
            initWith(getByName("debug"))
        }
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    debugImplementation(project(":wearlib"))
}
