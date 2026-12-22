// Sets the level of the projects below it.
subprojects {
    afterEvaluate {
        extensions.configure<com.android.build.api.dsl.LibraryExtension>("android") {
            compileOptions.sourceCompatibility = JavaVersion.VERSION_1_7
        }
    }
}
