plugins { id("com.android.application") }
android {
    namespace = "com.example.app"
    compileSdk = 35
    defaultConfig { applicationId = "com.example.app"; minSdk = 21; targetSdk = 35 }
    lint { abortOnError = false; checkOnly += setOf("UnusedAttribute", "NewApi"); xmlReport = true; checkDependencies = false }
}
dependencies { implementation("androidx.appcompat:appcompat:1.7.1") }
