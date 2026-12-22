plugins {
    id("com.android.application")
}

android {
    namespace = "test.returned"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        if (providers.gradleProperty("dpi").orNull == null) return@defaultConfig
        resourceConfigurations += "hdpi"
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
