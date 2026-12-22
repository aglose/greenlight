plugins {
    id("com.android.library")
}

android {
    namespace = "test.mid"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    implementation("fr.nicolaspomepuy.androidwearcrashreport:crashreport-wear:0.6") {
        isTransitive = false
    }
}
