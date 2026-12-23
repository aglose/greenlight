plugins {
    id("com.android.library")
}

android {
    namespace = "test.crlf"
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
    /* é😀 */ implementation("com.acme:f-plain:1.0")
    	implementation("com.acme:f-api:1.0")
    implementation(/* x */ "com.acme:f-twice:1.0")
    implementation(
        "com.acme:both:1.0",
    )
}
