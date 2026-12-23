plugins {
    id("com.android.library")
}

android {
    namespace = "test.force"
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

configurations.configureEach {
    resolutionStrategy { force("androidx.compose.ui:ui-test-manifest:1.1.1") }
}
dependencies {
    debugImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
    androidTestImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
}
