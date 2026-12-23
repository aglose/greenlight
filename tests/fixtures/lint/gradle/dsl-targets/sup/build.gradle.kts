plugins {
    id("com.android.library")
}

android {
    namespace = "test.sup"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += listOf("AnnotationProcessorOnCompilePath", "UseOfBundledGooglePlayServices", "ChromeOsAbiSupport", "DataBindingWithoutKapt", "GradleDeprecated", "DevModeObsolete", "HighAppVersionCode", "InstantAppDeprecation", "JavaPluginLanguageLevel", "JcenterRepositoryObsolete", "MinSdkTooLow", "GradlePath", "GradleDynamicVersion", "StringShouldBeInt", "OldTargetApi", "ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion")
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
    fun implementation(a: Any, b: Any) {}
    fun implementation(a: Any, b: Any, c: Any) {}
    fun implementation(group: String, name: String, version: String, x: Int = 0) {}
    val commonMain: Fake get() = this
    fun commonMain(b: Fake.() -> Unit) {}
    val dependencies: Fake get() = this
    val defaultConfig: Fake get() = this
    val android: Fake get() = this
    fun declarativeDependencies(b: Fake.() -> Unit) {}
    fun add(b: Fake.() -> Unit) {}
    fun androidx(b: Fake.() -> Unit) {}
    fun androidFoo(b: Fake.() -> Unit) {}
    fun compileOptions(b: Fake.() -> Unit) {}
}
fun fake(b: Fake.() -> Unit) {}

val probe by configurations.creating
val probeImplementation by configurations.creating

dependencies {
    probe("com.example:first:1.+")
    //noinspection GradleDynamicVersion
    probe("com.example:a:1.+")
    // noinspection GradleDynamicVersion
    probe("com.example:b:1.+")

    //noinspection GradleDynamicVersion

    probe("com.example:c:1.+")
    probe("com.example:d:1.+") //noinspection GradleDynamicVersion
    probe("com.example:e:1.+")
    /* noinspection GradleDynamicVersion */
    probe("com.example:f:1.+")
    @Suppress("GradleDynamicVersion")
    probe("com.example:g:1.+")
    //noinspection all
    probe("com.example:h:1.+")
    //noinspection GradleDependency
    probe("com.example:i:1.+")
    //noinspection AnnotationProcessorOnCompilePath
    probeImplementation("com.google.dagger:dagger-compiler:2.0")
    probeImplementation("com.google.dagger:dagger-compiler:2.0")
    if (System.getProperty("x") != null) {
        probe("com.example:if:1.+")
    }
    listOf("a").forEach { probe("com.example:foreach:1.+") }
    probe("com.example:also:1.+").also { }
    run { probe("com.example:run:1.+") }
    val d = probe("com.example:val:1.+")
    probe(("com.example:paren:1.+"))
    probe(dependencyNotation = "com.example:named:1.+")
    probe("com.example\$:x:1.+")
}
//noinspection GradleDynamicVersion
dependencies {
    probe("com.example:blocksup:1.+")
}
@Suppress("GradleDynamicVersion")
dependencies {
    probe("com.example:annsup:1.+")
}

fake {
    commonMain.dependencies {
        implementation("com.example:kmp:1.+")
        implementation(files("/kmp"))
    }
    commonMain {
        dependencies {
            implementation("com.example:kmp2:1.+")
        }
    }
    dependencies.apply {
        implementation("com.example:apply:1.+")
    }
    declarativeDependencies {
        implementation("com.example:decl:1.+")
    }
    dependencies {
        add {
            implementation("com.example:deep:1.+")
            files("/deep")
        }
        implementation("com.example:two:1.+", "x")
        implementation("com.example", "three", "1.+")
        implementation(group = "com.google.android.gms", name = "play-services-instantapps", version = "1.0")
        implementation("com.google.android.gms", "play-services-appindexing", "9.0.0")
        jcenter()
    }
    other {
        repositories {
            jcenter()
        }
        defaultConfig.versionCode = 2000000000
        android.defaultConfig { targetSdk = 34 }
        defaultConfig.apply {
            versionCode = 2000000000
        }
        compileSdkVersion("30")
        android {
            this.compileSdk = "31"
            androidx { compileSdk = "32" }
            compileOptions { compileSdk = "33" }
        }
        androidFoo {
            compileSdk = "34"
        }
    }
}
