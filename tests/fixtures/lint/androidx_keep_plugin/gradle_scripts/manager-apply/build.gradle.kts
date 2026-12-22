plugins {
    id("com.android.library")
}

android {
    namespace = "test.manager_apply"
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
    pluginManager.apply("androidx.annotation.keep")
}

dependencies {
    implementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}
