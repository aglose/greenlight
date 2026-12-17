plugins { id("com.android.library") }
android { namespace = "com.ex.lib4"; compileSdk = 35; defaultConfig { minSdk = 26 }; lint { enable += "NegativeMargin" } }
