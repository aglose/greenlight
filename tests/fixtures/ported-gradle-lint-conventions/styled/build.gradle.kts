// An Android library by its convention plugin, which the script's `android { }` shows.
plugins {
    id("example.android.library")
}

android {
    defaultConfig {
        minSdk = 24
    }
}

dependencies {
    implementation(libs.example.images)
    api("com.example:core:1.0.0")
}
