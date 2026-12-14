plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "com.example.ignored"
    compileSdk = 35
}

dependencies {
    implementation(libs.example.images)
    api(libs.example.core)
}
