plugins {
    `java-gradle-plugin`
}
repositories { google(); mavenCentral() }
dependencies { compileOnly("com.android.tools.build:gradle-api:9.6.0-alpha02") }
gradlePlugin { plugins { create("t") { id = "release-tests"; implementationClass = "ReleaseTests" } } }
