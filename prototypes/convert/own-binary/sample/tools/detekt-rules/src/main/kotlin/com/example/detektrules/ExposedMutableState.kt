package com.example.detektrules

import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.RequiresAnalysisApi
import dev.detekt.api.Rule
import org.jetbrains.kotlin.analysis.api.analyze
import org.jetbrains.kotlin.psi.KtProperty
import org.jetbrains.kotlin.psi.psiUtil.isPrivate

/** Reports a public property whose inferred type is a mutable holder. */
class ExposedMutableState(config: Config) :
    Rule(config, "Expose the read-only type."),
    RequiresAnalysisApi {
    override fun visitProperty(property: KtProperty) {
        super.visitProperty(property)
        val initializer = property.initializer ?: return
        if (property.isPrivate() || !property.isMember) return
        val exposed = analyze(property) {
            initializer.expressionType?.toString().orEmpty().contains("/Mutable")
        }
        if (exposed) report(Finding(Entity.atName(property), "${property.name} exposes a mutable type."))
    }
}
