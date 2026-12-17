plugins {
    id("com.android.library")
}

android {
    namespace = "test.nio"
    compileSdk = 35
    defaultConfig {
        minSdk = 23
    }
    lint {
        checkOnly += "CoreLibDesugaringV1"
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    implementation("com.android.tools:desugar_jdk_libs_configuration:1.2.2")
}
