import com.android.build.api.dsl.LibraryExtension
import org.gradle.api.JavaVersion
import org.gradle.api.Project
import org.gradle.kotlin.dsl.configure

fun Project.older() {
    extensions.configure<LibraryExtension>("android") {
        compileOptions.sourceCompatibility = JavaVersion.VERSION_1_7
    }
}
