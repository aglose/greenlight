plugins {
    id("com.android.application") apply false
}

subprojects {
    if (name != "moved") return@subprojects
    plugins.withId("com.android.application") {
        extensions.configure<com.android.build.api.dsl.ApplicationExtension> {
            sourceSets.getByName("main").manifest.srcFile("other/AndroidManifest.xml")
        }
    }
}
