plugins {
    id("com.android.library")
}

android {
    namespace = "test.crlf"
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

if (version == "never") {
    /* é漢 */ dependencies { /* é漢 */ implementation("androidx.annotation.keep:keep:1.0.0-alpha01") }
}

dependencies {
    implementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}
