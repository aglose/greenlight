plugins {
    id("com.android.library") version "9.6.0-alpha02" apply false
}

subprojects {
    if (name == "excluded") configurations.configureEach { exclude(module = "fragment-testing-manifest") }
}
