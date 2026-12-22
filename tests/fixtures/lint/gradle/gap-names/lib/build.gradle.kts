// What greenlight leaves to lint: a coordinate it would have to evaluate, and a version that is
// not one published version as written.
plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "test.lib"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += listOf("BomWithoutPlatform", "KtxExtensionAvailable")
        abortOnError = false
        xmlReport = true
    }
}

val probeImplementation by configurations.creating
val v = "1.12.0"
val group = "androidx.core"
val composeGroup = "androidx.compose"
val coreVersion = "core:1.12.0"

dependencies {
    probeImplementation("androidx.core:core:$v")
    probeImplementation("$group:core:1.12.0")
    probeImplementation("androidx.core:core:${"1.12.0"}")
    probeImplementation("androidx.core:core:[1.12.0,1.13.0)")
    probeImplementation("androidx.core:core:[1.12.0,1.13.0)!!1.12.0")
    probeImplementation("androidx.core:core:1.12.0!!1.12.0")
    probeImplementation("androidx.core:core:1.12.0 ")
    probeImplementation("androidx.core:$coreVersion")
    probeImplementation("$composeGroup:compose-bom:2024.01.00")
    probeImplementation("androidx.compose:compose-bom:" + "2024.01.00")
    probeImplementation("androidx.compose:compose-bom:" + v)
    probeImplementation("""androidx.compose:compose-bom:2024.01.00""")
    probeImplementation("""androidx.core:core:1.12.0""")
}
