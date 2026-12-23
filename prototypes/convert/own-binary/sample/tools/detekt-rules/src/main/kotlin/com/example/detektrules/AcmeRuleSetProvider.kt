package com.example.detektrules

import dev.detekt.api.RuleSet
import dev.detekt.api.RuleSetId
import dev.detekt.api.RuleSetProvider

class AcmeRuleSetProvider : RuleSetProvider {
    override val ruleSetId = RuleSetId("AcmeRules")

    override fun instance(): RuleSet = RuleSet(
        ruleSetId,
        listOf(
            ::NoRunCatching,
            ::NoPreferencesDataStoreDelegate,
            ::NoBlockingSleep,
            ::NoForbiddenImport,
            ::NoTestPrefixFunction,
            ::RouteFormat,
            ::ExposedMutableState,
        ),
    )
}
