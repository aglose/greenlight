plugins { id("com.android.application") }
android { compileSdk = 35 }
dependencies {
    implementation("co.ogury:ogury-sdk:5.0.10")
    implementation("co.ogury:ogury-sdk:5.0.5")
    implementation("""co.ogury:ogury-sdk:5.0.10""")
    implementation(group = "co.ogury", name = "ogury-sdk", version = "5.0.10")
    implementation("com.admost.sdk:amr:2.4.0")
}
