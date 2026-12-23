package com.example.detektrules

import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.Rule
import org.jetbrains.kotlin.psi.KtStringTemplateExpression

/** Reports `route:` strings whose argument name is not lower case. */
class RouteFormat(config: Config) : Rule(config, "Route arguments are lower case.") {
    override fun visitStringTemplateExpression(expression: KtStringTemplateExpression) {
        super.visitStringTemplateExpression(expression)
        val match = Regex("route:([a-z]+)/([A-Za-z]+)").find(expression.text) ?: return
        val argument = match.groupValues[2]
        if (argument != argument.lowercase()) {
            report(Finding(Entity.from(expression), "Route argument $argument must be lower case."))
        }
    }
}
