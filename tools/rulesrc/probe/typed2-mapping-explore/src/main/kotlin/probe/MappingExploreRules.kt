package probe

import com.intellij.psi.PsiElement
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
import org.jetbrains.kotlin.analysis.api.resolution.KaFunctionCall
import org.jetbrains.kotlin.analysis.api.resolution.singleFunctionCallOrNull
import org.jetbrains.kotlin.analysis.api.resolution.successfulFunctionCallOrNull
import org.jetbrains.kotlin.analysis.api.resolution.symbol
import org.jetbrains.kotlin.analysis.api.signatures.KaVariableSignature
import org.jetbrains.kotlin.analysis.api.symbols.KaValueParameterSymbol
import org.jetbrains.kotlin.analysis.api.symbols.markers.KaNamedSymbol
import org.jetbrains.kotlin.psi.KtCallExpression
import org.jetbrains.kotlin.psi.KtFunctionType
import org.jetbrains.kotlin.psi.KtParameter
import org.jetbrains.kotlin.psi.KtQualifiedExpression
import org.jetbrains.kotlin.psi.psiUtil.collectDescendantsOfType

class MappingExploreProvider : RuleSetProvider {
    override val ruleSetId = RuleSetId("ProbeMappingExplore")

    override fun instance(): RuleSet =
        RuleSet(ruleSetId, listOf(::ProbeExploreFunctionCall, ::ProbeExploreCallElements, ::ProbeExploreMappingLifetime))
}

/** `ERR:<exception class>` marks a throw. */
private fun <T> caught(block: () -> T): String =
    runCatching { block().toString() }.getOrElse { "ERR:" + it.javaClass.simpleName }

private fun at(e: PsiElement?): String {
    if (e == null) return "nopsi"
    val file = e.containingFile ?: return "nofile"
    val text = file.text
    val offset = e.textRange.startOffset
    val line = text.substring(0, offset).count { it == '\n' } + 1
    val col = offset - text.lastIndexOf('\n', offset - 1)
    return "${file.name}:$line:$col"
}

private fun parametersOf(call: KtCallExpression): List<KtParameter> =
    call.containingKtFile.collectDescendantsOfType<KtParameter>().filter { it.parent?.parent !is KtFunctionType }

/**
 * Detekt only: `resolveToCall()` of every call expression, `singleFunctionCallOrNull()`,
 * `successfulFunctionCallOrNull()`, the function call's `symbol` (class, name, declaration), its
 * `valueParameters` (name, the parameters of the file whose `symbol` is `==`), `argumentMapping`
 * in iteration order (key class, text and position; signature `name`, its `symbol`'s name and
 * class, the parameters of the file whose `symbol` is `==`, whether it is one of the function
 * symbol's `valueParameters`), `argumentMapping == valueArgumentMapping`, and each value
 * argument's lookup by `getArgumentExpression()`.
 */
class ProbeExploreFunctionCall(config: Config) : Rule(config, "Explore a function call"), RequiresAnalysisApi {

    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val params = parametersOf(expression)
        val info = caught { analyze(expression) { expression.resolveToCall()?.javaClass?.simpleName } }
        val candidates = caught {
            analyze(expression) {
                (expression.resolveToCall() as? KaErrorCallInfo)?.candidateCalls?.joinToString("|") { it.javaClass.simpleName }
            }
        }
        val single = caught { analyze(expression) { expression.resolveToCall()?.singleFunctionCallOrNull()?.javaClass?.simpleName } }
        val successful = caught { analyze(expression) { expression.resolveToCall()?.successfulFunctionCallOrNull()?.javaClass?.simpleName } }
        val symbol = caught {
            analyze(expression) {
                val s = expression.resolveToCall()?.singleFunctionCallOrNull()?.symbol
                if (s == null) null else s.javaClass.simpleName + ":" + (s as? KaNamedSymbol)?.name?.asString() + "@" + at(s.psi)
            }
        }
        val valueParameters = caught {
            analyze(expression) {
                expression.resolveToCall()?.singleFunctionCallOrNull()?.symbol?.valueParameters?.joinToString("|") { p ->
                    p.name.asString() + "=" + params.filter { it.symbol == p }.joinToString(",") { "${it.name}@${at(it)}" }
                }
            }
        }
        val mapping = caught {
            analyze(expression) {
                val c = expression.resolveToCall()?.singleFunctionCallOrNull()
                val own = c?.symbol?.valueParameters.orEmpty()
                c?.argumentMapping?.entries?.joinToString("; ") { (k, v) ->
                    k.javaClass.simpleName + ":" + k.text + "@" + at(k) + "->" + v.name.asString() + "/" +
                        v.symbol.name.asString() + "/" + v.symbol.javaClass.simpleName + "/eq=" +
                        params.filter { it.symbol == v.symbol }.joinToString(",") { "${it.name}@${at(it)}" } +
                        "/own=" + own.any { it == v.symbol }
                }
            }
        }
        val same = caught {
            analyze(expression) {
                val c = expression.resolveToCall()?.singleFunctionCallOrNull()
                if (c == null) null else (c.argumentMapping == c.valueArgumentMapping)
            }
        }
        val lookups = caught {
            analyze(expression) {
                val c = expression.resolveToCall()?.singleFunctionCallOrNull()
                expression.valueArguments.joinToString("|") { a ->
                    val e = a.getArgumentExpression()
                    "${a.javaClass.simpleName}:${e?.text}=" + (if (e == null) "noexpr" else c?.argumentMapping?.get(e)?.name?.asString())
                }
            }
        }
        report(
            Finding(
                Entity.from(expression),
                "call ${expression.calleeExpression?.text} info=$info candidates=$candidates single=$single " +
                    "successful=$successful symbol=$symbol valueParameters=$valueParameters mapping=$mapping " +
                    "sameAsValueArgumentMapping=$same lookups=$lookups",
            ),
        )
    }
}

