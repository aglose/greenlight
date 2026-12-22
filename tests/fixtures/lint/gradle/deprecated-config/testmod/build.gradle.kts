// A test-only module: it has no lint task.
plugins {
    id("com.android.test")
}

android {
    namespace = "test.testmod"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    targetProjectPath = ":app"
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
