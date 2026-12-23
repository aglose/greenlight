plugins {
    id("com.android.library")
}

android {
    namespace = "test.shapes"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += "TestManifestGradleConfiguration"
        disable += setOf("ObsoleteLintCustomCheck", "UnknownIssueId")
        abortOnError = false
        xmlReport = true
    }
}

class Fake {
    var dep: Any = ""
    var implementation: Any = ""
    var customApi: Any = ""
    val api: Fake get() = this
    fun implementation(s: Any) {}
    fun api(s: Any) {}
    fun compileOnly(s: Any) {}
    fun runtimeOnly(s: Any) {}
    fun annotationProcessor(s: Any) {}
    fun lintChecks(s: Any) {}
    fun lintPublish(s: Any) {}
    fun androidTestImplementation(s: Any) {}
    fun androidFlavorTestImplementation(s: Any) {}
    fun androidTestDebugImplementation(s: Any) {}
    fun testImplementation(s: Any) {}
    fun testFixturesApi(s: Any) {}
    fun testName(s: Any) {}
    fun debugImplementation(s: Any) {}
    fun debugFlavorImplementation(s: Any) {}
    fun stagingDebugImplementation(s: Any) {}
    fun debugApi(s: Any) {}
    fun releaseImplementation(s: Any) {}
    fun customImplementation(s: Any) {}
    fun customApi(s: Any) {}
    fun anotherConfig(s: Any) {}
    fun Implementation(s: Any) {}
    fun IMPLEMENTATIONx(s: Any) {}
    fun apiary(s: Any) {}
    fun kapt(s: Any) {}
    fun ksp(s: Any) {}
    fun platform(s: Any): Any = s
    fun dependencies(b: Fake.() -> Unit) {}
    operator fun String.invoke(s: String) {}
}
fun fake(b: Fake.() -> Unit) {}

val v = "1.13.1"

fake {
    dependencies {
        implementation("androidx.compose.ui:ui-test-manifest:$v")
        api("androidx.compose.ui:ui-test-manifest:1.13.1")
        compileOnly("androidx.compose.ui:ui-test-manifest:1.13.1")
        runtimeOnly("androidx.compose.ui:ui-test-manifest:1.13.1")
        annotationProcessor("androidx.compose.ui:ui-test-manifest:1.13.1")
        lintChecks("androidx.compose.ui:ui-test-manifest:1.13.1")
        lintPublish("androidx.compose.ui:ui-test-manifest:1.13.1")
        androidTestImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
        androidFlavorTestImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
        androidTestDebugImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
        testImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
        testFixturesApi("androidx.compose.ui:ui-test-manifest:1.13.1")
        testName("androidx.compose.ui:ui-test-manifest:1.13.1")
        debugImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
        debugFlavorImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
        stagingDebugImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
        debugApi("androidx.compose.ui:ui-test-manifest:1.13.1")
        releaseImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
        customImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
        customApi("androidx.compose.ui:ui-test-manifest:1.13.1")
        anotherConfig("androidx.compose.ui:ui-test-manifest:1.13.1")
        Implementation("androidx.compose.ui:ui-test-manifest:1.13.1")
        IMPLEMENTATIONx("androidx.compose.ui:ui-test-manifest:1.13.1")
        apiary("androidx.compose.ui:ui-test-manifest:1.13.1")
        kapt("androidx.compose.ui:ui-test-manifest:1.13.1")
        ksp("androidx.compose.ui:ui-test-manifest:1.13.1")
        "implementation"("androidx.compose.ui:ui-test-manifest:1.13.1")
        "androidTestImplementation"("androidx.compose.ui:ui-test-manifest:1.13.1")
        `implementation`("androidx.compose.ui:ui-test-manifest:1.13.1")
        implementation("androidx.compose.ui:ui-test-manifest")
        implementation("androidx.compose.ui:ui-test-manifest-android:1.13.1")
        implementation("androidx.compose.ui:ui-test:1.13.1")
        implementation(platform("androidx.compose.ui:ui-test-manifest:1.13.1"))
        implementation("""androidx.compose.ui:ui-test-manifest:1.13.1""")
        implementation = "androidx.compose.ui:ui-test-manifest:1.13.1"
        this.implementation = "androidx.compose.ui:ui-test-manifest:1.13.1"
        customApi = "androidx.compose.ui:ui-test-manifest:1.13.1"
        dep = "androidx.compose.ui:ui-test-manifest:1.13.1"
        api.dep = "androidx.compose.ui:ui-test-manifest:1.13.1"
        //noinspection TestManifestGradleConfiguration
        implementation("androidx.compose.ui:ui-test-manifest:1.13.1")
        @Suppress("TestManifestGradleConfiguration") implementation("androidx.compose.ui:ui-test-manifest:1.13.1")
    }
}

dependencies {
    debugImplementation("androidx.compose.ui:ui-test-manifest:1.13.1")
}
