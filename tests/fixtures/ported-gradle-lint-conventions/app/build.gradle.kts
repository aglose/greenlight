// An Android library by its convention plugin only: nothing in the script says so.
plugins {
    id("example.android.library")
}

dependencies {
    implementation(libs.example.images)
    implementation(libs.example.core)
}
