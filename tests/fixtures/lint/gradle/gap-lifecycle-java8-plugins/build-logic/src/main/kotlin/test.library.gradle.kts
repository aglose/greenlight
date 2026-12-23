plugins {
    id("com.android.library")
}

androidComponents {
    finalizeDsl { it.compileOptions.sourceCompatibility = JavaVersion.VERSION_1_7 }
}
