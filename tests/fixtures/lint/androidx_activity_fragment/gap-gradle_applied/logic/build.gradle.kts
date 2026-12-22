plugins {
    `java-gradle-plugin`
}

dependencies { runtimeOnly("androidx.benchmark:benchmark-gradle-plugin:1.5.0") }

gradlePlugin { plugins { create("tests") { id = "tests"; implementationClass = "Tests" } } }
