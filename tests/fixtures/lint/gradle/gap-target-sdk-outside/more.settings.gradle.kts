gradle.beforeProject {
    if (name == "hooked2") {
        plugins.withId("com.android.application") { dependencies.add("implementation", project(":wearlib")) }
    }
}
