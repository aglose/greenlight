plugins {
    id("com.android.application")
}

android {
    namespace = "test.app2"
    compileSdk = 37
    lint {
        checkOnly += listOf("AnnotationProcessorOnCompilePath", "UseOfBundledGooglePlayServices", "ChromeOsAbiSupport", "DataBindingWithoutKapt", "GradleDeprecated", "DevModeObsolete", "HighAppVersionCode", "InstantAppDeprecation", "JavaPluginLanguageLevel", "JcenterRepositoryObsolete", "MinSdkTooLow", "GradlePath", "GradleDynamicVersion", "StringShouldBeInt", "OldTargetApi", "ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion")
        abortOnError = false
        xmlReport = true
    }
}

android.defaultConfig.minSdk = 15
android.defaultConfig.targetSdk = 34
android.defaultConfig.versionCode = 2000000000
android {
    defaultConfig.versionCode = 2000000001
    defaultConfig.minSdk = 14
    defaultConfig {
        targetSdk {
            version = release(35)
        }
        versionCode = (2000000000)
        minSdk = 13 + 0
    }
    buildTypes {
        getByName("debug") {
            applicationIdSuffix = "dbg"
            versionNameSuffix = "-x"
        }
        create("beta") {
            applicationIdSuffix = ".ok"
        }
    }
    productFlavors {
        create("free") {
            dimension = "t"
            targetSdk = 34
            minSdk = 12
            versionCode = 2000000002
        }
    }
    flavorDimensions += "t"
}
