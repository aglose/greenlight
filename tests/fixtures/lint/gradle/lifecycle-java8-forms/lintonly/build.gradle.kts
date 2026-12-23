// No Java plugin: lint has nothing to run on.
plugins {
    id("com.android.lint")
}

val probe by configurations.creating

dependencies {
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
}
