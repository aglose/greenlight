package ps

import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.RequiresAnalysisApi
import dev.detekt.api.Rule
import dev.detekt.api.RuleSet
import dev.detekt.api.RuleSetId
import dev.detekt.api.RuleSetProvider
import org.jetbrains.kotlin.analysis.api.analyze
import org.jetbrains.kotlin.psi.KtParameter

class ParameterRules : RuleSetProvider {
    override val ruleSetId = RuleSetId("ParameterRules")

    override fun instance(): RuleSet = RuleSet(ruleSetId, listOf(::ParameterCheck))
}

class ParameterCheck(config: Config) : Rule(config, "Parameter check"), RequiresAnalysisApi {
    override fun visitParameter(parameter: KtParameter) {
        super.visitParameter(parameter)
        val flagged = analyze(parameter) { parameter.symbol.name.asString() == "input" }
        if (flagged) report(Finding(Entity.atName(parameter), "Avoid input"))
    }
}
