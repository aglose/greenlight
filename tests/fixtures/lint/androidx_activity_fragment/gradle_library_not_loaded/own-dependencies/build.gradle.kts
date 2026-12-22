plugins {
    id("com.android.library")
}

android {
    namespace = "test.own_dependencies"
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

class Fake { fun debugImplementation(s: Any) {}; fun androidTestImplementation(s: Any) {} }
fun dependencies(b: Fake.() -> Unit) {}
dependencies {
    debugImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing-manifest:1.9.2")
}
