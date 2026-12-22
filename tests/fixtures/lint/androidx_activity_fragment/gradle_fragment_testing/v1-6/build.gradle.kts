plugins {
    id("com.android.library")
}

android {
    namespace = "test.v1_6"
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
    implementation("androidx.fragment:fragment-testing:1.6.0")
    api("androidx.fragment:fragment-testing-manifest:1.6.0")
}
