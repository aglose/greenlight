plugins {
    id("com.android.application")
}

androidComponents {
    finalizeDsl { it.defaultConfig.resourceConfigurations.clear() }
}
