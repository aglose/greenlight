plugins {
    id("org.jetbrains.kotlin.multiplatform")
    id("com.android.kotlin.multiplatform.library")
    id("com.android.lint")
}

kotlin {
    android {
        namespace = "test.kmp"
        compileSdk = 35
        minSdk = 30
        androidResources {
            enable = true
        }
        lint {
            checkOnly += "WearWidgetDuplicateContainerType"
            checkOnly += "WearWidgetMissingContainer"
            checkOnly += "WearWidgetMissingContainerType"
            checkOnly += "WearWidgetMissingPreviewImage"
            checkOnly += "WearWidgetMissingProviderConfigCategory"
            checkOnly += "WearWidgetUnrecognizedContainerType"
            checkOnly += "WearWidgetUnsupportedContainerType"
            checkTestSources = true
            abortOnError = false
            xmlReport = true
        }
    }
    sourceSets {
        androidMain.dependencies {
            implementation("androidx.glance.wear:wear-core:1.0.0-alpha25")
        }
    }
}
