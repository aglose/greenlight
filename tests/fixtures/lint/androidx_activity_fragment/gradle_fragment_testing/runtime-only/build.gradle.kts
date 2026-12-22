plugins {
    id("com.android.library")
}

android {
    namespace = "test.runtime_only"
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
    runtimeOnly("androidx.fragment:fragment-testing:1.9.2")
}
