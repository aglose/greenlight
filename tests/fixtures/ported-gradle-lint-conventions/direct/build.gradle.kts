// An Android library by the plugin's id (on the build's classpath through build-logic).
plugins {
    id("com.android.library")
}

android {
    namespace = "com.example.direct"
    compileSdk = 35
}

dependencies {
    implementation(libs.example.images)
}
