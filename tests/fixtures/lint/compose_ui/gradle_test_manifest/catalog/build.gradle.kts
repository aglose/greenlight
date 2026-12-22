plugins {
    id("com.android.library")
}

android {
    namespace = "test.catalog"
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

dependencies {
    debugImplementation(libs.ui.test.manifest)
    androidTestImplementation(libs.ui.test.manifest)
    androidTestImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
}
