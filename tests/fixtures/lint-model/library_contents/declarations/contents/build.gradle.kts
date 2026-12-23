plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "test.contents"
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
    implementation("com.acme:c-16k:1.0")
    implementation("com.acme:c-32-bad-64-good:1.0")
    implementation("com.acme:c-32-bit:1.0")
    implementation("com.acme:c-64k:1.0")
    implementation("com.acme:c-8k:1.0")
    implementation("com.acme:c-align-0:1.0")
    implementation("com.acme:c-align-1:1.0")
    implementation("com.acme:c-big-endian:1.0")
    implementation("com.acme:c-cut-header:1.0")
    implementation("com.acme:c-cut-second:1.0")
    implementation("com.acme:c-cut-table:1.0")
    implementation("com.acme:c-far-table:1.0")
    implementation("com.acme:c-negative-count:1.0")
    implementation("com.acme:c-no-load:1.0")
    implementation("com.acme:c-not-elf:1.0")
    implementation("com.acme:c-order:1.0")
    implementation("com.acme:c-other-name:1.0")
    implementation("com.acme:c-relro:1.0")
    implementation("com.acme:c-sections-over:1.0")
    implementation("com.acme:c-table-inside:1.0")
    implementation("com.acme:c-wide-entries:1.0")
    implementation("com.acme:c-x86:1.0")
    implementation("com.acme:k-allowed:1.0")
    implementation("com.acme:k-bom:1.0")
    implementation("com.acme:k-case:1.0")
    implementation("com.acme:k-commented:1.0")
    implementation("com.acme:k-cr:1.0")
    implementation("com.acme:k-crlf:1.0")
    implementation("com.acme:k-empty:1.0")
    implementation("com.acme:k-flatten:1.0")
    implementation("com.acme:k-flatten-bare:1.0")
    implementation("com.acme:k-glued-comment:1.0")
    implementation("com.acme:k-hash-args:1.0")
    implementation("com.acme:k-last:1.0")
    implementation("com.acme:k-latin1:1.0")
    implementation("com.acme:k-letters:1.0")
    implementation("com.acme:k-nbsp:1.0")
    implementation("com.acme:k-nel:1.0")
    implementation("com.acme:k-repackage:1.0")
    implementation("com.acme:k-repackage-comment:1.0")
    implementation("com.acme:k-repackage-quotes:1.0")
    implementation("com.acme:k-space:1.0")
    implementation("com.acme:k-two-banned:1.0")
    implementation("com.acme:k-two-on-a-line:1.0")
    implementation("com.acme:k-vt:1.0")
}
