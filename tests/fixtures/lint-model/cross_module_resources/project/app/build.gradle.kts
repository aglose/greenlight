plugins { id("com.android.application") }
android {
    namespace = "com.ex.app"
    compileSdk = 35
    defaultConfig { minSdk = 26; targetSdk = 35 }
    lint {
        checkDependencies = true
        abortOnError = false
        xmlReport = true
        checkOnly += setOf("SpUsage", "NegativeMargin", "AppLinkUrlError")
    }
}
dependencies {
    implementation(project(":lib"))
    implementation(project(":ds"))
    debugImplementation(project(":dbg"))
    releaseImplementation(project(":rel"))
}
