plugins {
    id("com.android.library")
}

android {
    namespace = "test.android_test_only"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += "MissingKeepAnnotationPlugin"
        disable += setOf("ObsoleteLintCustomCheck", "UnknownIssueId")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    androidTestImplementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}
