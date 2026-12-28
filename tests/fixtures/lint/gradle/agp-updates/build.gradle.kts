plugins { id("com.android.application") version "9.6.0-alpha08" }
android {
    namespace = "demo.app"
    compileSdk = 35
    defaultConfig { minSdk = 24 }
    lint {
        checkOnly += setOf("AndroidGradlePluginVersion")
        abortOnError = false
        absolutePaths = false
    }
}
val probe by configurations.creating
dependencies {
    probe("com.android.tools.build:gradle:7.2.2")
    probe("com.android.tools.build:gradle:7.3.0-alpha01")
    probe("com.android.tools.build:gradle:7.3.0")
    probe("com.android.tools.build:gradle:7.4.2")
    probe("com.android.tools.build:gradle:8.0.0")
    probe("com.android.tools.build:gradle:8.2.2-rc01")
    probe("com.android.tools.build:gradle:8.10.0")
    probe("com.android.tools.build:gradle:8.13.0-beta01")
    probe("com.android.tools.build:gradle:8.13.0")
    probe("com.android.tools.build:gradle:9.0.0")
    probe("com.android.tools.build:gradle:8.+")
    probe("com.android.tools.build:gradle:8.0.+")
    probe("com.android.tools.build:gradle:[8.0.0,8.1.0)")
    probe("com.android.tools.build:builder:8.0.0")
    probe("com.android.application:com.android.application.gradle.plugin:8.0.0")
    //noinspection AndroidGradlePluginVersion
    probe("com.android.tools.build:gradle:8.3.0")
}
