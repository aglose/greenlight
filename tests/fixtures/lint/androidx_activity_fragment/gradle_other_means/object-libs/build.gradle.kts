plugins {
    id("com.android.library")
}

android {
    namespace = "test.object_libs"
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

object libs { val testing = "androidx.fragment:fragment-testing:1.2.0" }

dependencies {
    debugImplementation(libs.testing)
    androidTestImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing-manifest:1.9.2")
}
