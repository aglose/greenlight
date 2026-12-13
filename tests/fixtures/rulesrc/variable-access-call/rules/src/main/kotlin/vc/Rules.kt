package vc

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
import org.jetbrains.kotlin.psi.KtNameReferenceExpression

class ReadRules : RuleSetProvider {
    override val ruleSetId = RuleSetId("ReadRules")

    override fun instance(): RuleSet = RuleSet(ruleSetId, listOf(::ParameterCheck))
}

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
