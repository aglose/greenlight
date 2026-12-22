// The project whose run reads the catalog: the first catalog entry of a library with a problem gets its
// finding, the others are looked for here, and what no script names is at a path in the Gradle cache.
plugins {
    alias(libs.plugins.android.application)
}

android {
    namespace = "test.app"
    compileSdk = 37
    defaultConfig { minSdk = 24 }
    lint {
        checkOnly += listOf("Aligned16KB", "GlobalOptionInConsumerRules")
        abortOnError = false
        xmlReport = true
        ignoreTestSources = true
    }
}

dependencies {
    implementation(libs.zkeep)
    implementation(libs.second.keep)
    implementation(libs.so)
    implementation(libs.second.so)
    implementation(libs.both)
    implementation("com.acme:both:1.0")
    implementation("com.acme:in-both-places:1.0")
    implementation("com.acme:brings-hidden:1.0")
    implementation("com.acme:f-bumps:1.0")
}
