plugins {
    id("com.android.library")
}

android {
    namespace = "test.configured"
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

extensions.configure<com.android.build.api.dsl.LibraryExtension> {
    compileSdk = 34
}

dependencies {
    coreLibraryDesugaring("com.android.tools:desugar_jdk_libs:1.1.5")
}
