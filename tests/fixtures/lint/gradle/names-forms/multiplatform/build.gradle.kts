// The multiplatform library plugin has no lint task of its own: only `com.android.lint` adds one.
plugins {
    id("com.android.kotlin.multiplatform.library")
    id("org.jetbrains.kotlin.multiplatform")
}

kotlin {
    android {
        namespace = "test.multiplatform"
        compileSdk = 37
        minSdk = 24
    }
    sourceSets {
        commonMain.dependencies {
            implementation("androidx.compose:compose-bom:1.0")
        }
    }
}

val fooCompile by configurations.creating

dependencies {
    fooCompile("com.example:a:1.0")
}
