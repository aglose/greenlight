plugins {
    id("com.android.library")
}

android {
    namespace = "test.suppressed"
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
    var targetSdkPreview: Any = ""
    var compileSdk: Any = 0
    var minSdk: Any = 0
    var version: Any = 0
    val defaultConfig: Fake get() = this
    fun targetSdk(s: Any) {}
    fun targetSdkVersion(s: Any) {}
    @JvmName("stsv") fun setTargetSdkVersion(s: Any) {}
    fun targetSdkPreview(s: Any) {}
    fun version(s: Any) {}
    fun release(version: Any, b: Fake.() -> Unit = {}): Any = version
    fun preview(codeName: Any): Any = codeName
    fun defaultConfig(b: Fake.() -> Unit) {}
    fun targetSdk(b: Fake.() -> Unit) {}
    fun compileSdk(b: Fake.() -> Unit) {}
    fun other(b: Fake.() -> Unit) {}
}
fun fake(b: Fake.() -> Unit) {}
val level = 30

fake {
    defaultConfig {
        targetSdk = 30
        //noinspection ExpiredTargetSdkVersion
        targetSdk = 30
        //noinspection ExpiringTargetSdkVersion
        targetSdk = 30
        // noinspection ExpiringTargetSdkVersion
        targetSdk = 30
        /* noinspection ExpiringTargetSdkVersion */
        targetSdk = 30
        //noinspection expiringtargetsdkversion
        targetSdk = 30
        //noinspection AndroidLintExpiringTargetSdkVersion
        targetSdk = 30
        //noinspection MyExpiringTargetSdkVersion
        targetSdk = 30
        //noinspection OldTargetApi,ExpiringTargetSdkVersion
        targetSdk = 30
        //noinspection ExpiringTargetSdkVersion because it can wait
        targetSdk = 30
        //noinspection ExpiringTargetSdkVersion

        targetSdk = 30
        //noinspection ExpiringTargetSdkVersion
        // another comment
        targetSdk = 30
        targetSdk = 29 //noinspection ExpiringTargetSdkVersion
        targetSdk = 30
        targetSdk = 30 //noinspection ExpiringTargetSdkVersion
        targetSdk = 34
        //noinspection OldTargetApi
        targetSdk = 30
        //noinspection ExpiredTargetSdkVersion
        targetSdk = 34
        //noinspection ExpiringTargetSdkVersion
        targetSdk = 34
        //noinspection all
        targetSdk = 30
        //noinspection Compliance
        targetSdk = 30
        @Suppress("ExpiredTargetSdkVersion")
        targetSdk = 30
        @Suppress("ExpiringTargetSdkVersion")
        targetSdk = 30
        //noinspection ExpiringTargetSdkVersion
        @Suppress("Other")
        targetSdk = 30
        @Suppress("Other")
        //noinspection ExpiringTargetSdkVersion
        targetSdk = 30
        //noinspection ExpiringTargetSdkVersion
        targetSdkVersion(30)
        //noinspection ExpiringTargetSdkVersion
        targetSdk {
            version = release(30)
        }
        targetSdk {
            //noinspection ExpiringTargetSdkVersion
            version = release(30)
        }
        targetSdk {
            version = /*noinspection ExpiringTargetSdkVersion*/ release(30)
        }
        targetSdk {
            version =
                //noinspection ExpiringTargetSdkVersion
                release(30)
        }
        //noinspection ExpiredTargetSdkVersion
        targetSdk {
            version = release(30)
        }
        /*noinspection ExpiringTargetSdkVersion*/ targetSdk = 30
    }
    // The first comment of a block is the block's.
    defaultConfig {
        //noinspection ExpiredTargetSdkVersion
        targetSdk = 30
        targetSdk = 31
    }
    defaultConfig {
        //noinspection ExpiringTargetSdkVersion
        targetSdk = 30
        targetSdk = 31
    }
    //noinspection ExpiringTargetSdkVersion
    defaultConfig {
        targetSdk = 30
    }
    //noinspection ExpiredTargetSdkVersion
    defaultConfig {
        targetSdk = 30
    }
}

@Suppress("ExpiringTargetSdkVersion")
fake {
    defaultConfig {
        targetSdk = 30
    }
}

@Suppress("ExpiredTargetSdkVersion")
fake {
    defaultConfig {
        targetSdk = 30
    }
}
