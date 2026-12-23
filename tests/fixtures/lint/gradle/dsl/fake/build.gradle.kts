plugins {
    id("com.android.library")
}

android {
    namespace = "test.fake"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += listOf("AnnotationProcessorOnCompilePath", "UseOfBundledGooglePlayServices", "ChromeOsAbiSupport", "DataBindingWithoutKapt", "GradleDeprecated", "GradleDeprecatedConfiguration", "BomWithoutPlatform", "KtxExtensionAvailable", "DevModeObsolete", "HighAppVersionCode", "InstantAppDeprecation", "JavaPluginLanguageLevel", "JcenterRepositoryObsolete", "MinSdkTooLow", "GradlePath", "GradleDynamicVersion", "StringShouldBeInt", "OldTargetApi", "ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion")
        abortOnError = false
        xmlReport = true
    }
}

class Fake {
    var dataBinding: Any = false
    var enabled: Any = false
    @get:JvmName("gie") @set:JvmName("sie") var isEnabled: Any = false
    var packageName: Any = ""
    var packageNameSuffix: Any = ""
    var applicationIdSuffix: Any = ""
    var versionCode: Any = 0
    var versionName: Any = ""
    var minSdk: Any = 0
    var targetSdk: Any = 0
    var compileSdk: Any = 0
    var minSdkVersion: Any = 0
    var targetSdkVersion: Any = 0
    var compileSdkVersion: Any = 0
    var compileSdkPreview: Any = ""
    var abiFilters = mutableListOf<String>()
    var sourceCompatibility: Any = ""
    var targetCompatibility: Any = ""
    var languageVersion: Any = ""
    val java: Fake get() = this
    val buildFeatures: Fake get() = this
    val ndk: Fake get() = this
    fun ndk(b: Fake.() -> Unit) {}
    fun include(vararg s: String) {}
    fun minSdkVersion(s: Any) {}
    fun targetSdkVersion(s: Any) {}
    fun compileSdkVersion(s: Any) {}
    fun versionCode(s: Any) {}
    fun minSdk(s: Any) {}
    fun jcenter() {}
    fun files(vararg s: String) {}
    fun id(s: String): Fake = this
    fun kotlin(s: String): Fake = this
    fun alias(s: Any): Fake = this
    infix fun version(s: String): Fake = this
    infix fun apply(b: Boolean): Fake = this
    fun apply(plugin: String) {}
    fun plugins(b: Fake.() -> Unit) {}
    fun dependencies(b: Fake.() -> Unit) {}
    fun repositories(b: Fake.() -> Unit) {}
    fun buildscript(b: Fake.() -> Unit) {}
    fun android(b: Fake.() -> Unit) {}
    fun defaultConfig(b: Fake.() -> Unit) {}
    fun dev(b: Fake.() -> Unit) {}
    fun abi(b: Fake.() -> Unit) {}
    fun buildFeatures(b: Fake.() -> Unit) {}
    fun dataBinding(b: Fake.() -> Unit) {}
    fun java(b: Fake.() -> Unit) {}
    fun toolchain(b: Fake.() -> Unit) {}
    fun other(b: Fake.() -> Unit) {}
    operator fun String.invoke(s: String) {}
    fun implementation(s: Any) {}
}
fun fake(b: Fake.() -> Unit) {}

fake {
    android {
        defaultConfig {
            versionCode = 2100000000
            versionCode = 1999999999
            versionCode = 2_000_000_000
            versionCode = 0x7fffffff
            versionCode(2000000001)
            versionCode = 3000000000
            versionName = "2000000000"
            packageName = "a.b"
            packageNameSuffix = "x"
            applicationIdSuffix = "nodot"
            applicationIdSuffix = ".dot"
            applicationIdSuffix = ""
            applicationIdSuffix = "$packageName"
            minSdkVersion("15")
            minSdkVersion("9")
            minSdkVersion(15)
            minSdkVersion("O")
            minSdkVersion = "14"
            targetSdkVersion("34")
            targetSdkVersion(34)
            targetSdk = "33"
            minSdk = 1
            minSdk = 0
            minSdk = 16
            minSdk = 0xf
            targetSdk = 32
            targetSdk = 33
            targetSdk = 36
            targetSdk = 37
            targetSdk = 38
            minSdk(14)
        }
        compileSdkVersion("34")
        compileSdkVersion("android-34")
        compileSdk = "35"
    }
    packageName = "top"
    packageNameSuffix = "top"
    applicationIdSuffix = "top"
    other { packageNameSuffix = "o"; versionCode = 2000000000; minSdk = 3; packageName = "o" }
    abi {
        include("x86")
        include("x86", "armeabi")
        include("x86_64")
        include("arm64-v8a")
    }
    ndk {
        abiFilters += listOf("armeabi-v7a")
        abiFilters += "x86"
        abiFilters += listOf("armeabi-v7a", "x86_64")
        abiFilters.add("x86")
        abiFilters.addAll(listOf("x86"))
        abiFilters = mutableListOf("arm")
        include("mips")
    }
    ndk.abiFilters += "direct"
    other { abiFilters += "other" }
    abi { abiFilters += "abi-abifilters" }
    defaultConfig { ndk.abiFilters.add("y") }
    dev { minSdk = 21; minSdkVersion("21") }
    repositories { jcenter() }
    buildscript { repositories { jcenter() } }
    other { jcenter() }
    jcenter()
    repositories.run { }
    plugins {
        id("android")
        id("android-library")
        id("android") version "1.0"
    }
    apply(plugin = "android")
    apply(plugin = "android-library")
    dependencies {
        implementation("com.example:fake:1.+")
        implementation(files("/fake/abs.jar"))
    }
    other {
        dependencies {
        }
    }
}
