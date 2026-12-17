plugins {
    id("com.android.library")
}

android {
    namespace = "test.two"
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
    coreLibraryDesugaring("com.android.tools:desugar_jdk_libs:1.2.3")
    testImplementation("com.android.tools:desugar_jdk_libs:1.2.2@jar")
}
