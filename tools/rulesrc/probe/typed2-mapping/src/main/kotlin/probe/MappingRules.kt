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
import org.jetbrains.kotlin.analysis.api.resolution.singleFunctionCallOrNull
import org.jetbrains.kotlin.analysis.api.resolution.successfulFunctionCallOrNull
import org.jetbrains.kotlin.analysis.api.resolution.successfulVariableAccessCall
import org.jetbrains.kotlin.analysis.api.resolution.symbol
import org.jetbrains.kotlin.psi.KtCallExpression
import org.jetbrains.kotlin.psi.KtFunctionType
import org.jetbrains.kotlin.psi.KtNameReferenceExpression
import org.jetbrains.kotlin.psi.KtNamedFunction
import org.jetbrains.kotlin.psi.KtParameter
import org.jetbrains.kotlin.psi.KtSimpleNameExpression
import org.jetbrains.kotlin.psi.KtValueArgument
import org.jetbrains.kotlin.psi.psiUtil.collectDescendantsOfType
import org.jetbrains.kotlin.psi.psiUtil.getStrictParentOfType

class MappingProvider : RuleSetProvider {
    override val ruleSetId = RuleSetId("ProbeMapping")

    override fun instance(): RuleSet = RuleSet(
        ruleSetId,
        listOf(
            ::ForwardCheck,
            ::ProbeSingleFunctionCall,
            ::ProbeSuccessfulFunctionCall,
            ::ProbeMappingEntries,
            ::ProbeMappedParameter,
            ::ProbeSignatureNames,
            ::ProbeFunctionParameters,
            ::ProbeMappedIsCalleeParameter,
            ::ProbeCalleeCall,
        ),
    )
}

/**
 * Greenlight runs these too: no `try`, no `runCatching`. No rule takes the `symbol` of a
 * parameter of a function type (it throws).
 */

/**
 * Issue 183, part B: a name that reads a parameter of the enclosing function, passed as a call
 * argument: forwarded to the same-named parameter of the one function the call resolves to, or to
 * a parameter of another name (another overload).
 */
class ForwardCheck(config: Config) : Rule(config, "Forwarding check"), RequiresAnalysisApi {
    override fun visitSimpleNameExpression(expression: KtSimpleNameExpression) {
        super.visitSimpleNameExpression(expression)
        if (expression !is KtNameReferenceExpression) return
        val argument = expression.parent as? KtValueArgument ?: return
        val call = argument.getStrictParentOfType<KtCallExpression>() ?: return
        val function = expression.getStrictParentOfType<KtNamedFunction>() ?: return
        val target = analyze(expression) {
            val read = expression.resolveToCall()?.successfulVariableAccessCall()?.symbol ?: return@analyze null
            val parameter = function.valueParameters.firstOrNull { it.symbol == read } ?: return@analyze null
            val mapped = call.resolveToCall()?.singleFunctionCallOrNull()?.argumentMapping?.get(expression) ?: return@analyze null
            if (mapped.name.asString() == parameter.name) "the same-named parameter" else "parameter ${mapped.name.asString()}"
        }
        if (target != null) report(Finding(Entity.from(expression), "Forwards ${expression.getReferencedName()} to $target"))
    }
}

/** Whether a call's `singleFunctionCallOrNull()` is non-null. */
class ProbeSingleFunctionCall(config: Config) : Rule(config, "Probe singleFunctionCallOrNull()"), RequiresAnalysisApi {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val single = analyze(expression) { expression.resolveToCall()?.singleFunctionCallOrNull() != null }
        report(Finding(Entity.from(expression), "single function call: $single"))
    }
}

/** Whether a call's `successfulFunctionCallOrNull()` is non-null. */
class ProbeSuccessfulFunctionCall(config: Config) : Rule(config, "Probe successfulFunctionCallOrNull()"), RequiresAnalysisApi {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val successful = analyze(expression) { expression.resolveToCall()?.successfulFunctionCallOrNull() != null }
        report(Finding(Entity.from(expression), "successful function call: $successful"))
    }
}

