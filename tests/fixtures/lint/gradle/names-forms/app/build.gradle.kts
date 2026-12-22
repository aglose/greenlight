// Where a dependency may stand, and what may be written for one.
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "test.app"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += listOf("BomWithoutPlatform", "GradleDeprecatedConfiguration", "KtxExtensionAvailable")
        abortOnError = false
        xmlReport = true
    }
}

val probeImplementation by configurations.creating
val fooCompile by configurations.creating
val v = "1.0"
val colon = "1.0:x"
val nothing: Any? = null

fun fooCompile(block: Any) = block
fun block(body: () -> Unit) = body()

dependencies {
    // To UAST an elvis is no binary expression, and what is in one is in no block.
    probeImplementation("androidx.compose:compose-bom:1.0")
    nothing ?: probeImplementation("androidx.compose:compose-bom:1.0")
    probeImplementation("androidx.compose:compose-bom:1.0") ?: nothing
    nothing ?: fooCompile("com.example:a:1.0")
    1 to probeImplementation("androidx.compose:compose-bom:1.0")
    fooCompile("com.example:a:1.0") to 1
    block { nothing ?: probeImplementation("androidx.compose:compose-bom:1.0") }
    nothing ?: block { probeImplementation("androidx.compose:compose-bom:1.0") }

    // An anonymous function is a lambda, and a lambda no value.
    fooCompile(fun() { })
    fooCompile({ })
    fooCompile("com.example:a:1.0")

    // lint asks for a comment at the coordinate of a BOM, and at the configuration's name.
    //noinspection BomWithoutPlatform
    probeImplementation(
        "androidx.compose:compose-bom:1.0"
    )
    probeImplementation(
        //noinspection BomWithoutPlatform
        "androidx.compose:compose-bom:1.0"
    )
    //noinspection GradleDeprecatedConfiguration
    fooCompile(
        "com.example:a:1.0"
    )
    @Suppress("BomWithoutPlatform")
    probeImplementation("androidx.compose:compose-bom:1.0")

    // A version put together: a colon in it is not known to be none.
    probeImplementation("androidx.compose:compose-bom:" + "1.0")
    probeImplementation("androidx.compose:compose-bom:" + v)
    probeImplementation("androidx.compose:" + "compose-bom:$v")
    probeImplementation("androidx.compose:compose-bom:" + colon)
    probeImplementation("androidx.compose:compose-bom:1.0" + 1)
    probeImplementation("androidx.compose:compose-bom:\$v")
}
