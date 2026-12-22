plugins {
    id("com.android.library")
}

android {
    namespace = "test.is_default"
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

android { buildTypes { release { isDefault = true } } }
dependencies {
    debugImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
    androidTestImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
}
