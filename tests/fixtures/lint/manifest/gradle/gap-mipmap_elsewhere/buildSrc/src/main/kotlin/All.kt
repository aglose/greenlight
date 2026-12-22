import com.android.build.api.dsl.ApplicationExtension

fun ApplicationExtension.keepAll() {
    defaultConfig.resourceConfigurations.clear()
}
