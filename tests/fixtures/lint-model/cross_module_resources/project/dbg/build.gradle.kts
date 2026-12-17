plugins { id("com.android.library") }
android { namespace = "com.ex.dbg"; compileSdk = 35; defaultConfig { minSdk = 26 }; lint { enable += "NegativeMargin" } }
