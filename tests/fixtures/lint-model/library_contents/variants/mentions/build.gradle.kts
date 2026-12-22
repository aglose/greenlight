plugins {
    id("com.android.library")
}

android {
    namespace = "test.mentions"
    compileSdk = 37
    defaultConfig { minSdk = 24 }
    lint {
        checkOnly += listOf("Aligned16KB", "GlobalOptionInConsumerRules")
        abortOnError = false
        xmlReport = true
        ignoreTestSources = true
    }
}

fun note(library: String) = library

dependencies {
    note("com.acme:f-api:1.0")
    implementation("com.acme:f-api:1.0")
    if (true) { implementation("com.acme:f-debug:1.0") }
    implementation("com.acme:f-debug:1.0")
    listOf(1).forEach { note("com.acme:f-release:1.0") }
    implementation("com.acme:f-release:1.0")
    extra["x"] = "com.acme:f-named:1.0"
    implementation("com.acme:f-named:1.0")
    val y = note("com.acme:f-lambda:1.0")
    implementation("com.acme:f-lambda:1.0")
    note("com.acme:f-two-args:1.0") + "x"
    implementation("com.acme:f-two-args:1.0")
    constraints { implementation("com.acme:f-twice:1.0") }
    implementation("com.acme:f-twice")
    implementation("com.acme:both:1.0") { because("com.acme:f-plus:1.0") }
    implementation("com.acme:f-plus:1.0")
    implementation("com.acme:both:1.0")
    implementation("com.acme", "f-block", "1.0")
    implementation("com.acme:f-block:1.0")
}
