package com.acme.build

import com.android.build.api.dsl.LibraryExtension
import org.gradle.api.JavaVersion
import org.gradle.api.Project

fun Project.conventions() {
    extensions.configure(LibraryExtension::class.java) {
        compileOptions.sourceCompatibility = JavaVersion.VERSION_1_7
    }
}
