plugins { id("com.android.library") }
android {
    namespace = "com.ex.ds"
    compileSdk = 35
    buildFeatures { resValues = true }
    lint { enable += "NegativeMargin" }
    defaultConfig {
        minSdk = 26
        resValue("dimen", "gen_dp", "27dp")
        resValue("dimen", "gen_shadow", "30dp")
    }
}
