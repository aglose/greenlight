import org.gradle.api.artifacts.dsl.DependencyHandler

fun DependencyHandler.debugImplementation(notation: Any) {
    println(notation)
}
