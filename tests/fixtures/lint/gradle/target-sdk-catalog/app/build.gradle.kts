plugins {
    id("com.android.application")
}

android {
    namespace = "test.app"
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
        targetSdkVersion(libs.versions.a.target.sdk.version.get().toInt())
        targetSdk = libs.versions.tgt.asProvider().get().toInt()
        targetSdk = libs.versions.tgt.old.get().toInt()
        targetSdk = libs.versions.tgt.new.get().toInt()
        targetSdk = libs.versions.tgt.one.get().toInt()
        targetSdk = libs.versions.tgt.two.get().toInt()
        targetSdk = libs.versions.tgt.line.get().toInt()
        targetSdk = libs.versions.plus.targetSdk.get().toInt()
        targetSdk = libs.versions.zero.targetSdk.get().toInt()
        targetSdk = libs.versions.single.targetSdk.get().toInt()
        targetSdk = libs.versions.triple.targetSdk.get().toInt()
        targetSdk = libs.versions.strict.targetSdk.get().toInt()
        targetSdk = libs.versions.rich.targetSdk.get().toInt()
        targetSdk = libs.versions.bang.targetSdk.get().toInt()
        targetSdk = libs.versions.name.targetSdk.get()
        targetSdk = libs.versions.tgt.line.get()
        targetSdk = libs.versions.tgt.line.get() .toInt()
        targetSdk = (libs.versions.tgt.line.get().toInt())
        targetSdk = libs.versions.tgt.line.map { it.toInt() }.get()
        targetSdk = Integer.parseInt(libs.versions.tgt.line.get())
        targetSdk = libs.versions.tgt.line.get().toInt().toInt()
        targetSdk = deps.versions.targetSdk.get().toInt()
        targetSdk = deps.versions.only.get().toInt()
        //noinspection ExpiringTargetSdkVersion
        targetSdk = libs.versions.tgt.line.get().toInt()
        //noinspection ExpiredTargetSdkVersion
        targetSdk = libs.versions.tgt.line.get().toInt()
        targetSdk {
            version = release(libs.versions.tgt.line.get().toInt())
        }
        targetSdk {
            version = release(version = libs.versions.tgt.old.get().toInt())
        }
    }
}
