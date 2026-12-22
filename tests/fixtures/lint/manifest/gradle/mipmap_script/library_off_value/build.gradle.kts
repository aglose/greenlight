plugins {
    id("com.android.library")
}

val resources = false

android {
    namespace = "test.library_off_value"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "hdpi"
    }
    androidResources { enable = resources }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
