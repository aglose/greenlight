// A JVM library with Android Lint of its own.
plugins {
    `java-library`
    id("com.android.lint")
}

dependencies {
    implementation(libs.example.images)
    api("com.example:core:1.0.0")
}
