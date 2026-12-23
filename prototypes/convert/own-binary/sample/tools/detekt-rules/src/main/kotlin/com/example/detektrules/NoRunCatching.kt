package com.example.detektrules

import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.Rule
import dev.detekt.api.RuleName
import org.jetbrains.kotlin.psi.KtCallExpression

/**
 * Reports `runCatching { }`, which swallows `CancellationException`. The rule's id is not its
 * class name: it is read from `ruleName`.
 */
class NoRunCatching(config: Config) : Rule(
    config,
    "Use a call that rethrows cancellation instead of runCatching.",
) {
    override val ruleName = RuleName("RunCatchingMisuse")

    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        if (expression.calleeExpression?.text == "runCatching") {
            report(Finding(Entity.from(expression), description))
        }
    }
}
