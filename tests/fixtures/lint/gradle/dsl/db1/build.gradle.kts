plugins {
    id("com.android.library")
}

android {
    namespace = "test.db1"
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
    plugins { id("kotlin-android") }
    buildFeatures { dataBinding = true }
    dataBinding { isEnabled = true }
    dataBinding { enabled = true }
    buildFeatures.dataBinding = true
    buildFeatures { dataBinding = false }
}
