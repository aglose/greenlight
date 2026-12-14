buildscript {
    dependencies {
        classpath(libs.example.images)
        classpath("com.example:core:1.0.0")
    }
    @Suppress("X") dependencies {
        classpath(libs.example.images)
    }
}

plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "com.example.forms"
    compileSdk = 35
}

// Stand-ins for the blocks of other plugins (Kotlin Multiplatform's `androidMain.dependencies { }`,
// Declarative Gradle's `declarativeDependencies { }`) and for any block in `dependencies { }`:
// lint reads the script's syntax, not what the names mean.
class Declarations {
    fun implementation(dependency: Any) {}
    fun api(dependency: Any) {}
}
object androidMain {
    fun dependencies(block: Declarations.() -> Unit) = Declarations().block()
}
fun declarativeDependencies(block: Declarations.() -> Unit) = Declarations().block()
fun DependencyHandlerScope.add(block: Declarations.() -> Unit) = Declarations().block()

dependencies {
    constraints {
        implementation("com.example:core:1.0.0")
        implementation(libs.example.images)
    }
    @Suppress("X") constraints {
        implementation(libs.example.images)
    }
    add {
        implementation(libs.example.images)
    }
	implementation(libs.example.images)
		api(libs.example.core)
    /* é */ implementation(libs.example.images)
    /* 😀 */ implementation(libs.example.images)
    /* 😀 é	*/ api("com.example:core:1.0.0")
}

androidMain.dependencies {
    implementation(libs.example.images)
    api(libs.example.core)
}

declarativeDependencies {
    implementation(libs.example.images)
    api("com.example:core:1.0.0")
}
