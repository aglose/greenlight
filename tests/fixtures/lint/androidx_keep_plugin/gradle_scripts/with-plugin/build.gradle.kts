plugins {
    id("com.android.library")
}

android {
    namespace = "test.with_plugin"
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

fun never() {
    plugins.withId("androidx.annotation.keep") { }
}

dependencies {
    implementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}
