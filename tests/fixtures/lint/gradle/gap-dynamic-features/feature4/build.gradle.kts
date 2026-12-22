plugins {
    id("com.android.dynamic-feature")
}

android {
    namespace = "test.feature4"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += listOf("GradleDeprecatedConfiguration")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    implementation(project(":reads"))
}
