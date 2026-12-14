plugins { id("com.android.application") }
android {
    namespace = "com.example.plain"
    compileSdk = 35
    defaultConfig { applicationId = "com.example.plain"; minSdk = 21; targetSdk = 35 }
    lint { abortOnError = false; checkOnly += setOf("UnusedAttribute", "NewApi"); xmlReport = true; checkDependencies = false }
}
