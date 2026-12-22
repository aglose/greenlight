plugins {
    id("com.android.application")
}

android {
    namespace = "test.own"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "hdpi"
    }
    flavorDimensions += listOf("price", "stage")
    productFlavors {
        create("free") {
            dimension = "price"
        }
        create("paid") {
            dimension = "price"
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
