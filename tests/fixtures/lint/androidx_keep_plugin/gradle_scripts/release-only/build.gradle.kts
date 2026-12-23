plugins {
    id("com.android.library")
}

android {
    namespace = "test.release_only"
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
    releaseImplementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}
