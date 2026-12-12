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
import org.jetbrains.kotlin.analysis.api.symbols.markers.KaNamedSymbol
import org.jetbrains.kotlin.analysis.api.symbols.KaSymbol
import org.jetbrains.kotlin.idea.references.mainReference
import org.jetbrains.kotlin.psi.KtElement
import org.jetbrains.kotlin.psi.KtFunctionType
import org.jetbrains.kotlin.psi.KtParameter
import org.jetbrains.kotlin.psi.KtSimpleNameExpression
import org.jetbrains.kotlin.psi.psiUtil.collectDescendantsOfType

class SymbolExploreProvider : RuleSetProvider {
    override val ruleSetId = RuleSetId("ProbeSymbolExplore")

    override fun instance(): RuleSet = RuleSet(
        ruleSetId,
        listOf(::ProbeExploreParameterSymbol, ::ProbeExploreReference, ::ProbeExploreSymbolLifetime),
    )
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
 * Detekt only: `KtParameter.symbol` for every parameter: the symbol's class, its name, and
 * whether a second `symbol` of the same parameter (in another session) is `==` to it.
 */
class ProbeExploreParameterSymbol(config: Config) : Rule(config, "Explore KtParameter.symbol"),
    RequiresAnalysisApi {

    override fun visitParameter(parameter: KtParameter) {
        super.visitParameter(parameter)
        val cls = caught { analyze(parameter) { parameter.symbol.javaClass.simpleName } }
        val name = caught { analyze(parameter) { parameter.symbol.name.asString() } }
        val same = caught { analyze(parameter) { parameter.symbol == parameter.symbol } }
        val named = caught { analyze(parameter) { (parameter.symbol as KaSymbol as? KaNamedSymbol)?.name?.asString() } }
        val psi = caught { analyze(parameter) { parameter.symbol.psi === parameter } }
        report(
            Finding(
                Entity.from(parameter),
                "param ${parameter.name ?: "<none>"} owner=${owner(parameter)} symbol=$cls name=$name " +
                    "same=$same named=$named psiIsParameter=$psi",
            ),
        )
    }
}

/**
 * Detekt only: `mainReference.resolveToSymbol()` on every simple name expression: the reference's
 * class, the symbol's class (or null), its name, where its declaration is, and which parameters
 * of the file have a `symbol` `==` to it.
 */
class ProbeExploreReference(config: Config) : Rule(config, "Explore mainReference.resolveToSymbol()"),
    RequiresAnalysisApi {

    override fun visitSimpleNameExpression(expression: KtSimpleNameExpression) {
        super.visitSimpleNameExpression(expression)
        val reference = caught { expression.mainReference.javaClass.simpleName }
        val symbol = caught { analyze(expression) { expression.mainReference.resolveToSymbol()?.javaClass?.simpleName } }
        val name = caught {
            analyze(expression) { (expression.mainReference.resolveToSymbol() as? KaNamedSymbol)?.name?.asString() }
        }
        val target = caught {
            analyze(expression) {
                val psi = expression.mainReference.resolveToSymbol()?.psi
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
                val s = expression.mainReference.resolveToSymbol()
                expression.containingKtFile.collectDescendantsOfType<KtParameter>()
                    .filter { it.parent?.parent !is KtFunctionType && s != null && it.symbol == s }
                    .joinToString("|") { "${it.name}@${at(it)}" }
            }
        }
        report(
            Finding(
                Entity.from(expression),
                "ref ${expression.getReferencedName()} class=${expression.javaClass.simpleName} owner=${owner(expression)} " +
                    "reference=$reference symbol=$symbol name=$name target=$target equalParams=$equal",
            ),
        )
    }
}

/** Detekt only: a parameter's symbol used after its session ended, and compared across sessions. */
class ProbeExploreSymbolLifetime(config: Config) : Rule(config, "Explore a symbol after its session"),
    RequiresAnalysisApi {

    override fun visitParameter(parameter: KtParameter) {
        super.visitParameter(parameter)
        if (parameter.name == null) return
        val kept = runCatching { analyze(parameter) { parameter.symbol } }.getOrNull() ?: return
        val name = caught { kept.name.asString() }
        val equal = caught { analyze(parameter) { parameter.symbol == kept } }
        val text = caught { kept.toString().isNotEmpty() }
        val hash = caught { kept.hashCode() == kept.hashCode() }
        report(Finding(Entity.from(parameter), "kept ${parameter.name} name=$name equal=$equal toString=$text hash=$hash"))
    }
}
