plugins {
    id("com.android.library")
}

android {
    namespace = "test.removed"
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

configurations.named("debugImplementation") { dependencies.all { } }
afterEvaluate { configurations["debugImplementation"].dependencies.removeIf { it.name == "fragment-testing" } }
dependencies {
    debugImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing-manifest:1.9.2")
}
