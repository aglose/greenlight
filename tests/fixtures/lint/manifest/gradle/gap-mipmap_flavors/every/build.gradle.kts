plugins {
    id("com.android.application")
}

android {
    namespace = "test.every"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
    }
    flavorDimensions += listOf("price", "stage")
    productFlavors {
        create("free") {
            dimension = "price"
            resourceConfigurations += "hdpi"
        }
        create("paid") {
            dimension = "price"
            resourceConfigurations += listOf("xhdpi", "en")
        }
        create("beta") {
            dimension = "stage"
        }
        create("prod") {
            dimension = "stage"
        }
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
