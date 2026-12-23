plugins {
    id("com.android.application")
}

android {
    namespace = "test.swap29"
    compileSdk = 37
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

dependencies {
    implementation(project(":wearlib"))
}

configurations.all {
    resolutionStrategy.dependencySubstitution {
        substitute(project(":wearlib")).using(project(":empty"))
    }
}
