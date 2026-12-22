plugins {
    id("com.android.library")
}

android {
    namespace = "test.tests"
    compileSdk = 35
    defaultConfig {
        minSdk = 30
    }
    flavorDimensions += "tier"
    productFlavors {
        create("free") { dimension = "tier" }
        create("paid") { dimension = "tier" }
    }
    testFixtures {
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

dependencies {
    implementation("androidx.glance.wear:wear-core:1.0.0-alpha25") { isTransitive = false }
}
