subprojects {
    plugins.withId("com.android.application") {
        extensions.configure<com.android.build.api.variant.ApplicationAndroidComponentsExtension> {
            finalizeDsl { it.defaultConfig.resourceConfigurations.clear() }
        }
    }
}
