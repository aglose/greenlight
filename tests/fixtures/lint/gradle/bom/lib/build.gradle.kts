// The same in a library's script.
plugins {
    id("com.android.library")
}

android {
    namespace = "test.lib"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += listOf("BomWithoutPlatform")
        abortOnError = false
        xmlReport = true
    }
}

val probeImplementation by configurations.creating

dependencies {
    probeImplementation(libs.compose.bom)
}
