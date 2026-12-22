plugins {
    id("com.android.library")
}

android {
    namespace = "test.noinspection_first"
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
        // noinspection MissingKeepAnnotationPlugin
        implementation("androidx.annotation.keep:keep:1.0.0")
    }
}

dependencies {
    implementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}
