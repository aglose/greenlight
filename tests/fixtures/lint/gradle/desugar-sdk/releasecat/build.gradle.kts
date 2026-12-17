plugins {
    id("com.android.library")
}

android {
    namespace = "test.releasecat"
    compileSdk = 34
    compileSdk {
        version = release(libs.versions.sdk.new.get().toInt())
    }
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

dependencies {
    coreLibraryDesugaring("com.android.tools:desugar_jdk_libs:1.1.5")
}
