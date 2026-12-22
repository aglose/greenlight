plugins {
    id("com.android.library")
}

android {
    namespace = "test.test_first"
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
    testImplementation("androidx.annotation.keep:keep:1.0.0-alpha01")
    debugImplementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}
