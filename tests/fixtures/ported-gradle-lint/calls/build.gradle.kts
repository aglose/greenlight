buildscript {
    dependencies {
        classpath(group = "com.example", name = "core", version = "1.0.0")
    }
}

plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "com.example.calls"
    compileSdk = 35
}

// What lint hands to `checkMethodCall` from the dependency blocks (issue #211): named arguments,
// several arguments, trailing lambdas, calls inside arguments and lambdas. No task resolves
// `mySet`, so any notation will do.
val mySet = configurations.maybeCreate("mySet")
fun artifact(name: String) = "com.example:$name:1.0.0"
fun coordinates(group: String, name: String) = "$group:$name:1.0.0"
fun DependencyHandlerScope.nothing() {}
fun <T> pick(vararg values: T): String = "com.example:images:1.0.0"
fun pick(block: () -> Any): String = "com.example:images:1.0.0"
var acc = ""

// Stand-ins, as in forms/: lint reads the script's syntax, not what the names mean.
class Declarations {
    fun implementation(group: String, name: String) {}
    fun api(dependency: Any, transitive: Boolean = true) {}
    fun api(dependency: Any, block: () -> Unit) {}
}
object androidMain {
    fun dependencies(block: Declarations.() -> Unit) = Declarations().block()
}
fun declarativeDependencies(block: Declarations.() -> Unit) = Declarations().block()

dependencies {
    implementation(group = "com.example", name = "images", version = "1.0.0")
    mySet(group = "com.example", name = "core")
    mySet(dependencyNotation = libs.example.images)
    mySet(dependencyNotation = "com.example:images:1.0.0")
    mySet(name = "images", group = "com.example", version = "1.0.0")
    mySet("com.example", "images", "1.0.0")
    implementation(libs.example.core) { isTransitive = false }
    mySet("com.example:core:1.0.0") {
        exclude(group = "com.example", module = "images")
        because("a reason")
    }
    mySet(libs.example.images) {
        isTransitive = true && requireNotNull(true)
    }
    mySet(artifact("images"))
    mySet(artifact(name = "core"))
    mySet(platform(libs.example.images))
    mySet(libs.example.images)
    nothing()
    @Suppress("X") mySet(group = "com.example", name = "images", version = "1.0.0")
    mySet(
        group = "com.example", // a comment
        name = /* inside */ "images",
    )
    mySet /* between */ ("com.example:images:1.0.0")
	mySet(group = "com.example",	name = "é😀")
    mySet((artifact("images")))
    mySet("${artifact("images")}")
    listOf(1).forEach { mySet(artifact("images")) }
    mySet(pick(artifact("a") + artifact("b")))
    mySet(pick(artifact("c") to artifact("d")))
    mySet(pick(artifact("e") == artifact("f")))
    mySet(pick(null ?: artifact("g")))
    mySet(pick(artifact("h") in listOf(artifact("i"))))
    mySet(pick(artifact("j") as Any))
    mySet(pick(artifact("k") is String))
    mySet(pick(!requireNotNull(true)))
    mySet(pick(1..requireNotNull(2)))
    mySet(pick(artifact("l")!!))
    mySet(pick(listOf(artifact("m"))[0]))
    mySet(pick { artifact("n") })
    mySet(pick(if (true) artifact("o") else artifact("p")))
    mySet(pick(artifact("q").length))
    mySet(pick(artifact(name = artifact("r"))))
    mySet(pick(*arrayOf(artifact("s"))))
    mySet(pick<Any>(artifact("t")))
    mySet(pick(artifact("u") != artifact("v") || artifact("w") < artifact("x")))
    mySet(pick(artifact("y") !in listOf<String>() && artifact("z") === artifact("z")))
    mySet(pick(artifact("ab") ?: artifact("ac")))
    acc += artifact("ad")
    mySet(pick { return@pick artifact("ae") })
    mySet(pick l@{ artifact("af") })
    mySet(pick(artifact(`name` = "ag")))
    // An annotation on an argument's expression: lint has the expression without it, unnamed.
    implementation(group = @Suppress("X") "com.example", name = "core")
    mySet(coordinates(group = @Suppress("X") "com.example", name = "images"))
    mySet(dependencyNotation = @Suppress("X") artifact("ah"))
    mySet(pick(@Suppress("X") artifact("ai")))
    mySet(pick(artifact("aj"), @Suppress("X") artifact("ak")))
    mySet(dependencyNotation = l@ artifact("al"))
    constraints {
        implementation("com.example:core:1.0.0") { because("pinned") }
        api(libs.example.images)
    }
}

androidMain.dependencies {
    implementation(group = "com.example", name = "images")
    api(libs.example.core, transitive = false)
    api(libs.example.images, { println() })
}

declarativeDependencies {
    api(dependency = libs.example.images)
}

subprojects {
    dependencies {
        add("implementation", "com.example:core:1.0.0")
    }
}

// A block's call as the value of a `return`, and after `?:`: lint's `parentParent` steps over the
// first, not the second.
run {
    return@run dependencies {
        mySet(artifact("am"))
    }
}

subprojects {
    return@subprojects dependencies {
        add("implementation", "com.example:core:1.0.0")
    }
}

dependencies {
    return@dependencies constraints {
        implementation("com.example:images:1.0.0")
    }
}

dependencies {
    null ?: constraints {
        implementation("com.example:core:1.0.0")
    }
}
