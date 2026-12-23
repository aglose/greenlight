plugins {
    id("com.android.application")
}

android {
    namespace = "test.flavors"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
        targetSdk = 41
    }
    flavorDimensions += "d"
    productFlavors {
        create("abTest") { dimension = "d" }
        create("prod") { dimension = "d" }
    }
    lint {
        checkOnly += "MissingPurpose"
        checkOnly += "InvalidPurposeString"
        abortOnError = false
        xmlReport = true
    }
}
