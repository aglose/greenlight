plugins {
    id("com.android.application")
}

android {
    namespace = "test.app"
    compileSdk = 35
    defaultConfig {
        minSdk = 30
    }
    lint {
        checkOnly += "WearWidgetDuplicateContainerType"
        checkOnly += "WearWidgetMissingContainer"
        checkOnly += "WearWidgetMissingContainerType"
        checkOnly += "WearWidgetMissingPreviewImage"
        checkOnly += "WearWidgetMissingProviderConfigCategory"
        checkOnly += "WearWidgetUnrecognizedContainerType"
        checkOnly += "WearWidgetUnsupportedContainerType"
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    implementation(project(":lib"))
    implementation("androidx.glance.wear:wear-core:1.0.0-alpha25") { isTransitive = false }
}
