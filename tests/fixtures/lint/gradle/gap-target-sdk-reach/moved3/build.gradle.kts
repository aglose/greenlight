plugins {
    id("com.android.application")
}

android {
    namespace = "test.moved3"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 31
    }
    sourceSets {
        getByName("main") {
            manifest {
                srcFile("../wearlib/src/main/AndroidManifest.xml")
            }
        }
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
