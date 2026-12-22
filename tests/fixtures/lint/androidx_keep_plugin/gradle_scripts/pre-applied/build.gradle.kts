plugins {
    id("com.android.library")
}

android {
    namespace = "test.pre_applied"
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
    listOf("androidx.annotation.keep").forEach { apply(plugin = it) }
}

dependencies {
    implementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}
