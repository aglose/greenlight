package com.example.detektrules

import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.Rule
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression

/** Reports `Thread.sleep(...)`. Runs on the whole qualified expression. */
class NoBlockingSleep(config: Config) : Rule(config, "Thread.sleep blocks the thread.") {
    override fun visitDotQualifiedExpression(expression: KtDotQualifiedExpression) {
        super.visitDotQualifiedExpression(expression)
        val receiver = expression.receiverExpression.text
        val selector = expression.selectorExpression?.text.orEmpty()
        if (receiver == "Thread" && selector.startsWith("sleep(")) {
            report(Finding(Entity.from(expression), description))
        }
    }
}
