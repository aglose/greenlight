plugins {
    id("com.android.library")
}

android {
    namespace = "test.flavors"
    compileSdk = 37
    defaultConfig { minSdk = 24 }
    flavorDimensions += "d"
    productFlavors {
        create("latest")
        create("stable")
    }
    lint {
        checkOnly += listOf("Aligned16KB", "GlobalOptionInConsumerRules")
        abortOnError = false
        xmlReport = true
        ignoreTestSources = true
    }
}

dependencies {
    // lint analyses `latestDebug`, which does not have it.
    "stableImplementation"("com.acme:f-plain:1.0")
    "latestImplementation"("com.acme:f-debug:1.0")
    implementation("com.acme:f-api:1.0")
    implementation("com.acme:both:1.0")
}
