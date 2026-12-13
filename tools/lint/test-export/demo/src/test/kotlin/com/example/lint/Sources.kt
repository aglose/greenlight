package com.example.lint

import com.android.tools.lint.checks.infrastructure.TestFiles.kotlin

/** Material's two composables, as the cases of the suite call them. */
val material = kotlin(
    "src/androidx/compose/material3/Material.kt",
    """
    package androidx.compose.material3

    fun Button(onClick: () -> Unit, content: () -> Unit) {}
    fun Text(text: String) {}
    """
).indented()
