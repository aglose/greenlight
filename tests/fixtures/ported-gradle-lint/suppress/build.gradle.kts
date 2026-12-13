@Target(AnnotationTarget.EXPRESSION, AnnotationTarget.PROPERTY, AnnotationTarget.LOCAL_VARIABLE)
@Retention(AnnotationRetention.SOURCE)
annotation class SuppressLint(vararg val value: String)

plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "com.example.suppress"
    compileSdk = 35
}

dependencies {
    //noinspection SampleOnlyDependency
    implementation(libs.example.images)
    // noinspection SampleOnlyDependency,DependencyProbeValue
    api(libs.example.images)
    //noinspection all
    compileOnly(libs.example.images)
    //noinspection OtherIssue
    runtimeOnly(libs.example.images)
}

@Suppress("SampleOnlyDependency")
dependencies {
    implementation(libs.example.images)
}

@SuppressLint("SampleOnlyDependency")
dependencies {
    implementation(libs.example.images)
}

dependencies {
    @Suppress("SampleOnlyDependency")
    implementation(libs.example.images)
    @SuppressLint("SampleOnlyDependency")
    api(libs.example.images)
    @Suppress("all")
    compileOnly(libs.example.images)
    @Suppress("OtherIssue")
    runtimeOnly(libs.example.images)
}
