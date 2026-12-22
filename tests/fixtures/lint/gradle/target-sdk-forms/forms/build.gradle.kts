plugins {
    id("com.android.library")
}

android {
    namespace = "test.forms"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi", "StringShouldBeInt")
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
        // Levels.
        targetSdk = -1
        targetSdk = 0
        targetSdk = 1
        targetSdk = 29
        targetSdk = 30
        targetSdk = 31
        targetSdk = 32
        targetSdk = 33
        targetSdk = 36
        targetSdk = 37
        targetSdk = 38
        // Properties and calls.
        targetSdkVersion = 30
        targetSdkVersion(30)
        targetSdk(30)
        setTargetSdkVersion(30)
        targetSdk = 30; targetSdkVersion = 32
        defaultConfig.targetSdk = 30
        targetSdkVersion(s = 30)
        if (level > 1) targetSdk = 30
        // Numbers lint reads, and ones it does not.
        targetSdk = 0x1E
        targetSdk = 0X20
        targetSdk = 0b11110
        targetSdk = 3_0
        targetSdk = 30L
        targetSdk = (30)
        targetSdk = 28 + 2
        targetSdk = level
        targetSdk = +30
        targetSdk = 2147483648
        // Codenames.
        targetSdkVersion("JELLY_BEAN")
        targetSdkVersion("JellyBean")
        targetSdkVersion("KitKat")
        targetSdkVersion("KeyLimePie")
        targetSdkVersion("L")
        targetSdkVersion("O")
        targetSdkVersion("O_MR1")
        targetSdkVersion("Oreo")
        targetSdkVersion("R")
        targetSdkVersion("S")
        targetSdkVersion("s")
        targetSdkVersion("Sv2")
        targetSdkVersion("S_V2")
        targetSdkVersion("Tiramisu")
        targetSdkVersion("TIRAMISU")
        targetSdkVersion("UpsideDownCake")
        targetSdkVersion("Baklava")
        targetSdkVersion("CinnamonBun")
        targetSdkVersion("Unknown")
        targetSdkVersion("REL")
        targetSdkVersion("android-30")
        targetSdkVersion("android-S")
        targetSdkVersion("canary-30")
        targetSdkVersion("30")
        targetSdkVersion("30-ext8")
        targetSdkVersion("30.0")
        targetSdkVersion("")
        targetSdkVersion("S" + "v2")
        targetSdkVersion("$level")
        targetSdkVersion("""S""")
        targetSdkVersion = "S"
        targetSdkPreview = "S"
        targetSdkPreview("S")
        targetSdk = "S"
        targetSdk("S")
        // The new block.
        targetSdk {
            version = release(30)
        }
        targetSdk {
            version = release(version = 31)
        }
        targetSdk {
            version = release(32) {
                minSdk = 1
            }
        }
        targetSdk {
            version = preview("S")
        }
        targetSdk {
            version = preview(codeName = "R")
        }
        targetSdk {
            version = preview("Tiramisu")
        }
        targetSdk {
            version = preview("30")
        }
        targetSdk {
            version = preview("")
        }
        targetSdk {
            version = preview(30)
        }
        targetSdk {
            version = preview("""S""")
        }
        targetSdk {
            version = preview("S" + "v2")
        }
        targetSdk {
            version = if (level > 1) release(30) else preview("R")
        }
        targetSdk {
            version(release(30))
        }
        targetSdk {
            release(30)
        }
        targetSdk {
            version = release(level)
        }
        targetSdk {
            version = release("30")
        }
        targetSdk {
            version = 30
        }
        targetSdk { version = release(34) }
        compileSdk {
            version = release(30)
        }
        compileSdk = 30
        minSdk = 30
    }
    // Not in `defaultConfig`.
    targetSdk = 30
    other {
        targetSdk = 30
        targetSdk {
            version = release(30)
        }
    }
    defaultConfig.targetSdk = 30
    defaultConfig {
        other {
            targetSdk = 30
        }
    }
}
