plugins {
    id("com.android.library")
}

android {
    namespace = "test.renamed"
    compileSdk = 37
    lint {
        checkOnly += "FragmentGradleConfiguration"
        abortOnError = false
        xmlReport = true
    }
}
