plugins {
    id("com.android.application")
}

android {
    namespace = "test.wear"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 34
        versionCode = 2000000000
    }
    lint {
        checkOnly += listOf("AnnotationProcessorOnCompilePath", "UseOfBundledGooglePlayServices", "ChromeOsAbiSupport", "DataBindingWithoutKapt", "GradleDeprecated", "DevModeObsolete", "HighAppVersionCode", "InstantAppDeprecation", "JavaPluginLanguageLevel", "JcenterRepositoryObsolete", "MinSdkTooLow", "GradlePath", "GradleDynamicVersion", "StringShouldBeInt", "OldTargetApi", "ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion")
        abortOnError = false
        xmlReport = true
    }
}
