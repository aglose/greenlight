plugins {
    id("com.android.library")
}

android {
    namespace = "test.function_literals"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += "FragmentGradleConfiguration"
        disable += setOf("ObsoleteLintCustomCheck", "UnknownIssueId")
        abortOnError = false
        xmlReport = true
    }
}

class Fake {
    fun implementation(s: Any) {}
}
fun fake(b: Fake.() -> Unit) {}

fake { return@fake implementation("androidx.fragment:fragment-testing:1.9.2") }
fake(fun Fake.() { implementation("androidx.fragment:fragment-testing:1.9.2") })

dependencies {
    debugImplementation("androidx.fragment:fragment-testing:1.9.2")
}
