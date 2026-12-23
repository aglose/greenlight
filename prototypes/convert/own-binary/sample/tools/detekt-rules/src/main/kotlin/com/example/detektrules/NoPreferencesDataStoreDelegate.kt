package com.example.detektrules

import dev.detekt.api.Config
import dev.detekt.api.Entity
import dev.detekt.api.Finding
import dev.detekt.api.Rule
import org.jetbrains.kotlin.psi.KtCallExpression
import org.jetbrains.kotlin.psi.KtProperty

/** Reports `val x by preferencesDataStore(...)`, at the delegate expression. */
class NoPreferencesDataStoreDelegate(config: Config) : Rule(
    config,
    "Do not create a DataStore with the property delegate.",
) {
    override fun visitProperty(property: KtProperty) {
        super.visitProperty(property)
        val delegate = property.delegateExpression as? KtCallExpression ?: return
        if (delegate.calleeExpression?.text == "preferencesDataStore") {
            report(Finding(Entity.from(delegate), "${property.name} must not be created with preferencesDataStore."))
        }
    }
}
