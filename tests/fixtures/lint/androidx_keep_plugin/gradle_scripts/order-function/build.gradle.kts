plugins {
    id("com.android.library")
}

android {
    namespace = "test.order_function"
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
    dependencies {
        implementation("androidx.annotation.keep:keep:1.0.0")
        implementation("androidx.annotation.keep:keep:1.0.1")
    }
}

dependencies {
    implementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}
