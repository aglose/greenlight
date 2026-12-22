// A fused library has no lint task.
plugins {
    id("com.android.fused-library")
}

androidFusedLibrary {
    namespace = "test.fused"
    minSdk {
        version = release(24)
    }
}

val fooCompile by configurations.creating
val fooProvided by configurations.creating

dependencies {
    fooProvided("androidx.compose:compose-bom:1.0")
    fooCompile("com.example:a:1.0")
    fooProvided("com.example:a:1.0")
}
