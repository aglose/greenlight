plugins {
    id("com.android.library")
}

android {
    namespace = "test.dirs"
    compileSdk = 35
    defaultConfig {
        minSdk = 30
    }
    sourceSets {
        getByName("main") {
            manifest.srcFile("config/AndroidManifest.xml")
            res.srcDirs("src/main/res", "src/main/more")
        }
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
    implementation("androidx.glance.wear:wear-core:1.0.0-alpha25") { isTransitive = false }
}
