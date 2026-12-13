plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "com.example.crlf"
    compileSdk = 35
}

dependencies {
    implementation(libs.example.images)
    /* é */ api(libs.example.core)
    implementation(
        "com.example:core:1.0.0"
    )
}
