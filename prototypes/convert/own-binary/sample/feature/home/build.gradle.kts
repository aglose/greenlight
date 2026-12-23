plugins {
    id("acme.android.library")
}

android {
    namespace = "com.acme.home"
}

dependencies {
    implementation(projects.core.common)
}
