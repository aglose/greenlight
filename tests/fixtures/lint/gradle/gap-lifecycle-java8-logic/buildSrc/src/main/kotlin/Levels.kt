import com.android.build.api.dsl.CompileOptions
import org.gradle.api.JavaVersion

fun CompileOptions.level(number: Int) {
    sourceCompatibility = JavaVersion.toVersion(number)
}
