plugins { id("com.android.application") version "9.6.0-alpha08" }
android {
    namespace = "demo.app"
    compileSdk = 35
    defaultConfig { minSdk = 24 }
    lint {
        checkOnly += setOf("GradleDependency", "AndroidGradlePluginVersion", "PlaySdkIndexGenericIssues", "PlaySdkIndexDeprecated", "PlaySdkIndexNonCompliant", "PlaySdkIndexVulnerability", "OutdatedLibrary", "RiskyLibrary")
        abortOnError = false
        absolutePaths = false
    }
}
val probe by configurations.creating
dependencies {
    probe("com.mopub:mopub-sdk:3.10.0")
    probe("com.bugfender.sdk:android:0.3.2")
    probe("com.urbanairship.android:urbanairship-core:9.1.0")
    probe("com.github.freshdesk:freshchat-android:1.0.0")
    probe("io.github.plecesne:crashy:1.1.0")
    probe("com.adobe.marketing.mobile:target-vec:1.1.1")
    probe("com.mopub:mopub-sdk:100.0.0")
    probe("example:unknown:1.0")
    probe("io.realm:realm-android-library:10.18.0")
}
