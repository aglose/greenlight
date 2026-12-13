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
import org.jetbrains.kotlin.analysis.api.resolution.successfulVariableAccessCall
import org.jetbrains.kotlin.analysis.api.resolution.symbol
import org.jetbrains.kotlin.idea.references.mainReference
import org.jetbrains.kotlin.psi.KtNameReferenceExpression
import org.jetbrains.kotlin.psi.KtNamedFunction
import org.jetbrains.kotlin.psi.KtParameter
import org.jetbrains.kotlin.psi.KtSimpleNameExpression
import org.jetbrains.kotlin.psi.psiUtil.collectDescendantsOfType
import org.jetbrains.kotlin.psi.psiUtil.getStrictParentOfType

class CallProvider : RuleSetProvider {
    override val ruleSetId = RuleSetId("ProbeCall")

    override fun instance(): RuleSet = RuleSet(
        ruleSetId,
        listOf(
            ::ParameterCheck,
            ::ProbeAccessName,
            ::ProbeAccessIsParameter,
            ::ProbeAccessDeclaration,
            ::ProbeAccessSameAsReference,
            ::ProbeNoCallInfo,
        ),
    )
}

/**
 * Greenlight runs these too: no `try`, no `runCatching`. The sources have no parameter of a
 * function type, whose `symbol` throws, outside `typed-call-src/` (where `ProbeAccessDeclaration`
 * skips them).
 */

/** Issue 183, verbatim. */
class ParameterCheck(config: Config) : Rule(config, "Read check"), RequiresAnalysisApi {
    override fun visitSimpleNameExpression(expression: org.jetbrains.kotlin.psi.KtSimpleNameExpression) {
        super.visitSimpleNameExpression(expression)
        if (expression !is KtNameReferenceExpression) return
        val hit = analyze(expression) {
            expression.resolveToCall()?.successfulVariableAccessCall()?.symbol?.name?.asString() == "input"
        }
        if (hit) report(Finding(Entity.from(expression), "Read of input"))
    }
}

/** Every name's variable access: the symbol's name, or that there is none. */
class ProbeAccessName(config: Config) : Rule(config, "Probe a name's variable access"), RequiresAnalysisApi {
    override fun visitSimpleNameExpression(expression: KtSimpleNameExpression) {
        super.visitSimpleNameExpression(expression)
        if (expression !is KtNameReferenceExpression) return
        val name = analyze(expression) {
            expression.resolveToCall()?.successfulVariableAccessCall()?.symbol?.name?.asString()
        }
        report(Finding(Entity.from(expression), if (name == null) "no variable access" else "reads $name"))
    }
}

/** A name that reads a parameter of the nearest enclosing named function. */
class ProbeAccessIsParameter(config: Config) : Rule(config, "Probe a read of a parameter"), RequiresAnalysisApi {
    override fun visitSimpleNameExpression(expression: KtSimpleNameExpression) {
        super.visitSimpleNameExpression(expression)
        if (expression !is KtNameReferenceExpression) return
        val function = expression.getStrictParentOfType<KtNamedFunction>() ?: return
        val hit = analyze(expression) {
            val read = expression.resolveToCall()?.successfulVariableAccessCall() ?: return@analyze false
            function.valueParameters.any { it.symbol == read.symbol }
        }
        if (hit) report(Finding(Entity.from(expression), "reads a parameter of ${function.name}"))
    }
}

/** The parameter of the file whose symbol a name's variable access is, by offset. */
class ProbeAccessDeclaration(config: Config) : Rule(config, "Probe the parameter a name reads"), RequiresAnalysisApi {
    override fun visitSimpleNameExpression(expression: KtSimpleNameExpression) {
        super.visitSimpleNameExpression(expression)
        if (expression !is KtNameReferenceExpression) return
        val parameters = expression.containingKtFile.collectDescendantsOfType<KtParameter>()
            .filter { it.parent?.parent !is org.jetbrains.kotlin.psi.KtFunctionType }
        val parameter = analyze(expression) {
            val symbol = expression.resolveToCall()?.successfulVariableAccessCall()?.symbol
            if (symbol == null) null else parameters.firstOrNull { it.symbol == symbol }
        }
        val found = if (parameter == null) "no parameter" else "the parameter at offset ${parameter.textOffset}"
        report(Finding(Entity.from(expression), "${expression.getReferencedName()} reads $found"))
    }
}

/** Whether a name's variable access symbol is `==` to its `mainReference.resolveToSymbol()`. */
class ProbeAccessSameAsReference(config: Config) : Rule(config, "Probe the access symbol against the reference"),
    RequiresAnalysisApi {
    override fun visitSimpleNameExpression(expression: KtSimpleNameExpression) {
        super.visitSimpleNameExpression(expression)
        if (expression !is KtNameReferenceExpression) return
        val same = analyze(expression) {
            val symbol = expression.resolveToCall()?.successfulVariableAccessCall()?.symbol ?: return@analyze null
            symbol == expression.mainReference.resolveToSymbol()
        }
        if (same != null) report(Finding(Entity.from(expression), "access symbol same as reference: $same"))
    }
}

/** A name with no call info at all. */
class ProbeNoCallInfo(config: Config) : Rule(config, "Probe a name with no call info"), RequiresAnalysisApi {
    override fun visitSimpleNameExpression(expression: KtSimpleNameExpression) {
        super.visitSimpleNameExpression(expression)
        if (expression !is KtNameReferenceExpression) return
        val none = analyze(expression) { expression.resolveToCall() == null }
        if (none) report(Finding(Entity.from(expression), "no call info"))
    }
}
