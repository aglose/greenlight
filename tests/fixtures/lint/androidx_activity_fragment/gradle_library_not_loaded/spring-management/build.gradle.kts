plugins {
    id("com.android.library")
    id("io.spring.dependency-management") version "1.1.7"
}

android {
    namespace = "test.spring_management"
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

dependencyManagement { overriddenByDependencies(false); dependencies { dependency("androidx.fragment:fragment-testing:1.2.0") } }
dependencies {
    debugImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing-manifest:1.9.2")
}
