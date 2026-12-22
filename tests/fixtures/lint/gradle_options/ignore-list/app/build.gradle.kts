plugins { id("com.android.application") }
android {
    namespace = "com.ex"
    compileSdk = 37
    defaultConfig { minSdk = 24; targetSdk = 37 }
    lint {
        xmlReport = true
        textReport = false
        htmlReport = false
ignoreWarnings = true; informational += "HardcodedText"; error += "UnusedResources"; ignore += "MissingTranslation"
abortOnError = false
    }
}
dependencies { testImplementation("junit:junit:4.13.2") }
