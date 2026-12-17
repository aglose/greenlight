plugins {
    id("com.android.library")
}

android {
    namespace = "test.topassign"
    compileSdk = 34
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

android.compileSdk = 35

dependencies {
    coreLibraryDesugaring("com.android.tools:desugar_jdk_libs:1.1.5")
}
