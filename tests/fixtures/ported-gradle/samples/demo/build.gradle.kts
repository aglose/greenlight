plugins {
    alias(libs.plugins.android.application)
}

android {
    namespace = "com.example.demo"
    compileSdk = 35
}

dependencies {
    implementation(libs.example.images)
}
