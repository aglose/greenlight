// The convention plugin: an Android library, named after its module.
apply(plugin = "com.android.library")

extensions.configure<com.android.build.api.dsl.LibraryExtension> {
    namespace = "com.example." + project.name
    compileSdk = 35
}
