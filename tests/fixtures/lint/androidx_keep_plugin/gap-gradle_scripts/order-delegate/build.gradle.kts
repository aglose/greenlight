plugins {
    id("com.android.library")
}

android {
    namespace = "test.order_delegate"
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
    implementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}

val never by lazy { dependencies { implementation("androidx.annotation.keep:keep:1.0.0") } }
