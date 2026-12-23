plugins {
    id("com.android.library")
}

android {
    namespace = "test.conf_exclude"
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
    if (name.startsWith("debug")) {
        exclude(group = "androidx.compose.ui", module = "ui-test-manifest")
    }
}
dependencies {
    debugImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
    androidTestImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
}
