plugins { id("com.android.library") }
android { namespace = "com.ex.other"; compileSdk = 35; defaultConfig { minSdk = 26 }; lint { enable += "NegativeMargin" } }
