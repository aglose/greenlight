plugins {
    id("com.android.library")
}

android {
    namespace = "test.cat"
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
        targetSdk = libs.versions.app.quoted.get().toInt()
        targetSdk = libs.versions.camelCase.get().toInt()
        targetSdk = libs.versions.camelcase.get().toInt()
        targetSdk = libs.versions.under.score.get().toInt()
        targetSdk = libs.versions.big.get().toInt()
        targetSdk = libs.versions.under.num.get().toInt()
        targetSdk = libs.versions
            .under.score.get().toInt()
        targetSdkVersion = libs.versions.under.score.get().toInt()
        this.targetSdk = libs.versions.under.score.get().toInt()
        targetSdk { version = preview(libs.versions.under.score.get().toInt()) }
    }
}
class Version { fun get() = "36" }
class Under { val score = Version(); val num = Version() }
class Versions { val under = Under(); val big = Version(); val camelCase = Version(); val camelcase = Version(); val app = App() }
class App { val quoted = Version() }
class Libs { val versions = Versions() }
val libs = Libs()
