plugins {
    id("com.android.application")
}

android {
    namespace = "test.filters"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
    }
    androidResources {
        localeFilters += listOf("en")
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
