plugins {
    id("com.android.application")
}

android {
    namespace = "test.conditional"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        if (providers.gradleProperty("all").orNull == null) {
            resourceConfigurations += "hdpi"
        }
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
