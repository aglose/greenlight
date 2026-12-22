plugins {
    id("com.android.test")
}

android {
    namespace = "test.tests"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "hdpi"
    }
    targetProjectPath = ":one"
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
