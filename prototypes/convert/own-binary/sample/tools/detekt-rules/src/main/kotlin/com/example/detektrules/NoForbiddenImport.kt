package com.example.detektrules

import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.Rule
import dev.detekt.api.config
import org.jetbrains.kotlin.psi.KtImportDirective

class NoForbiddenImport(config: Config) : Rule(config, "This import is forbidden.") {
    private val forbidden: List<String> by config(listOf("android.util.Log"))

    override fun visitImportDirective(importDirective: KtImportDirective) {
        super.visitImportDirective(importDirective)
        val path = importDirective.importedFqName?.asString() ?: return
        if (forbidden.any { path == it || path.startsWith("$it.") }) {
            report(Finding(Entity.from(importDirective), "Do not import $path."))
        }
    }
}
