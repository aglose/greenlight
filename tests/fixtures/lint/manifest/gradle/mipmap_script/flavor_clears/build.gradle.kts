plugins {
    id("com.android.application")
}

android {
    namespace = "test.flavor_clears"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "hdpi"
    }
    flavorDimensions += "price"
    productFlavors {
        create("free") {
            resourceConfigurations.clear()
        }
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
