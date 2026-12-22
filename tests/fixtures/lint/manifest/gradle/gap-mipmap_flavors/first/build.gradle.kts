plugins {
    id("com.android.application")
}

android {
    namespace = "test.first"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
    }
    flavorDimensions += listOf("price", "stage")
    productFlavors {
        create("free") {
            dimension = "price"
            resConfigs("en", "hdpi")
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
