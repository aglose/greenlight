plugins {
    id("com.android.library")
}

android {
    namespace = "test.empty"
    compileSdk = 37
    lint {
        checkOnly += "FragmentGradleConfiguration"
        abortOnError = false
        xmlReport = true
    }
}
