plugins { id("com.android.application") }
android {
    namespace = "com.ex"
    compileSdk = 35
    defaultConfig { minSdk = 24; targetSdk = 35 }
    lint {
        checkOnly += "GuardedBy"
        abortOnError = false
        xmlReport = true
    }
}
dependencies {
    implementation(project(":lib"))
    implementation("androidx.annotation:annotation:1.9.1")
}
