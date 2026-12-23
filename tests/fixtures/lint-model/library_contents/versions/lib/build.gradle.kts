plugins {
    id("com.android.library")
}

android {
    namespace = "test.lib"
    compileSdk = 37
    defaultConfig { minSdk = 24 }
    flavorDimensions += "d"
    productFlavors {
        create("current")
        create("older") { isDefault = true }
    }
    lint {
        checkOnly += listOf("Aligned16KB", "GlobalOptionInConsumerRules")
        abortOnError = false
        xmlReport = true
        ignoreTestSources = true
    }
}

dependencies {
    "currentImplementation"(libs.ar)
    "olderImplementation"("com.google.ar:core:1.42.0")
    implementation(libs.both)
    implementation("com.acme:both:1.0")
}
