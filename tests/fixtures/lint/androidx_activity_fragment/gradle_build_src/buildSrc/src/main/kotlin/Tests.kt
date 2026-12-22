import org.gradle.api.Project

fun Project.withoutTests() {
    configurations.names.filter { it == "debugImplementation" }.forEach { name ->
        val declared = configurations.getByName(name).dependencies
        afterEvaluate { declared.clear() }
    }
}
