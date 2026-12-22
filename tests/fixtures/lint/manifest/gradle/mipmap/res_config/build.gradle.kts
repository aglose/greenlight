plugins {
    id("com.android.application")
}

android {
    namespace = "test.res_config"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resConfig("mdpi")
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
