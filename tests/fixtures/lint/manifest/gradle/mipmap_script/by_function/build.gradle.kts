plugins {
    id("com.android.application")
}

fun strip() {
    android.defaultConfig.resourceConfigurations.clear()
}

android {
    namespace = "test.by_function"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "hdpi"
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}

strip()
