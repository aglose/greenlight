plugins {
    id("com.android.library")
}

android {
    namespace = "test.manifest_1_5"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += "FragmentGradleConfiguration"
        disable += setOf("ObsoleteLintCustomCheck", "UnknownIssueId")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    debugImplementation("androidx.fragment:fragment-testing:1.5.7")
    testImplementation("androidx.fragment:fragment-testing-manifest:1.6.0")
}
