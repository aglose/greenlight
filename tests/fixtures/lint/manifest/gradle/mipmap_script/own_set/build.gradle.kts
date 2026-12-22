plugins {
    id("com.android.application")
}

android {
    namespace = "test.own_set"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        val resourceConfigurations = mutableSetOf("en")
        resourceConfigurations += "hdpi"
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
