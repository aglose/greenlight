plugins {
    id("com.android.library")
}

android {
    namespace = "test.low2"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_6
    }
    lint {
        checkOnly += listOf("LifecycleAnnotationProcessorWithJava8")
        abortOnError = false
        xmlReport = true
    }
}

val probe by configurations.creating

dependencies {
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
}
