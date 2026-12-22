// A module of tests, by its convention plugin: lint does not run in it.
plugins {
    id("test.testing")
}

android {
    namespace = "test.test"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
    }
}

val probe by configurations.creating

dependencies {
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
}
