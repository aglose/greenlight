plugins {
    id("com.android.application")
}

android {
    namespace = "test.other"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = libs.versions.tgt.line.get().toInt()
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}

class Fake {
    var targetSdk: Any = 0
    var targetSdkVersion: Any = 0
    var version: Any = 0
    fun targetSdkVersion(s: Any) {}
    fun release(version: Any, b: Fake.() -> Unit = {}): Any = version
    fun preview(codeName: Any): Any = codeName
    fun defaultConfig(b: Fake.() -> Unit) {}
    fun targetSdk(b: Fake.() -> Unit) {}
}
fun fake(b: Fake.() -> Unit) {}

fake {
    defaultConfig {
        targetSdk = libs.versions.targetSdk.get().toInt()
        targetSdk = libs.versions.tgt.old.get().toInt()
        targetSdk = deps.versions.only.get().toInt()
    }
}
