plugins { id("com.android.application") }
android {
    productFlavors {
        dev {
            minSdkVersion(21)
            minSdk = 21
            minSdk = 22
        }
        prod { minSdk = 21 }
    }
    defaultConfig {
        targetSdk = 32
    }
    buildTypes {
        release {
            optimization {
                packageScope = setOf("androidx.**")
            }
        }
    }
}
