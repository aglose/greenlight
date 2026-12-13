// The root project applies no plugin (it only puts one on the build's classpath): lint does not
// analyse it.
buildscript {
    dependencies {
        classpath(libs.example.images)
    }
}

plugins {
    alias(libs.plugins.android.library) apply false
}
