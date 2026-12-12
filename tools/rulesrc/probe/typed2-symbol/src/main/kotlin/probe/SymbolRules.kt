package probe

import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.RequiresAnalysisApi
import dev.detekt.api.Rule
import dev.detekt.api.RuleSet
import dev.detekt.api.RuleSetId
import dev.detekt.api.RuleSetProvider
import org.jetbrains.kotlin.analysis.api.analyze
import org.jetbrains.kotlin.idea.references.mainReference
import org.jetbrains.kotlin.psi.KtCallExpression
import org.jetbrains.kotlin.psi.KtNameReferenceExpression
import org.jetbrains.kotlin.psi.KtNamedFunction
import org.jetbrains.kotlin.psi.KtParameter
import org.jetbrains.kotlin.psi.psiUtil.collectDescendantsOfType
import org.jetbrains.kotlin.psi.psiUtil.getStrictParentOfType

class SymbolProvider : RuleSetProvider {
    override val ruleSetId = RuleSetId("ProbeSymbol")

    override fun instance(): RuleSet = RuleSet(
        ruleSetId,
        listOf(
            ::ParameterCheck,
            ::ProbeParameterName,
            ::ProbeArgumentIsParameter,
            ::ProbeArgumentOwner,
            ::ProbeArgumentDeclaration,
        ),
    )
}

/**
 * Greenlight runs these too: no `try`, no `runCatching`. `typed-symbol-src/` has no parameter of
 * a function type, whose `symbol` throws (the explorer, `typed2-symbol-explore`).
 */

/** Issue 172, verbatim. */
class ParameterCheck(config: Config) : Rule(config, "Parameter check"), RequiresAnalysisApi {
    override fun visitParameter(parameter: KtParameter) {
        super.visitParameter(parameter)
        val flagged = analyze(parameter) { parameter.symbol.name.asString() == "input" }
        if (flagged) report(Finding(Entity.atName(parameter), "Avoid input"))
    }
}

/** Every parameter's symbol's name. */
class ProbeParameterName(config: Config) : Rule(config, "Probe a parameter's symbol name"), RequiresAnalysisApi {
    override fun visitParameter(parameter: KtParameter) {
        super.visitParameter(parameter)
        val name = analyze(parameter) { parameter.symbol.name.asString() }
        report(Finding(Entity.from(parameter), "parameter symbol $name"))
    }
}

/** A call argument that names a parameter of the nearest enclosing function. */
class ProbeArgumentIsParameter(config: Config) : Rule(config, "Probe an argument naming a parameter"),
    RequiresAnalysisApi {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val function = expression.getStrictParentOfType<KtNamedFunction>() ?: return
        for (argument in expression.valueArguments) {
            val reference = argument.getArgumentExpression() as? KtNameReferenceExpression ?: continue
            val matched = analyze(reference) {
                val target = reference.mainReference.resolveToSymbol() ?: return@analyze false
                function.valueParameters.any { it.symbol == target }
            }
            if (matched) {
                report(Finding(Entity.from(reference), "argument ${reference.getReferencedName()} is a parameter of ${function.name}"))
            }
        }
    }
}

/** Which enclosing function, nearest first, declares the parameter a call argument names. */
class ProbeArgumentOwner(config: Config) : Rule(config, "Probe the function whose parameter an argument names"),
    RequiresAnalysisApi {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        for (argument in expression.valueArguments) {
            val reference = argument.getArgumentExpression() as? KtNameReferenceExpression ?: continue
            var function: KtNamedFunction? = reference.getStrictParentOfType<KtNamedFunction>()
            var depth = 0
            while (function != null) {
                val owner = function
                val hit = analyze(reference) {
                    val target = reference.mainReference.resolveToSymbol()
                    target != null && owner.valueParameters.any { it.symbol == target }
                }
                if (hit) {
                    report(Finding(Entity.from(reference), "argument ${reference.getReferencedName()} is a parameter of ${owner.name} (depth $depth)"))
                }
                depth++
                function = owner.getStrictParentOfType<KtNamedFunction>()
            }
        }
    }
}

/** The parameter of the file, of any kind, whose symbol a call argument resolves to. */
class ProbeArgumentDeclaration(config: Config) : Rule(config, "Probe the parameter an argument resolves to"),
    RequiresAnalysisApi {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val parameters = expression.containingKtFile.collectDescendantsOfType<KtParameter>()
        for (argument in expression.valueArguments) {
            val reference = argument.getArgumentExpression() as? KtNameReferenceExpression ?: continue
            val parameter = analyze(reference) {
                val target = reference.mainReference.resolveToSymbol()
                if (target == null) null else parameters.firstOrNull { it.symbol == target }
            }
            val found = if (parameter == null) "no parameter" else "the parameter at offset ${parameter.textOffset}"
            report(Finding(Entity.from(reference), "argument ${reference.getReferencedName()} resolves to $found"))
        }
    }
}
