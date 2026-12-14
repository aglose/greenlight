plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "com.example.app"
    compileSdk = 35
}

dependencies {
    implementation(libs.example.images)
    implementation(libs.example.core)
}
