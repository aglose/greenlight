plugins {
    id("com.android.library")
}

android {
    namespace = "test.test_only"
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
    testImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
}
