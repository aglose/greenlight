plugins {
    id("com.android.library")
}

android {
    namespace = "test.impl"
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
    implementation("androidx.fragment:fragment-testing:1.9.2")
}
