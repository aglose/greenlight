plugins {
    id("com.android.library")
}

android {
    namespace = "test.types"
    compileSdk = 37
    defaultConfig { minSdk = 24 }
    buildTypes { create("attest") }
    lint {
        checkOnly += listOf("Aligned16KB", "GlobalOptionInConsumerRules")
        abortOnError = false
        xmlReport = true
        ignoreTestSources = true
    }
}

dependencies {
    "attestImplementation"("com.acme:f-plain:1.0")
    implementation("com.acme:f-api:1.0")
}
