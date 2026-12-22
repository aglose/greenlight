plugins {
    id("com.android.library")
}

android {
    namespace = "test.through_impl"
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
    implementation(project(":impl"))
    androidTestImplementation("androidx.fragment:fragment-testing:1.9.2")
}
