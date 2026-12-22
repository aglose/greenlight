plugins {
    id("com.android.library")
}

android {
    namespace = "test.debug_and_tests"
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
    debugImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
    androidTestImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
    testImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
    releaseImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
    testDebugImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
    androidTestApi("androidx.compose.ui:ui-test-manifest:1.13.1")
    compileOnly("androidx.compose.ui:ui-test-manifest:1.13.1")
    annotationProcessor("androidx.compose.ui:ui-test-manifest:1.13.1")
    compileOnlyApi("androidx.compose.ui:ui-test-manifest:1.13.1")
}
