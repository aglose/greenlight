plugins {
    id("com.android.library")
}

android {
    namespace = "test.version_variable"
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

val fragment = "1.9.2"

dependencies {
    debugImplementation("androidx.fragment:fragment-testing:$fragment")
    androidTestImplementation("androidx.fragment:fragment-testing:$fragment")
}
