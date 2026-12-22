plugins {
    id("com.android.dynamic-feature")
}

android {
    namespace = "test.feature"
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

val fooCompile by configurations.creating
val testFooCompile by configurations.creating
val fooProvided by configurations.creating

dependencies {
    fooCompile("com.example:a:1.0")
    testFooCompile("com.example:a:1.0")
    fooProvided("com.example:a:1.0")
}

dependencies {
    implementation(project(":base"))
}
