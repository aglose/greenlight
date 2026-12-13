plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "com.example.variants"
    compileSdk = 35
}

android {
    flavorDimensions += "tier"
    productFlavors {
        create("free")
    }
}

val freeDebugImplementation = configurations.maybeCreate("freeDebugImplementation")
val customConfig by configurations.creating
val kapt by configurations.creating
val ksp by configurations.creating

dependencies {
    implementation(libs.example.images)
    api(libs.example.images)
    compileOnly(libs.example.images)
    runtimeOnly(libs.example.images)
    debugImplementation(libs.example.images)
    releaseImplementation(libs.example.images)
    freeDebugImplementation(libs.example.images)
    testImplementation(libs.example.images)
    androidTestImplementation(libs.example.images)
    ksp(libs.example.images)
    kapt(libs.example.images)
    annotationProcessor(libs.example.images)
    customConfig(libs.example.images)
    implementation("com.example:images:1.0.0")
    ksp("com.example:images:1.0.0")
}
