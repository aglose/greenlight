plugins {
    id("com.android.library")
}

android {
    namespace = "test.version_variable"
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

val keep = "1.0.0-alpha01"

dependencies {
    implementation("androidx.annotation.keep:keep:$keep")
}
