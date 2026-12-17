plugins { id("com.android.library") }
android { namespace = "com.ex.lib"; compileSdk = 35; defaultConfig { minSdk = 26 }; lint { enable += "NegativeMargin" } }
dependencies {
    implementation(project(":lib2"))
    api(project(":lib4"))
}
