plugins {
    id("com.android.application")
}

android {
    namespace = "test.chosen"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
    }
    flavorDimensions += listOf("price", "stage")
    productFlavors {
        create("free") {
            dimension = "price"
        }
        create("paid") {
            dimension = "price"
            isDefault = true
            resourceConfigurations += "hdpi"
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
