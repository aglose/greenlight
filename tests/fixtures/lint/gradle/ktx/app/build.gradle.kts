// KtxExtensionAvailable: a library whose `-ktx` artifact Google published at the same version.
plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "test.app"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += listOf("KtxExtensionAvailable")
        abortOnError = false
        xmlReport = true
    }
}

val probe by configurations.creating
val v = "1.12.0"
val core = "androidx.core:core:1.12.0"

dependencies {
    // Every library of the list.
    probe("androidx.activity:activity:1.8.0")
    probe("androidx.collection:collection:1.3.0")
    probe("androidx.core:core:1.12.0")
    probe("androidx.dynamicanimation:dynamicanimation:1.0.0-alpha03")
    probe("androidx.fragment:fragment:1.6.2")
    probe("androidx.lifecycle:lifecycle-livedata-core:2.6.2")
    probe("androidx.lifecycle:lifecycle-livedata:2.6.2")
    probe("androidx.lifecycle:lifecycle-reactivestreams:2.6.2")
    probe("androidx.lifecycle:lifecycle-runtime:2.6.2")
    probe("androidx.lifecycle:lifecycle-viewmodel:2.6.2")
    probe("androidx.navigation:navigation-runtime:2.7.5")
    probe("androidx.navigation:navigation-fragment:2.7.5")
    probe("androidx.navigation:navigation-ui:2.7.5")
    probe("androidx.paging:paging-common:3.2.1")
    probe("androidx.paging:paging-runtime:3.2.1")
    probe("androidx.paging:paging-rxjava2:3.2.1")
    probe("androidx.palette:palette:1.0.0")
    probe("androidx.preference:preference:1.2.1")
    probe("androidx.slice:slice-builders:1.0.0-alpha08")
    probe("androidx.sqlite:sqlite:2.4.0")
    probe("com.google.android.play:core:1.8.1")
    // Not in it, or the extension itself.
    probe("androidx.core:core-ktx:1.12.0")
    probe("androidx.room:room-runtime:2.6.0")
    probe("androidx.work:work-runtime:2.8.1")
    // No `-ktx` artifact at that version.
    probe("androidx.core:core:999.2.0")
    probe("androidx.lifecycle:lifecycle-runtime:2.1.0")
    probe("androidx.dynamicanimation:dynamicanimation:1.0.0")
    probe("com.google.android.play:core:1.10.3")

    // The version.
    probe("androidx.core:core")
    probe("androidx.core:core:1.13.0-alpha01")
    probe("androidx.core:core:1.12")
    probe("androidx.core:core:1.12.+")
    probe("androidx.core:core:+")
    probe("androidx.core:core:1.12.0!!")
    probe("androidx.core:core:1.12.0@aar")
    probe("androidx.core:core:1.12.0:classifier")
    probe("androidx.core:core:")
    probe("androidx.core:" + "core:1.12.0")

    // The form.
    probe("androidx.core", "core", "1.12.0")
    probe(group = "androidx.core", name = "core", version = "1.12.0")
    probe(version = "1.12.0", name = "core", group = "androidx.core")
    probe(group = "androidx.core", name = "core", version = "1.12.0") { isTransitive = false }
    probe("androidx.core:core:1.12.0") { isTransitive = false }
    probe(dependencyNotation = "androidx.core:core:1.12.0")
    probe(platform("androidx.core:core:1.12.0"))
    probe(enforcedPlatform("androidx.core:core:1.12.0"))
    probe(libs.core)
    probe(core)
    "probe"("androidx.core:core:1.12.0")
    add("probe", "androidx.core:core:1.12.0")
    implementation("androidx.core:core:1.12.0")
    constraints {
        implementation("androidx.core:core:1.12.0")
        probe("androidx.core:core:1.12.0")
    }

    //noinspection KtxExtensionAvailable
    probe("androidx.core:core:1.12.0")
    @Suppress("KtxExtensionAvailable") probe("androidx.core:core:1.12.0")
    @Suppress("X") probe("androidx.core:core:1.12.0")
}
