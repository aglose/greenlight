plugins {
    id("com.android.application")
}

android {
    namespace = "test.res_configs"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resConfigs("en", "ldpi")
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
