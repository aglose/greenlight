plugins {
    id("com.android.library")
}

android {
    namespace = "test.own_version"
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
    debugImplementation("androidx.compose.ui:ui-test-manifest:1.13.1") { version { strictly("1.1.1") } }
    androidTestImplementation("androidx.compose.ui:ui-test-manifest")
}
