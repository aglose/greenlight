plugins { id("com.android.library") }
android {
    namespace = "com.ex.lib"
    compileSdk = 35
    defaultConfig { minSdk = 24 }
    lint {
        checkOnly += "GuardedBy"
        checkTestSources = true
        abortOnError = false
        xmlReport = true
    }
}
dependencies {
    api("androidx.annotation:annotation:1.9.1")
}
