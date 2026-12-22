plugins {
    id("com.android.library")
}

android {
    namespace = "test.apply_other"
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
    apply(plugin = "androidx.annotation.keep.other")
}

dependencies {
    implementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}
