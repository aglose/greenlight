plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "com.example.undelivered"
    compileSdk = 35
}

val group = "com.example"
val myDep = "com.example:images:1.0.0"
val mySet = configurations.maybeCreate("mySet")

dependencies {
    mySet("$group:images:1.0.0")
    mySet("${group}:images:1.0.0")
    mySet("""com.example:images:1.0.0""")
    mySet("com.example:images:\u0031.0")
    mySet(libs.example.core.get())
    mySet(kotlin("stdlib"))
    mySet(platform(libs.example.images))
    mySet(enforcedPlatform("com.example:images:1.0.0"))
    mySet(testFixtures(project(":app")))
    mySet(project(":app"))
    mySet(files("libs/a.jar"))
    mySet(fileTree("libs"))
    mySet(myDep)
    mySet(group + ":images:1.0.0")
    add("mySet", libs.example.images)
    mySet(dependencyNotation = libs.example.images)
    mySet(dependencyNotation = "com.example:images:1.0.0")
    mySet(group = "com.example", name = "images", version = "1.0.0")
    mySet("com.example", "images", "1.0.0")
    mySet(libs.example.images) { isTransitive = false }
    constraints {
        api(libs.example.images)
        mySet(libs.example.images)
    }
    project.dependencies.add("mySet", libs.example.images)
    "mySet"(libs.example.images)
    mySet(libs.example.images)
}
