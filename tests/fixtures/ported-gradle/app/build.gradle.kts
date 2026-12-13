plugins {
    alias(libs.plugins.android.application)
}

android {
    namespace = "com.example.app"
    compileSdk = 35
}

dependencies {
    implementation(libs.example.core)
    implementation(libs.example.images)
    debugImplementation(/* only to debug */ libs.example.images)
    // noinspection SampleOnlyDependency
    testImplementation(libs.example.images)
    implementation("com.example:images:1.0.0")
    constraints {
        implementation(libs.example.images)
    }
}
