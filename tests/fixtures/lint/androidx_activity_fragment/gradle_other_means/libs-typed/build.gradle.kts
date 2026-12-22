plugins {
    id("com.android.library")
}

android {
    namespace = "test.libs_typed"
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

val libs = the<org.gradle.accessors.dm.LibrariesForDeps>()

dependencies {
    debugImplementation(libs.testing)
    androidTestImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing-manifest:1.9.2")
}
