plugins {
    id("com.android.library")
}

android {
    namespace = "test.excluded"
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
    debugImplementation("androidx.fragment:fragment-testing:1.9.2") {
        exclude(group = "androidx.fragment", module = "fragment-testing-manifest")
    }
    androidTestImplementation("androidx.fragment:fragment-testing-manifest:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing:1.9.2")
}
