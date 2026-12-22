plugins {
    id("com.android.library")
}

android {
    namespace = "test.keep_android"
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
    api("androidx.annotation.keep:keep-android:1.0.0-alpha01")
}
