plugins {
    id("com.android.library")
}

android {
    namespace = "test.no_debug"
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

androidComponents { beforeVariants(selector().withBuildType("debug")) { it.enable = false } }
dependencies {
    debugImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
    androidTestImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
}
