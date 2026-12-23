plugins {
    id("com.android.library")
}

android {
    namespace = "test.lib"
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
    implementation("com.acme:cat-so:1.0")
    implementation("com.acme:cat-second-so:1.0")
    implementation("com.acme:f-plain:1.0")
}
