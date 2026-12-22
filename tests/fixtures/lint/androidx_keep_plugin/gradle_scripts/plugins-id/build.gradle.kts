plugins {
    id("com.android.library")
}

android {
    namespace = "test.plugins_id"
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
    fun plugins(b: () -> Unit) {}
    fun id(s: String) {}
    plugins { id("androidx.annotation.keep") }
}

dependencies {
    implementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}
