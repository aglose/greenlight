plugins {
    id("com.android.library")
}

android {
    namespace = "test.none"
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
    implementation("androidx.annotation:annotation:1.9.1")
}
