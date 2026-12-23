// lint does not run in it.
plugins {
    `java-library`
}

if (System.getenv("NOPE1") != null) {
    apply(plugin = "com.android.library")
}

dependencies {
    annotationProcessor("androidx.lifecycle:lifecycle-compiler:2.8.0")
}
