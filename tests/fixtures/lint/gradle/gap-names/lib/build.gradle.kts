// What greenlight leaves to lint: a coordinate it would have to evaluate, a version that is not one
// published version as written, and a dependency in an anonymous function.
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
val joined = "2024:01:00".replace(":", ".")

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
    probeImplementation("androidx.compose:compose-bom:\u0032024.01.00")
    probeImplementation("androidx.compose:compose-bom:$joined")
    probeImplementation("""androidx.compose:compose-bom:2024.01.00""")
    probeImplementation("""androidx.core:core:1.12.0""")
}

dependencies(fun DependencyHandlerScope.() { probeImplementation("androidx.compose:compose-bom:2024.01.00") })
