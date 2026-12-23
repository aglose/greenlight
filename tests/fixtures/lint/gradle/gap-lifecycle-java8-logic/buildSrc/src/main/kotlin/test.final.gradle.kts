plugins {
    id("com.android.library")
}

val level = JavaVersion.toVersion(7)
androidComponents {
    finalizeDsl { it.compileOptions.sourceCompatibility = level }
}
