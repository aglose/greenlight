import dev.detekt.gradle.Detekt

plugins {
    id("dev.detekt")
}

val libs = extensions.getByType<VersionCatalogsExtension>().named("libs")

detekt {
    buildUponDefaultConfig = true
    parallel = true
    config.setFrom(rootProject.files("config/detekt/detekt.yml"))
    baseline = file("detekt-baseline.xml")
}

dependencies {
    detektPlugins(project(":tools:detekt-rules"))
    detektPlugins(libs.findLibrary("detekt-compose").get())
    detektPlugins(libs.findLibrary("detekt-extra").get())
}

tasks.withType<Detekt>().configureEach {
    exclude("**/generated/**")
    reports {
        checkstyle.required = true
        sarif.required = true
    }
}
