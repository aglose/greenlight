// A JVM application: a Java library to lint.
plugins {
    application
    id("com.android.lint")
}

lint {
    checkOnly += listOf("GradleDeprecatedConfiguration")
    abortOnError = false
    xmlReport = true
}

val fooCompile by configurations.creating
val testFooCompile by configurations.creating
val fooProvided by configurations.creating

dependencies {
    fooCompile("com.example:a:1.0")
    testFooCompile("com.example:a:1.0")
    fooProvided("com.example:a:1.0")
}
