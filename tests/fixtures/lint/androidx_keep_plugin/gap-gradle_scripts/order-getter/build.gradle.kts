plugins {
    id("com.android.library")
}

android {
    namespace = "test.order_getter"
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

val never: Unit
    get() { dependencies { implementation("androidx.annotation.keep:keep:1.0.0") } }

dependencies {
    implementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}
