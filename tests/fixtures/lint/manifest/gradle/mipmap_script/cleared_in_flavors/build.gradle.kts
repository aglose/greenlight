plugins {
    id("com.android.application")
}

android {
    namespace = "test.cleared_in_flavors"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "hdpi"
    }
    flavorDimensions += "price"
    productFlavors {
        create("free") {}
        defaultConfig {
            resourceConfigurations.clear()
        }
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
