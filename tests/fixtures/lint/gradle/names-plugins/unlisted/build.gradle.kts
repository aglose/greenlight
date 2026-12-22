// A dynamic feature no application lists: it is in no report.
plugins {
    id("com.android.dynamic-feature")
}

android {
    namespace = "test.unlisted"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += listOf("BomWithoutPlatform", "GradleDeprecatedConfiguration")
        abortOnError = false
        xmlReport = true
    }
}

val fooCompile by configurations.creating
val fooProvided by configurations.creating

dependencies {
    fooProvided("androidx.compose:compose-bom:1.0")
    fooCompile("com.example:a:1.0")
    fooProvided("com.example:a:1.0")
}

dependencies {
    implementation(project(":plain"))
}
