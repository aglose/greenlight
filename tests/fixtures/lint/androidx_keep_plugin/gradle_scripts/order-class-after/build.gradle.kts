plugins {
    id("com.android.library")
}

android {
    namespace = "test.order_class_after"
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

class Never(val p: Project) {
    fun never() = p.dependencies { "implementation"("androidx.annotation.keep:keep:1.0.0") }
}
