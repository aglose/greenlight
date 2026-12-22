plugins {
    id("com.android.library")
}

android {
    namespace = "test.first"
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
    dependencies {
        implementation("androidx.annotation.keep:keep:1.0.0")
        implementation("androidx.annotation.keep:keep:1.0.1")
    }
}

dependencies {
    implementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}
