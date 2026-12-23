plugins {
    alias(libs.plugins.android.library) apply false
    alias(libs.plugins.kotlin.android) apply false
}

project(":off") {
    afterEvaluate {
        extensions.configure<com.android.build.api.dsl.LibraryExtension>("android") {
            lint {
                checkOnly.clear()
                checkOnly += "JcenterRepositoryObsolete"
            }
        }
    }
}
