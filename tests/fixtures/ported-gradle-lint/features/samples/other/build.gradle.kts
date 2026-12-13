plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "com.example.other"
    compileSdk = 35
}

dependencies {
    implementation(libs.example.images)
}
