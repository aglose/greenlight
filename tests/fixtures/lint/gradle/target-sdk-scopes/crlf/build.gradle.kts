plugins {
    id("com.android.library")
}

android {
    namespace = "test.crlf"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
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
    val defaultConfig: Fake get() = this
    val testOptions: Fake get() = this
    val lint: Fake get() = this
    fun targetSdk(s: Any) {}
    fun targetSdkVersion(s: Any) {}
    fun release(version: Any, b: Fake.() -> Unit = {}): Any = version
    fun preview(codeName: Any): Any = codeName
    fun defaultConfig(b: Fake.() -> Unit) {}
    fun targetSdk(b: Fake.() -> Unit) {}
    fun dev(b: Fake.() -> Unit) {}
    operator fun Any.plusAssign(o: Any) {}
    infix fun Any.and2(b: Any) = this
}
fun fake(b: Fake.() -> Unit) {}
fun defaultConfig(b: Fake.() -> Unit) {}
val level = 30

fake {
    defaultConfig {
        // é
        targetSdk = 30
        //noinspection ExpiringTargetSdkVersion
        targetSdk = 30
        /* é😀 */ targetSdk = 30
        targetSdk {
            // x
            version = release(31)
        }
    }
}
