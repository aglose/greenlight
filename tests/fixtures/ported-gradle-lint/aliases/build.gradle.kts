plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "com.example.aliases"
    compileSdk = 35
}

val version = "1.0.0"

// Not on a classpath: lint resolves what is, and the stub repository has no such artifact.
val extras by configurations.creating

dependencies {
    implementation(libs.example.images)
    implementation(libs.example.images.extra)
    implementation(libs.example.ui.compose.material)
    implementation(libs.bundles.ui)
    implementation(deps.extra)
    implementation(deps.images)
    extras("com.example:images")
    implementation("com.example:images:1.0.0")
    extras("com.example:images:1.0.0@aar")
    extras("com.example:images:1.0.0:sources@jar")
    implementation("com.example:images:$version")
    implementation("com.example:images:${version}")
    implementation((libs.example.images))
    implementation(libs.example.images
    )
    implementation(
        libs.example.images,
    )
    implementation(
        "com.example:images:1.0.0",
    )
}
