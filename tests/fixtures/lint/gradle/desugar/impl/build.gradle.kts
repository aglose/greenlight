plugins {
    id("com.android.library")
}

android {
    namespace = "test.impl"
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
    implementation("com.android.tools:desugar_jdk_libs:1.0.10")
}
