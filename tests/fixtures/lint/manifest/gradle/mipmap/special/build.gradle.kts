plugins {
    id("com.android.library")
}

android {
    namespace = "test.special"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += listOf("nodpi", "anydpi", "tvdpi", "en")
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
