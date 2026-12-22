@file:Suppress("GradleDynamicVersion", "HighAppVersionCode")
plugins {
    id("com.android.application")
}

android {
    namespace = "test.supfile"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        versionCode = 2000000000
        //noinspection OldTargetApi
        targetSdk = 34
    }
    lint {
        checkOnly += listOf("AnnotationProcessorOnCompilePath", "UseOfBundledGooglePlayServices", "ChromeOsAbiSupport", "DataBindingWithoutKapt", "GradleDeprecated", "DevModeObsolete", "HighAppVersionCode", "InstantAppDeprecation", "JavaPluginLanguageLevel", "JcenterRepositoryObsolete", "MinSdkTooLow", "GradlePath", "GradleDynamicVersion", "StringShouldBeInt", "OldTargetApi", "ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion")
        abortOnError = false
        xmlReport = true
    }
}

val probe by configurations.creating
val probeImplementation by configurations.creating
dependencies {
    probe("com.example:a:1.+")
}
