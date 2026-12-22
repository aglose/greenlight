plugins {
    id("com.android.application")
}

android {
    namespace = "test.own_function"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        fun resConfigs(vararg names: String) = check(names.size == 1)
        resConfigs("hdpi")
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
