subprojects {
    afterEvaluate {
        if (path == ":late") {
            extensions.configure<com.android.build.api.dsl.LibraryExtension>("android") {
                compileOptions.sourceCompatibility = JavaVersion.toVersion(property("java.level")!!)
            }
        }
    }
}
