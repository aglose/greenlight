plugins {
    id("com.android.application")
}

android {
    namespace = "test.wear"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = libs.versions.tgt.get().toInt()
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
        targetSdk = 29
        targetSdk = 30
        targetSdk = 31
        targetSdkVersion(32)
        targetSdk = 33
        targetSdk {
            version = release(31)
        }
        targetSdkVersion("S")
        //noinspection ExpiringTargetSdkVersion
        targetSdk = 30
        //noinspection ExpiringTargetSdkVersion
        targetSdk = 31
        //noinspection ExpiredTargetSdkVersion
        targetSdk = 31
        //noinspection ExpiredTargetSdkVersion
        targetSdk = 30
    }
}
