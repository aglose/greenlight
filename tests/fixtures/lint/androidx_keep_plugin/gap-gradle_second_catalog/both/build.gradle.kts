plugins {
    id("com.android.library")
}

android {
    namespace = "test.both"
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
    implementation(more.keep)
    implementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}
