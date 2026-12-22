plugins {
    id("com.android.application")
}

android {
    namespace = "test.last"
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
            resourceConfigurations += "hdpi"
        }
        create("beta") {
            dimension = "stage"
        }
        create("prod") {
            dimension = "stage"
            resourceConfigurations += "xhdpi"
        }
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
