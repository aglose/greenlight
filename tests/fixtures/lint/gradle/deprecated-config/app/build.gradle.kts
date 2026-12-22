// GradleDeprecatedConfiguration in an application without dynamic features: every deprecated
// configuration has one replacement.
plugins {
    alias(libs.plugins.android.application)
}

android {
    namespace = "test.app"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += listOf("GradleDeprecatedConfiguration")
        abortOnError = false
        xmlReport = true
    }
}

val fooCompile by configurations.creating
val testCompile by configurations.creating
val testDebugCompile by configurations.creating
val androidTestDebugCompile by configurations.creating
val testedCompile by configurations.creating
val fooProvided by configurations.creating
val fooApk by configurations.creating
val compiled by configurations.creating
val fooCompileOnly by configurations.creating
val fooapk by configurations.creating
val v = "1.0"

dependencies {
    fooCompile("com.example:a:1.0")
    testCompile("com.example:a:1.0")
    testDebugCompile("com.example:a:1.0")
    androidTestDebugCompile("com.example:a:1.0")
    testedCompile("com.example:a:1.0")
    fooProvided("com.example:a:1.0")
    fooApk("com.example:a:1.0")
    compiled("com.example:a:1.0")
    fooCompileOnly("com.example:a:1.0")
    fooapk("com.example:a:1.0")

    // Whatever the value is.
    fooCompile("com.example:a:$v")
    fooCompile("com.example:a")
    fooCompile(project(":lib"))
    fooCompile(files("libs/a.jar"))
    fooCompile(files("/libs/a.jar"))
    fooCompile(files("libs/a.jar", "libs/b.jar"))
    fooCompile(fileTree("libs"))
    fooCompile(platform("com.example:a:1.0"))
    fooCompile(libs.core)
    // More than one argument, or a named one: no property.
    fooCompile("com.example:a:1.0") { isTransitive = false }
    fooCompile("com.example", "a", "1.0")
    fooCompile(group = "com.example", name = "a", version = "1.0")
    fooCompile(dependencyNotation = "com.example:a:1.0")
    "fooCompile"("com.example:a:1.0")
    add("fooCompile", "com.example:a:1.0")

    constraints {
        fooCompile("com.example:a:1.0")
    }

    //noinspection GradleDeprecatedConfiguration
    fooCompile("com.example:a:1.0")
    @Suppress("GradleDeprecatedConfiguration") fooCompile("com.example:a:1.0")
    @Suppress("X") fooCompile("com.example:a:1.0")
    @Suppress("X")
    fooProvided("com.example:a:1.0")
    listOf("a").forEach { fooCompile("com.example:$it:1.0") }
}

// The names themselves, which this version of the plugin no longer has, and other forms.
class Fake {
    var compile: Any = ""
    fun compile(s: Any) {}
    fun Compile(s: Any) {}
    fun debugCompile(s: Any) {}
    fun provided(s: Any) {}
    fun Provided(s: Any) {}
    fun debugProvided(s: Any) {}
    fun testProvided(s: Any) {}
    fun apk(s: Any) {}
    fun debugApk(s: Any) {}
    fun buildscript(b: Fake.() -> Unit) {}
    fun dependencies(b: Fake.() -> Unit) {}
    fun declarativeDependencies(b: Fake.() -> Unit) {}
    fun other(b: Fake.() -> Unit) {}
    fun holder(b: Holder.() -> Unit) {}
}
class Holder {
    val dependencies = Fake()
}
val fake = Fake()

fake.dependencies {
    compile("com.example:a:1.0")
    Compile("com.example:a:1.0")
    debugCompile("com.example:a:1.0")
    provided("com.example:a:1.0")
    Provided("com.example:a:1.0")
    debugProvided("com.example:a:1.0")
    testProvided("com.example:a:1.0")
    apk("com.example:a:1.0")
    debugApk("com.example:a:1.0")
    compile = "com.example:a:1.0"
    this.compile = "com.example:a:1.0"
    this.compile("com.example:a:1.0")
}
fake.declarativeDependencies {
    compile("com.example:a:1.0")
}
fake.other {
    compile("com.example:a:1.0")
}
fake.holder {
    dependencies.compile("com.example:a:1.0")
    dependencies.compile = "com.example:a:1.0"
}
fake.other {
    buildscript {
        dependencies {
            compile("com.example:a:1.0")
        }
    }
}
