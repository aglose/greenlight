plugins {
    `kotlin-dsl`
}

repositories {
    google()
    mavenCentral()
    gradlePluginPortal()
}

dependencies {
    implementation("com.android.tools.build:gradle:9.6.0-alpha02")
}

kotlin.sourceSets["main"].kotlin.srcDir("../tools/src")
