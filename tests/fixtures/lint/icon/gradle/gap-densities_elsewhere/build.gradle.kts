plugins {
    id("com.android.application") apply false
}

subprojects {
    if (name != "by_root") return@subprojects
    plugins.withId("com.android.application") {
        extensions.configure<com.android.build.api.dsl.ApplicationExtension> {
            defaultConfig.resourceConfigurations += "xhdpi"
        }
    }
}
