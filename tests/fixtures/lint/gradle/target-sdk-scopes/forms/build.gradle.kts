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
        this.targetSdk = 30
        this@defaultConfig.targetSdk = 30
        testOptions.targetSdk = 30
        lint.targetSdk = 30
        // targetSdkVersion has no effect for libraries. This is only used for the test APK
        targetSdk = 32
        `targetSdk` = 30
        /* é😀 */ targetSdk = 30
        /* é */ targetSdkVersion(30)
        targetSdk =
            30
        targetSdk = /* c */ 30 // 31
        targetSdk/* c */= 30
        val targetSdk = 30
        val x = 30.also { this.targetSdk = it }
        listOf(30).forEach { targetSdkVersion = it }
        listOf(30).forEach { targetSdkVersion = 30 }
        if (level > 1) { targetSdkVersion = 30 } else { targetSdkVersion(29) }
        when (level) { 1 -> targetSdkVersion = 30; else -> targetSdkVersion(28) }
        if (level > 1) targetSdkVersion(30)
        for (i in 1..2) targetSdkVersion = 30
        for (i in 1..2) { targetSdkVersion = 30 }
        try { targetSdkVersion = 30 } catch (e: Exception) { targetSdkVersion(30) }
        apply { targetSdkVersion = 30 }
        with(this) { targetSdkVersion(30) }
        fun local() { targetSdkVersion = 30 }
        val f = { targetSdkVersion(30) }
        targetSdkVersion(30) and2 1
        targetSdkVersion((30))
        targetSdkVersion(30,)
        targetSdkVersion(30).toString()
        this.targetSdkVersion(30)
        val y = targetSdkVersion(30)
        targetSdkVersion(30) ?: 1
        (targetSdkVersion(30))
        label@ targetSdkVersion(30)
        targetSdkVersion = 30 as Any
        targetSdkVersion = -30
        targetSdkVersion = 0x1_E
        targetSdkVersion = 30u
        targetSdkVersion = if (level > 1) 30 else 31
        targetSdkVersion = "30".toInt()
        targetSdkVersion += 30
        check(targetSdkVersion == 30)
        "targetSdk = 30"
        targetSdk { version = release(30); version = release(31) }
        targetSdk { version = release(30).toString() }
        targetSdk { version = (release(30)) }
        targetSdk { version = this.release(30) }
        targetSdk { this.version = release(30) }
        targetSdk { version = release(30) { version = release(31) } }
        targetSdk { val v = release(30); version = v }
        targetSdk { version = listOf(release(30), release(31)) }
        targetSdk { version = run { release(30) } }
        targetSdk { if (level > 1) { version = release(30) } }
        targetSdk { version = level; release(30) }
        targetSdk {
            version =
                release(
                    30,
                )
        }
        targetSdk { version = release(version = 30) { } }
        targetSdk { version = release(b = { }, version = 30) }
        targetSdk { version = preview("30") }
        targetSdk { version = preview("Tiramisu".toString()) }
        targetSdk { version = preview("Tira" + "misu") }
        targetSdk { version = preview("S${""}v2") }
        targetSdk { version = preview("$level") }
        targetSdk { version = preview("R" as Any) }
        targetSdkVersion("R" as Any)
        targetSdkVersion("R".trim())
        targetSdkVersion("30-preview")
        targetSdkVersion("33x")
        targetSdkVersion("30-ext")
        targetSdkVersion("30-ext8b")
        targetSdkVersion("30.1")
        targetSdkVersion("30.0.0")
        targetSdkVersion("030-ext8")
        targetSdkVersion("tiramisu")
        targetSdkVersion("Snow Cone")
        targetSdkVersion("SnowCone")
        targetSdkVersion("Snow_Cone")
        targetSdkVersion("QuinceTart")
        targetSdkVersion("Q")
        targetSdkVersion("P")
        targetSdkVersion("Pie")
        targetSdkVersion("N")
        targetSdkVersion("M")
        targetSdkVersion("Z")
        targetSdkVersion("LOLLIPOP_MR1")
        targetSdkVersion("JELLY_BEAN_MR2")
        targetSdkVersion("ICE_CREAM_SANDWICH_MR1")
        targetSdkVersion("IceCreamSandwich")
        targetSdkVersion("HONEYCOMB_MR2")
        targetSdkVersion("DONUT")
        targetSdkVersion("BASE")
        targetSdkVersion("KITKAT_WATCH")
        targetSdkVersion("CUR_DEVELOPMENT")
        targetSdkVersion("VANILLA_ICE_CREAM")
        targetSdkVersion("VanillaIceCream")
        targetSdkVersion("V")
        targetSdkVersion("U")
        targetSdkVersion("CINNAMON_BUN")
        targetSdkVersion("BAKLAVA_1")
        targetSdkVersion("Baklava2")
        targetSdkVersion("API30")
        targetSdkVersion("ANDROID_R")
    }
    defaultConfig.apply { targetSdkVersion = 30 }
    defaultConfig.run { targetSdkVersion(30) }
    with(defaultConfig) { targetSdkVersion = 30 }
    defaultConfig { dev { targetSdkVersion = 30 } }
    this.defaultConfig { targetSdkVersion = 30 }
    this.defaultConfig.targetSdkVersion(30)
    defaultConfig.defaultConfig.targetSdkVersion = 30
    defaultConfig { defaultConfig.defaultConfig.targetSdk = 30 }
    defaultConfig { dev { defaultConfig { targetSdkVersion = 30 } } }
    defaultConfig({ targetSdkVersion = 30 })
    defaultConfig(b = { targetSdkVersion = 30 })
}
defaultConfig { targetSdkVersion = 30 }
defaultConfig { targetSdkVersion(30) }
fake { this.defaultConfig.targetSdk = 30 }
fun scoped() { fake { defaultConfig { targetSdkVersion = 30 } } }
class O { init { fake { defaultConfig { targetSdkVersion(30) } } } }
val g = fake { defaultConfig { targetSdkVersion = 30 } }
/*
defaultConfig { targetSdkVersion = 30 }
*/
val text = """
defaultConfig { targetSdkVersion = 30 }
"""
