plugins {
    id("com.android.application")
}

android {
    namespace = "test.aliased"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        val kept = resourceConfigurations
        resourceConfigurations += "hdpi"
        kept.clear()
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
