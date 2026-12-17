plugins { id("com.android.application") }
android {
    namespace = "com.ex"
    compileSdk = 35
    defaultConfig { minSdk = 24; targetSdk = 35 }
    lint {
        checkOnly += "MemberExtensionConflict"
        abortOnError = false
        xmlReport = true
        xmlOutput = file("lint-results.xml")
        textReport = false
        htmlReport = false
    }
}
dependencies {
    implementation(project(":lib"))
    testImplementation("junit:junit:4.13.2")
}
