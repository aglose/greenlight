plugins {
    id("com.android.library")
}

android {
    namespace = "test.order_when"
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

class Fake {
    fun project(s: String): Fake = this
    fun two(a: Any?, b: Any? = 1): Fake = this
    fun lambda(a: Any?, b: () -> Any?): Fake = this
    operator fun invoke(k: Any): Fake = this
}
fun fake(b: Fake.() -> Unit) {}
fake {
    when (project(":annotation:keep:keep")) {
        project(":annotation:keep:keep") -> project(":annotation:keep:keep")
        else -> project(":annotation:keep:keep")
    }
}

dependencies {
    implementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}
