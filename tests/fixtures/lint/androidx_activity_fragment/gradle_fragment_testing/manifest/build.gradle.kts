plugins {
    id("com.android.library")
}

android {
    namespace = "test.manifest"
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
}
