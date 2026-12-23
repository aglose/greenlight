// CRLF, and more than ASCII before the column.
plugins {
    id("com.android.library")
}

android {
    namespace = "test.crlf"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
    }
    lint {
        checkOnly += listOf("LifecycleAnnotationProcessorWithJava8")
        abortOnError = false
        xmlReport = true
    }
}

val probe by configurations.creating

dependencies {
    /* é𝒳日本 */ probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
	probe(
        "androidx.lifecycle:lifecycle-compiler:2.8.0"
    )
    probe("""androidx.lifecycle:lifecycle-compiler
:2.8.0""".replace("\n", ""))
    val é = 1; probe /* é */ ("androidx.lifecycle:lifecycle-compiler:2.8.0") // é
}
