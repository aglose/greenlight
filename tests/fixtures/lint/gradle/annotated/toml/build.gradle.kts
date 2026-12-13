// Annotated statements and blocks, for the dependencies lint would move to the version catalog.
plugins {
    alias(libs.plugins.android.application)
}

android {
    namespace = "test.toml"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += "UseTomlInstead"
        abortOnError = false
        xmlReport = true
    }
}

fun platformName(): String = System.getProperty("os.name")

val custom by configurations.creating

dependencies {
    @Suppress("X") custom("${platformName()}:annotated")
    @Suppress("X")
    custom("${platformName()}:next-line")
    custom("${platformName()}:plain")
    @Suppress("UseTomlInstead") custom("${platformName()}:suppressed")
    @Suppress("X") constraints {
        implementation("${platformName()}:in-annotated-block")
    }
    constraints {
        @Suppress("X") implementation("${platformName()}:annotated-in-block")
        implementation("${platformName()}:in-block")
    }
}
