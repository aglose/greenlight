plugins {
    id("com.android.library")
}

android {
    namespace = "test.catalogover"
    compileSdk = 35
    defaultConfig {
        minSdk = 23
    }
    compileOptions {
        isCoreLibraryDesugaringEnabled = true
    }
    lint {
        checkOnly += "CoreLibDesugaringV1"
        abortOnError = false
        xmlReport = true
    }
}

android.compileSdk = libs.versions.sdk.old.get().toInt()

dependencies {
    coreLibraryDesugaring("com.android.tools:desugar_jdk_libs:1.1.5")
}
