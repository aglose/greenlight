// lint does not run in it.
plugins {
    `java-library`
    id("com.android.library") apply false
}

dependencies {
    annotationProcessor("androidx.lifecycle:lifecycle-compiler:2.8.0")
}
