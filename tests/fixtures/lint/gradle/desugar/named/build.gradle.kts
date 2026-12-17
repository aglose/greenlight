plugins {
    id("com.android.library")
}

android {
    namespace = "test.named"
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

dependencies {
    coreLibraryDesugaring(group = "com.android.tools", name = "desugar_jdk_libs", version = "1.2.3")
}
