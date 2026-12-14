plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "com.example.root"
    compileSdk = 35
}

dependencies {
    implementation(libs.example.images)
    implementation(libs.example.core)
}
