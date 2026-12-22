plugins {
    id("com.android.library")
}

android {
    namespace = "test.cp_nontransitive"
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

configurations.matching { it.name.startsWith("debug") && it.name.endsWith("Classpath") }.configureEach { isTransitive = false }
dependencies {
    debugImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing-manifest:1.9.2")
}
