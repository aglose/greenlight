import org.gradle.api.Project

fun Project.wearProject(): Project = findProject(":wearlib")!!
