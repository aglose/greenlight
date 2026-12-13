package fc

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
import org.jetbrains.kotlin.analysis.api.resolution.successfulVariableAccessCall
import org.jetbrains.kotlin.analysis.api.resolution.symbol
import org.jetbrains.kotlin.psi.KtCallExpression
import org.jetbrains.kotlin.psi.KtNameReferenceExpression
import org.jetbrains.kotlin.psi.KtNamedFunction
import org.jetbrains.kotlin.psi.KtSimpleNameExpression
import org.jetbrains.kotlin.psi.KtValueArgument
import org.jetbrains.kotlin.psi.psiUtil.getStrictParentOfType

class ForwardRules : RuleSetProvider {
    override val ruleSetId = RuleSetId("ForwardRules")

    override fun instance(): RuleSet = RuleSet(ruleSetId, listOf(::ForwardCheck))
}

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
