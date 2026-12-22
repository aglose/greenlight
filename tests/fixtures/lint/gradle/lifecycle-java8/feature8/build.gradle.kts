plugins {
    id("com.android.dynamic-feature")
}

android {
    namespace = "test.feature8"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += listOf("LifecycleAnnotationProcessorWithJava8")
        abortOnError = false
        xmlReport = true
    }
}

val probe by configurations.creating

dependencies {
    implementation(project(":app"))
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
}