/** A call's `argumentMapping`, in iteration order: each key's text and its signature's name. */
class ProbeMappingEntries(config: Config) : Rule(config, "Probe argumentMapping"), RequiresAnalysisApi {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val entries = analyze(expression) {
            expression.resolveToCall()?.singleFunctionCallOrNull()?.argumentMapping?.entries?.joinToString("; ") {
                "${it.key.text}=${it.value.name.asString()}"
            }
        }
        if (entries != null) report(Finding(Entity.from(expression), "mapping [$entries]"))
    }
}

/** Each argument expression's mapped parameter: the parameter of the file whose `symbol` is `==`. */
class ProbeMappedParameter(config: Config) : Rule(config, "Probe the parameter an argument is mapped to"),
    RequiresAnalysisApi {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val parameters = expression.containingKtFile.collectDescendantsOfType<KtParameter>()
            .filter { it.parent?.parent !is KtFunctionType }
        for (argument in expression.valueArguments) {
            val e = argument.getArgumentExpression() ?: continue
            val found = analyze(expression) {
                val call = expression.resolveToCall()?.singleFunctionCallOrNull() ?: return@analyze "no single function call"
                val signature = call.argumentMapping[e] ?: return@analyze "not mapped"
                val parameter = parameters.firstOrNull { it.symbol == signature.symbol }
                if (parameter == null) "no parameter of the file" else "the parameter at offset ${parameter.textOffset}"
            }
            report(Finding(Entity.from(e), "${e.text} is mapped to $found"))
        }
    }
}

/** Each argument expression's signature `name` and its `symbol`'s `name`. */
class ProbeSignatureNames(config: Config) : Rule(config, "Probe a mapped signature's names"), RequiresAnalysisApi {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        for (argument in expression.valueArguments) {
            val e = argument.getArgumentExpression() ?: continue
            val names = analyze(expression) {
                val signature = expression.resolveToCall()?.singleFunctionCallOrNull()?.argumentMapping?.get(e)
                if (signature == null) null else signature.name.asString() + "/" + signature.symbol.name.asString()
            }
            if (names != null) report(Finding(Entity.from(e), "${e.text} names $names"))
        }
    }
}

/** The names of the `valueParameters` of a call's function symbol. */
class ProbeFunctionParameters(config: Config) : Rule(config, "Probe a function symbol's parameters"), RequiresAnalysisApi {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val names = analyze(expression) {
            expression.resolveToCall()?.singleFunctionCallOrNull()?.symbol?.valueParameters?.joinToString(", ") { it.name.asString() }
        }
        if (names != null) report(Finding(Entity.from(expression), "parameters ($names)"))
    }
}

/** Whether each argument's mapped symbol is `==` to one of the function symbol's `valueParameters`. */
class ProbeMappedIsCalleeParameter(config: Config) : Rule(config, "Probe a mapped symbol among the callee's"),
    RequiresAnalysisApi {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        for (argument in expression.valueArguments) {
            val e = argument.getArgumentExpression() ?: continue
            val own = analyze(expression) {
                val call = expression.resolveToCall()?.singleFunctionCallOrNull() ?: return@analyze null
                val signature = call.argumentMapping[e] ?: return@analyze null
                call.symbol.valueParameters.any { it == signature.symbol }
            }
            if (own != null) report(Finding(Entity.from(e), "${e.text} is a parameter of the callee: $own"))
        }
    }
}

/** `resolveToCall()` of a call's callee name: whether it has a single function call, and its mapping's size. */
class ProbeCalleeCall(config: Config) : Rule(config, "Probe the callee's call"), RequiresAnalysisApi {
    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val callee = expression.calleeExpression as? KtNameReferenceExpression ?: return
        val size = analyze(callee) { callee.resolveToCall()?.singleFunctionCallOrNull()?.argumentMapping?.size }
        report(Finding(Entity.from(callee), "callee ${callee.getReferencedName()} mapping size $size"))
    }
}
