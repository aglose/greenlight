import com.android.build.api.dsl.ApplicationExtension

fun ApplicationExtension.keepDensity() {
    defaultConfig { resourceConfigurations += "xhdpi" }
}
