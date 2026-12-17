plugins {
    id("com.android.library")
}

android {
    namespace = "test.newdsl35"
    compileSdk = 34
    compileSdk {
        version = release(35)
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
