buildscript {
    dependencies {
        // Coil's stdlib is newer than the compiler that the Android plugin brings.
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.5.0")
    }
}

plugins {
    id("com.android.application") version "9.6.0-alpha02"
}

android {
    namespace = "test.app"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    buildFeatures {
        viewBinding = true
    }
    lint {
        checkOnly += "CoilErrorFunction"
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    implementation("io.coil-kt.coil3:coil-android:3.6.3")
}
