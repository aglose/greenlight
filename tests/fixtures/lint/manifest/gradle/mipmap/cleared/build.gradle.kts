plugins {
    id("com.android.application")
}

android {
    namespace = "test.cleared"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "hdpi"
        resourceConfigurations.clear()
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
