plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "test.forms"
    compileSdk = 37
    defaultConfig { minSdk = 24 }
    lint {
        checkOnly += listOf("Aligned16KB", "GlobalOptionInConsumerRules")
        abortOnError = false
        xmlReport = true
        ignoreTestSources = true
    }
}

val v = "1.0"
val reference = "com.acme:f-reference:1.0"

dependencies {
    implementation("com.acme:f-plain:1.0")
    api("com.acme:f-api:1.0")
    debugImplementation("com.acme:f-debug:1.0")
    releaseImplementation("com.acme:f-release:1.0")
    testImplementation("com.acme:f-test-first:1.0")
    implementation("com.acme:f-test-first:1.0")
    runtimeOnly("com.acme:f-runtime-only:1.0")
    implementation("com.acme:f-at-aar:1.0@aar")
    implementation("com.acme:f-plus:" + "1.0")
    "implementation"("com.acme:f-string-callee:1.0")
    implementation("com.acme:f-lambda:1.0") { isTransitive = false }
    add("implementation", "com.acme:f-two-args:1.0")
    implementation(dependencyNotation = "com.acme:f-named:1.0")
    implementation("com.acme:f-template:$v")
    implementation(reference)
    implementation(("com.acme:f-parens:1.0"))
    @Suppress("Aligned16KB")
    implementation("com.acme:f-suppressed:1.0")
    //noinspection Aligned16KB
    implementation("com.acme:f-noinspection:1.0")
    implementation("com.acme:f-twice:1.0")
    implementation("com.acme:f-twice:1.0")
    run { implementation("com.acme:f-block:1.0") }
    implementation("com.acme:f-bumped:1.0")
    implementation("com.acme:f-bumps:1.0")
}
