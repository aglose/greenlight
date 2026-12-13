// Annotated statements: `@Suppress` of another issue does not hide a statement from lint's
// Gradle checks, on its line or the line before, in `dependencies { }` or in a block of it.
plugins {
    alias(libs.plugins.android.application)
}

android {
    namespace = "test.annotated"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        @Suppress("X") versionCode = 2146000000
    }
    lint {
        checkOnly += listOf("KaptUsageInsteadOfKsp", "GradleDynamicVersion", "UseOfBundledGooglePlayServices", "HighAppVersionCode")
        abortOnError = false
        xmlReport = true
    }
}

val kapt = configurations.maybeCreate("kapt")
val probe by configurations.creating

dependencies {
    @Suppress("X") kapt("androidx.room:room-compiler:2.6.0")
    @Suppress("X")
    kapt(libs.room.compiler)
    kapt(libs.room.compiler)
    @Suppress("KaptUsageInsteadOfKsp") kapt(libs.room.compiler)
    @Suppress("X") probe("com.example:dynamic:1.+")
    @Suppress("X")
    probe("com.example:dynamic-next-line:1.+")
    probe("com.example:plain:1.+")
    @Suppress("X") probe("com.google.android.gms:play-services:8.0.0")
    @Suppress("X") constraints {
        implementation("com.example:constrained:1.+")
    }
}
