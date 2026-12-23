plugins {
    id("com.android.library")
}

android {
    namespace = "test.replaced"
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

dependencies { modules { module("androidx.fragment:fragment-testing") { replacedBy("androidx.annotation:annotation") } } }
dependencies {
    debugImplementation("androidx.fragment:fragment-testing:1.9.2")
    debugImplementation("androidx.annotation:annotation:1.9.0")
    androidTestImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing-manifest:1.9.2")
}
