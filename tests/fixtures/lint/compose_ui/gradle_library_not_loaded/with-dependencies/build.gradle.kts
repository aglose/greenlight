plugins {
    id("com.android.library")
}

android {
    namespace = "test.with_dependencies"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += "TestManifestGradleConfiguration"
        disable += setOf("ObsoleteLintCustomCheck", "UnknownIssueId")
        abortOnError = false
        xmlReport = true
    }
}

configurations.configureEach { withDependencies { removeAll { it.name == "ui-test-manifest" } } }
dependencies {
    implementation("androidx.compose.ui:ui-test-manifest:1.13.1")
    androidTestImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
}
