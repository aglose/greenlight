plugins {
    id("com.android.application")
}

android {
    namespace = "test.extended"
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
    compileOnly(project(":wearlib"))
}

configurations {
    implementation {
        extendsFrom(configurations.compileOnly.get())
    }
}
