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
import org.jetbrains.kotlin.analysis.api.resolution.KaErrorCallInfo
import org.jetbrains.kotlin.analysis.api.resolution.KaSuccessCallInfo
import org.jetbrains.kotlin.analysis.api.resolution.successfulFunctionCallOrNull
import org.jetbrains.kotlin.analysis.api.resolution.successfulVariableAccessCall
import org.jetbrains.kotlin.analysis.api.resolution.symbol
import org.jetbrains.kotlin.idea.references.mainReference
import org.jetbrains.kotlin.psi.KtElement
import org.jetbrains.kotlin.psi.KtFunctionType
import org.jetbrains.kotlin.psi.KtParameter
import org.jetbrains.kotlin.psi.KtSimpleNameExpression
import org.jetbrains.kotlin.psi.psiUtil.collectDescendantsOfType

class CallExploreProvider : RuleSetProvider {
    override val ruleSetId = RuleSetId("ProbeCallExplore")

    override fun instance(): RuleSet = RuleSet(ruleSetId, listOf(::ProbeExploreCall, ::ProbeExploreCallLifetime))
}

/** `ERR:<exception class>` marks a throw. */
private fun <T> caught(block: () -> T): String =
    runCatching { block().toString() }.getOrElse { "ERR:" + it.javaClass.simpleName }

private fun at(e: KtElement): String {
    val text = e.containingKtFile.text
    val offset = e.textRange.startOffset
    val line = text.substring(0, offset).count { it == '\n' } + 1
    val col = offset - text.lastIndexOf('\n', offset - 1)
    return "${e.containingKtFile.name}:$line:$col"
}

private fun owner(e: KtElement): String = caught {
    e.parent.javaClass.simpleName + ">" + e.parent.parent.javaClass.simpleName
}

/**
 * Detekt only: `resolveToCall()` on every simple name expression: the call info's class (or null),
 * the successful call's class, the candidates of an error, `successfulVariableAccessCall()` and its
 * kind, its `symbol` (class, name, declaration), which parameters of the file have a `symbol`
 * `==` to it, whether it is `==` to `mainReference.resolveToSymbol()`, and
 * `successfulFunctionCallOrNull()`'s symbol.
 */
class ProbeExploreCall(config: Config) : Rule(config, "Explore resolveToCall()"), RequiresAnalysisApi {

    override fun visitSimpleNameExpression(expression: KtSimpleNameExpression) {
        super.visitSimpleNameExpression(expression)
        val info = caught { analyze(expression) { expression.resolveToCall()?.javaClass?.simpleName } }
        val call = caught {
            analyze(expression) { (expression.resolveToCall() as? KaSuccessCallInfo)?.call?.javaClass?.simpleName }
        }
        val candidates = caught {
            analyze(expression) {
                (expression.resolveToCall() as? KaErrorCallInfo)?.candidateCalls?.joinToString("|") { it.javaClass.simpleName }
            }
        }
        val access = caught {
            analyze(expression) {
                expression.resolveToCall()?.successfulVariableAccessCall()?.let { it.javaClass.simpleName + "/" + it.kind.javaClass.simpleName }
            }
        }
        val symbol = caught {
            analyze(expression) { expression.resolveToCall()?.successfulVariableAccessCall()?.symbol?.javaClass?.simpleName }
        }
        val name = caught {
            analyze(expression) { expression.resolveToCall()?.successfulVariableAccessCall()?.symbol?.name?.asString() }
        }
        val target = caught {
            analyze(expression) {
                val psi = expression.resolveToCall()?.successfulVariableAccessCall()?.symbol?.psi
                when {
                    psi == null -> null
                    psi.containingFile != expression.containingFile -> "other:" + psi.javaClass.simpleName
                    psi is KtElement -> psi.javaClass.simpleName + "@" + at(psi)
                    else -> psi.javaClass.simpleName
                }
            }
        }
        val equal = caught {
            analyze(expression) {
                val s = expression.resolveToCall()?.successfulVariableAccessCall()?.symbol
                expression.containingKtFile.collectDescendantsOfType<KtParameter>()
                    .filter { it.parent?.parent !is KtFunctionType && s != null && it.symbol == s }
                    .joinToString("|") { "${it.name}@${at(it)}" }
            }
        }
        val sameAsReference = caught {
            analyze(expression) {
                val s = expression.resolveToCall()?.successfulVariableAccessCall()?.symbol
                val r = expression.mainReference.resolveToSymbol()
                if (s == null) "noAccess" else (s == r).toString()
            }
        }
        val function = caught {
            analyze(expression) { expression.resolveToCall()?.successfulFunctionCallOrNull()?.symbol?.javaClass?.simpleName }
        }
        report(
            Finding(
                Entity.from(expression),
                "call ${expression.getReferencedName()} class=${expression.javaClass.simpleName} owner=${owner(expression)} " +
                    "info=$info call=$call candidates=$candidates access=$access symbol=$symbol name=$name " +
                    "target=$target equalParams=$equal sameAsReference=$sameAsReference function=$function",
            ),
        )
    }
}

/** Detekt only: the call info and the symbol of a parameter read used after their session ended. */
class ProbeExploreCallLifetime(config: Config) : Rule(config, "Explore a call info after its session"),
    RequiresAnalysisApi {

    override fun visitSimpleNameExpression(expression: KtSimpleNameExpression) {
        super.visitSimpleNameExpression(expression)
        val kept = runCatching {
            analyze(expression) { expression.resolveToCall()?.successfulVariableAccessCall()?.symbol }
        }.getOrNull() ?: return
        val info = runCatching { analyze(expression) { expression.resolveToCall() } }.getOrNull() ?: return
        val name = caught { kept.name.asString() }
        val again = caught { analyze(expression) { info.successfulVariableAccessCall()?.symbol?.name?.asString() } }
        val equal = caught { analyze(expression) { expression.resolveToCall()?.successfulVariableAccessCall()?.symbol == kept } }
        report(Finding(Entity.from(expression), "kept ${expression.getReferencedName()} name=$name infoAgain=$again equal=$equal"))
    }
}
