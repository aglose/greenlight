plugins { id("com.android.library") }
android { namespace = "com.example.lib"; compileSdk = 35; defaultConfig { minSdk = 21 } }
dependencies {
    implementation(project(":deep"))
}
