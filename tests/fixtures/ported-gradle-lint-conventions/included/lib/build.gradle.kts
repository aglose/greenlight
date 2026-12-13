// An Android library of another build (`includeBuild("included")`): `gradle lint` of this one does
// not analyse it.
plugins {
    id("com.android.library") version "9.6.0-alpha02"
}

android {
    namespace = "com.example.included"
    compileSdk = 35
}

dependencies {
    implementation("com.example:images:1.0.0")
}
