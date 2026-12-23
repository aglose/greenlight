plugins {
    id("com.android.library")
}

android {
    namespace = "test.v1_1"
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
    implementation("androidx.compose.ui:ui-test-manifest:1.1.1")
}