/**
 * Detekt only: `resolveToCall()` of the elements around a call: its callee, the qualified
 * expression it is the selector of, each value argument and argument list; whether their
 * `singleFunctionCallOrNull()` is the call's (the same `symbol`, `==`, and the same mapping), and,
 * for each argument expression that is itself a call, whether its function symbol is `==` to this
 * one and its mapped parameter symbols to this one's.
 */
class ProbeExploreCallElements(config: Config) : Rule(config, "Explore the elements around a call"), RequiresAnalysisApi {

    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        fun describe(e: org.jetbrains.kotlin.psi.KtElement?): String = caught {
            if (e == null) return@caught "none"
            analyze(expression) {
                val own = expression.resolveToCall()?.singleFunctionCallOrNull()
                val info = e.resolveToCall()
                val c = info?.singleFunctionCallOrNull()
                "${e.javaClass.simpleName}:${info?.javaClass?.simpleName}:${c?.javaClass?.simpleName}" +
                    (if (c != null && own != null) ":sameSymbol=${c.symbol == own.symbol}:sameMapping=${c.argumentMapping == own.argumentMapping}" else "")
            }
        }
        val qualified = (expression.parent as? KtQualifiedExpression)?.takeIf { it.selectorExpression == expression }
        val arguments = expression.valueArguments.joinToString("|") { describe(it) }
        val nested = caught {
            analyze(expression) {
                val own = expression.resolveToCall()?.singleFunctionCallOrNull() ?: return@analyze null
                expression.valueArguments.mapNotNull { it.getArgumentExpression() as? KtCallExpression }.joinToString("|") { inner ->
                    val c = inner.resolveToCall()?.singleFunctionCallOrNull()
                    if (c == null) "nocall" else {
                        val a = own.argumentMapping.values.map { it.symbol }
                        val b = c.argumentMapping.values.map { it.symbol }
                        "symbolEq=${c.symbol == own.symbol}:paramEq=${a == b}"
                    }
                }
            }
        }
        report(
            Finding(
                Entity.from(expression),
                "around ${expression.calleeExpression?.text} callee=${describe(expression.calleeExpression)} " +
                    "qualified=${describe(qualified)} arguments=$arguments list=${describe(expression.valueArgumentList)} nested=$nested",
            ),
        )
    }
}

/** Detekt only: a function call and a signature of its mapping used after their session ended. */
class ProbeExploreMappingLifetime(config: Config) : Rule(config, "Explore a function call after its session"),
    RequiresAnalysisApi {

    override fun visitCallExpression(expression: KtCallExpression) {
        super.visitCallExpression(expression)
        val kept: KaFunctionCall<*> = runCatching {
            analyze(expression) { expression.resolveToCall()?.singleFunctionCallOrNull() }
        }.getOrNull() ?: return
        val signature: KaVariableSignature<KaValueParameterSymbol>? = runCatching {
            analyze(expression) { expression.resolveToCall()?.singleFunctionCallOrNull()?.argumentMapping?.values?.firstOrNull() }
        }.getOrNull()
        val size = caught { kept.argumentMapping.size }
        val name = caught { signature?.name?.asString() }
        val symbolName = caught { signature?.symbol?.name?.asString() }
        val again = caught { analyze(expression) { kept.argumentMapping.size } }
        val equal = caught {
            analyze(expression) { expression.resolveToCall()?.singleFunctionCallOrNull()?.argumentMapping?.values?.firstOrNull()?.symbol == signature?.symbol }
        }
        report(Finding(Entity.from(expression), "kept ${expression.calleeExpression?.text} size=$size name=$name symbolName=$symbolName again=$again equal=$equal"))
    }
}
