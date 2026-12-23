plugins {
    id("com.android.application")
}

android {
    namespace = "test.parts"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
        targetSdk = 31
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    implementation("fr.nicolaspomepuy.androidwearcrashreport", "crashreport-wear", "0.6") {
        isTransitive = false
    }
}
