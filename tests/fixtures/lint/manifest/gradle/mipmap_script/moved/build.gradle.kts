plugins {
    id("com.android.application")
}

android {
    namespace = "test.moved"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "hdpi"
    }
    sourceSets {
        getByName("main") {
            manifest.srcFile("other/AndroidManifest.xml")
        }
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
