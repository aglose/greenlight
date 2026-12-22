plugins {
    id("com.android.application")
}

android {
    namespace = "test.annotated"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        @Suppress("DEPRECATION")
        resourceConfigurations += "hdpi"
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
