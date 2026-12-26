plugins { id("com.android.application") }
android {
    namespace = "test.probes"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        targetSdk = 35
        versionCode = 2000000000
    }
    lint {
        checkOnly += listOf("OldTargetApi", "GradleDynamicVersion", "GradlePath", "HighAppVersionCode", "AnnotationProcessorOnCompilePath")
        abortOnError = false
        xmlReport = true
    }
}

val probeImplementation by configurations.creating
val probeAnnotationProcessor by configurations.creating
dependencies {
    probeImplementation("com.example:floating:1.+")
    probeImplementation("com.example:pinned:1.0")
    add("probeImplementation", "com.example:indirect:2.+")
    probeImplementation(files("/absolute.jar"))
    probeImplementation(files("libs/local.jar"))
    probeImplementation("com.google.dagger:dagger-compiler:2.0")
    probeAnnotationProcessor("com.google.dagger:dagger-compiler:2.0")
    // probeImplementation("com.example:comment:1.+")
}
