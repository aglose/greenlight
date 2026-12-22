// BomWithoutPlatform: which coordinates, which configurations, which forms of a value.
plugins {
    alias(libs.plugins.android.application)
}

android {
    namespace = "test.bom"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += listOf("BomWithoutPlatform")
        abortOnError = false
        xmlReport = true
    }
}

val probeImplementation by configurations.creating
val probeApi by configurations.creating
val probeCompile by configurations.creating
val probe by configurations.creating
val implementationProbe by configurations.creating
val v = "1.0"
val composeBom = "androidx.compose:compose-bom:2024.01.00"

dependencies {
    // Every BOM of the list.
    probeImplementation("androidx.compose:compose-bom:2024.01.00")
    probeImplementation("com.google.firebase:firebase-bom:33.0.0")
    probeImplementation("org.jetbrains.kotlin:kotlin-bom:2.0.0")
    probeImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-bom:1.8.0")
    probeImplementation("io.ktor:ktor-bom:2.3.0")
    probeImplementation("com.squareup.okio:okio-bom:3.0.0")
    probeImplementation("com.squareup.okhttp3:okhttp-bom:4.12.0")
    probeImplementation("com.squareup.wire:wire-bom:4.9.0")
    probeImplementation("com.fasterxml.jackson:jackson-bom:2.16.0")
    probeImplementation("io.grpc:grpc-bom:1.60.0")
    probeImplementation("org.http4k:http4k-bom:5.0.0.0")
    probeImplementation("org.http4k:http4k-connect-bom:5.0.0.0")
    probeImplementation("org.junit:junit-bom:5.10.0")
    probeImplementation("io.kotest:kotest-bom:5.8.0")
    probeImplementation("io.cucumber:cucumber-bom:7.15.0")
    probeImplementation("io.arrow-kt:arrow-stack:1.2.0")
    probeImplementation("io.sentry:sentry-bom:7.0.0")
    probeImplementation("dev.chrisbanes.compose:compose-bom:2024.01.00-alpha01")
    probeImplementation("org.ow2.asm:asm-bom:9.6")
    probeImplementation("software.amazon.awssdk:bom:2.21.0")
    probeImplementation("com.walletconnect:android-bom:1.21.0")
    // Not in it.
    probeImplementation("io.micrometer:micrometer-bom:1.12.0")
    probeImplementation("androidx.compose:compose-bom-alpha:2024.01.00")
    probeImplementation("androidx.core:core:1.12.0")

    // The configurations.
    probeApi("androidx.compose:compose-bom:2024.01.00")
    probeCompile("androidx.compose:compose-bom:2024.01.00")
    probe("androidx.compose:compose-bom:2024.01.00")
    implementationProbe("androidx.compose:compose-bom:2024.01.00")
    "probeImplementation"("androidx.compose:compose-bom:2024.01.00")
    add("probeImplementation", "androidx.compose:compose-bom:2024.01.00")

    // A platform.
    probeImplementation(platform("androidx.compose:compose-bom:2024.01.00"))
    probeImplementation(enforcedPlatform("androidx.compose:compose-bom:2024.01.00"))
    probeImplementation(platform(libs.compose.bom))
    probeImplementation(dependencies.platform("androidx.compose:compose-bom:2024.01.00"))

    // The coordinate.
    probeImplementation("com.google.firebase:firebase-bom")
    probeImplementation("com.google.firebase:firebase-bom:33.0.0@pom")
    probeImplementation("com.google.firebase:firebase-bom:33.0.0:classifier")
    probeImplementation("com.google.firebase:firebase-bom:33.+")
    probeImplementation("com.google.firebase:firebase-bom:$v")
    probeImplementation("com.google.firebase:firebase-bom:${v}")
    probeImplementation("com.google.firebase:" + "firebase-bom:33.0.0")
    probeImplementation("com.google.firebase:firebase-bom:33.0.0") { isTransitive = false }
    probeImplementation(group = "com.google.firebase", name = "firebase-bom", version = "33.0.0")
    probeImplementation("com.google.firebase", "firebase-bom", "33.0.0")
    probeImplementation(dependencyNotation = "com.google.firebase:firebase-bom:33.0.0")
    probeImplementation(kotlin("bom"))
    probeImplementation(files("libs/firebase-bom.jar"))

    // A version catalog.
    probeImplementation(libs.compose.bom)
    probeImplementation(libs.firebase.bom)
    probeImplementation(libs.junit.junit5.bom)
    probeImplementation(libs.okhttp.bom)
    probeImplementation(libs.grpc.bom)
    probeImplementation(libs.sentry.bom)
    probeImplementation(libs.bom)
    probeImplementation(libs.core)
    probeImplementation(libs.bundles.boms)
    probeImplementation((libs.compose.bom))
    probeImplementation(libs.compose.bom.get())
    probeImplementation(libs
        .compose.bom)
    probeImplementation(libs.compose.bom) { isTransitive = false }
    probeImplementation(deps.compose.bom)
    probe(libs.compose.bom)
    probeApi( /* before */ libs.compose.bom /* after */ )

    constraints {
        implementation("androidx.compose:compose-bom:2024.01.00")
        implementation(libs.compose.bom)
        api("androidx.compose:compose-bom:2024.01.00")
        probeImplementation("androidx.compose:compose-bom:2024.01.00")
    }

    //noinspection BomWithoutPlatform
    probeImplementation("androidx.compose:compose-bom:2024.01.00")
    @Suppress("BomWithoutPlatform") probeImplementation("androidx.compose:compose-bom:2024.01.00")
    @Suppress("X") probeImplementation("androidx.compose:compose-bom:2024.01.00")
}

// The configurations of a build, and forms Gradle does not have.
class Fake {
    var implementation: Any = ""
    fun implementation(s: Any) {}
    fun api(s: Any) {}
    fun debugApi(s: Any) {}
    fun androidTestImplementation(s: Any) {}
    fun compileOnly(s: Any) {}
    fun runtimeOnly(s: Any) {}
    fun testFixtures(s: Any): Any = s
    fun platform(s: Any): Any = s
    fun dependencies(b: Fake.() -> Unit) {}
    fun other(b: Fake.() -> Unit) {}
    val libs: Fake get() = this
    val compose: Fake get() = this
    val bom: Fake get() = this
    val dash: Fake get() = this
}
val fake = Fake()

fake.dependencies {
    implementation("androidx.compose:compose-bom:2024.01.00")
    api("androidx.compose:compose-bom:2024.01.00")
    debugApi("androidx.compose:compose-bom:2024.01.00")
    androidTestImplementation("androidx.compose:compose-bom:2024.01.00")
    compileOnly("androidx.compose:compose-bom:2024.01.00")
    runtimeOnly("androidx.compose:compose-bom:2024.01.00")
    implementation(testFixtures("androidx.compose:compose-bom:2024.01.00"))
    implementation((platform("androidx.compose:compose-bom:2024.01.00")))
    implementation(libs.compose.bom)
    implementation(libs.compose.dash)
    implementation = "androidx.compose:compose-bom:2024.01.00"
    api(composeBom)
    other {
        implementation("androidx.compose:compose-bom:2024.01.00")
        api("androidx.compose:compose-bom:2024.01.00")
        other { implementation("androidx.compose:compose-bom:2024.01.00") }
    }
    if (project.hasProperty("x")) {
        implementation("androidx.compose:compose-bom:2024.01.00")
    }
}
fake.other {
    implementation("androidx.compose:compose-bom:2024.01.00")
}
