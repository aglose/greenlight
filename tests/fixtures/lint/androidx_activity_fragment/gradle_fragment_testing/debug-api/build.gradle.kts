plugins {
    id("com.android.library")
}

android {
    namespace = "test.debug_api"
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
    debugApi("androidx.fragment:fragment-testing:1.9.2")
}
