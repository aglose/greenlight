plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "test.gaps"
    compileSdk = 37
    defaultConfig { minSdk = 24 }
    lint {
        checkOnly += listOf("Aligned16KB", "GlobalOptionInConsumerRules")
        abortOnError = false
        xmlReport = true
        ignoreTestSources = true
    }
}

val constant = "f-constant"

dependencies {
    implementation("com.acme:f-plain:1.0")
    compileOnly("com.acme:f-compile-only:1.0")
    implementation("""com.acme:f-raw:1.0""")
    implementation("com.acme:$constant:1.0")
    implementation("com.acme:f-api:1.0")
}
