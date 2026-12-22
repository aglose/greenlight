plugins {
    id("com.android.application")
}

android {
    namespace = "test.locales"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += setOf("en", "fr")
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
