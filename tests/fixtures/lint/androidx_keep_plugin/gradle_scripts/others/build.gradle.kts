plugins {
    id("com.android.library")
}

android {
    namespace = "test.others"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += "MissingKeepAnnotationPlugin"
        disable += setOf("ObsoleteLintCustomCheck", "UnknownIssueId")
        abortOnError = false
        xmlReport = true
    }
}

val coordinate = "androidx.annotation.keep:keep:1.0.0-alpha01"

if (version == "elsewhere") {
    fun implementation(s: String) {}
    implementation("androidx.annotation.keep:keep:1.0.0-alpha01")
    val x = "androidx.annotation.keep:keep:1.0.0"
    listOf("androidx.annotation.keep:keep:1.0.0").forEach { println(it) }
    configurations.all { resolutionStrategy { force("androidx.annotation.keep:keep:1.0.0") } }
    project(":annotation:keep")
}

if (version == "never") {
    dependencies {
        implementation("androidx.annotation:annotation:1.9.0")
        implementation("androidx.annotation.keep")
        implementation("androidx.annotation.keep:other:1.0.0")
        implementation(" androidx.annotation.keep:other:1.0.0")
        implementation("""androidx.annotation.keep:keep:1.0.0""")
        implementation("androidx.annotation.keep:keep:" + "1.0.0".trim())
        implementation(("androidx.annotation.keep:keep:1.0.0"))
        implementation(coordinate)
        implementation(libs.keep.other)
        implementation(libs.bundles.all)
        implementation(libs.annotation.keep.get())
        implementation(project(":other"))
        implementation(group = "androidx.annotation.keep", name = "keep-jvm", version = "1.0.0")
        implementation(group = "androidx.annotation", name = "keep", version = "1.0.0")
        implementation("androidx.annotation:annotation:1.9.0") { exclude(group = "androidx.annotation.keep", module = "keep") }
    }
}

dependencies {
    implementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}
