plugins {
    id("com.android.library")
}

android {
    namespace = "test.extends_from"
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

afterEvaluate {
    configurations.named { it == "debugRuntimeClasspath" || it == "debugCompileClasspath" }.configureEach { setExtendsFrom(emptyList()) }
}

dependencies {
    debugImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing-manifest:1.9.2")
}
