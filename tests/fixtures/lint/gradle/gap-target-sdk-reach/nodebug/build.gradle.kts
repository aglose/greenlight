plugins {
    id("com.android.application")
}

android {
    namespace = "test.nodebug"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 31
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

androidComponents {
    beforeVariants(selector().withBuildType("debug")) { it.enable = false }
}
