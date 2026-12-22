import org.gradle.api.Plugin
import org.gradle.api.Project

object Deps {
    const val round = "com.google.android.horologist:horologist-images-base:0.8.4-alpha@aar"
}

class WearPlugin : Plugin<Project> {
    override fun apply(project: Project) {
        project.dependencies.add("implementation", Deps.round)
    }
}
