plugins {
    id("com.android.application")
}

android {
    namespace = "test.spread"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        this.resourceConfigurations
            .add(
                // The one density.
                "hdpi",
            )
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
