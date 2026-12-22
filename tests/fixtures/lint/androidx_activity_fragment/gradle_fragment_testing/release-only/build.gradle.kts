plugins {
    id("com.android.library")
}

android {
    namespace = "test.release_only"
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
    releaseImplementation("androidx.fragment:fragment-testing:1.9.2")
}
