plugins {
    id("com.android.library")
}

android {
    namespace = "test.conf_exclude"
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

configurations.configureEach {
    if (name.startsWith("debug")) {
        exclude(group = "androidx.fragment", module = "fragment-testing")
        exclude(group = "androidx.fragment", module = "fragment-testing-manifest")
    }
}
dependencies {
    debugImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing-manifest:1.9.2")
}
