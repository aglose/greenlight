plugins {
    id("com.android.application")
}

android {
    namespace = "test.flavormain"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 29
    }
    flavorDimensions += "kind"
    productFlavors {
        create("paid") { dimension = "kind" }
        create("free") { dimension = "kind" }
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
