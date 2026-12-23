package com.example.detektrules

import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.Rule
import dev.detekt.api.config
import dev.detekt.api.valueOrDefault
import org.jetbrains.kotlin.psi.KtNamedFunction

/** Reports functions whose name starts with a prefix, at the function's name. */
class NoTestPrefixFunction(config: Config) : Rule(config, "Do not prefix functions.") {
    private val prefix: String by config("test")
    private val maxLength: Int by config(40)
    private val skip: String = config.valueOrDefault("skipPrefix", "zzz")

    override fun visitNamedFunction(function: KtNamedFunction) {
        super.visitNamedFunction(function)
        val name = function.name ?: return
        if (name.startsWith(prefix) && name.length <= maxLength && !name.startsWith(skip)) {
            report(Finding(Entity.atName(function), "Function $name starts with $prefix."))
        }
    }
}
