plugins {
    id("com.android.library")
}

android {
    namespace = "test.manifest_of_api"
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
    implementation("androidx.fragment:fragment-testing-manifest:1.9.2")
    implementation("androidx.fragment:fragment-testing:1.9.2")
    api("androidx.fragment:fragment-testing-manifest:1.9.2")
}
