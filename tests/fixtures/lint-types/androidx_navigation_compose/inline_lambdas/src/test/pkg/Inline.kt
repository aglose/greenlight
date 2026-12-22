package test.pkg.inlines

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.RowScope
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable

object Dsl {
    operator fun invoke(content: @Composable () -> Unit) {}
    operator fun String.invoke(content: @Composable () -> Unit) {}
    inline operator fun get(content: () -> Unit) = content()
    infix fun slot(content: @Composable () -> Unit) {}
    inline infix fun plain(content: () -> Unit) = content()
}
class Dsl2 { inline operator fun invoke(content: () -> Unit) = content() }
inline fun generic(vararg x: () -> Unit) {}
inline fun <T> gen(x: T, y: () -> Unit) {}
inline fun nullable(x: (() -> Unit)?) {}
inline fun default(x: () -> Unit = {}, y: @Composable () -> Unit = {}) {}
inline fun recv(x: NavController.() -> Unit) {}
inline fun <reified T> reif(x: (T) -> Unit) {}
inline fun <T> T.ext(x: T.() -> Unit) {}
class C { inline fun member(x: () -> Unit) = x(); inline fun <T> T.memberExt(x: (T) -> Unit) = x(this) }
@Composable inline fun <T> compInline(x: @Composable () -> T): T = x()
@Composable inline fun compInlineCross(crossinline x: @Composable () -> Unit) { x() }
fun <T> over(x: () -> T) {}
@JvmName("over2") inline fun over(x: () -> Unit, y: Int = 1) {}
fun rows(content: @Composable RowScope.(NavBackStackEntry) -> Unit) {}
fun slotNullable(content: (@Composable () -> Unit)?) {}
fun slotDefault(a: Int = 1, content: @Composable () -> Unit = {}, b: () -> Unit = {}) {}

@Composable
fun NavGraphBuilder.Use(n: NavController, d2: Dsl2, c: C, t: Boolean) {
    Dsl { n.getBackStackEntry("1") }
    with(Dsl) { "route" { n.getBackStackEntry("2") } }
    Dsl[{ n.getBackStackEntry("3") }]
    Dsl slot { n.getBackStackEntry("4") }
    Dsl plain { n.getBackStackEntry("5") }
    Dsl.slot { n.getBackStackEntry("6") }
    Dsl.plain { n.getBackStackEntry("7") }
    d2 { n.getBackStackEntry("8") }
    generic({ n.getBackStackEntry("9") }, { n.getBackStackEntry("10") })
    gen({ n.getBackStackEntry("11") }) { n.getBackStackEntry("12") }
    with({ n.getBackStackEntry("13") }) { }
    nullable { n.getBackStackEntry("14") }
    default({ n.getBackStackEntry("15") }) { n.getBackStackEntry("16") }
    default(y = { n.getBackStackEntry("17") })
    n.run { recv { getBackStackEntry("18") } }
    reif<Int> { n.getBackStackEntry("19") }
    n.ext { getBackStackEntry("20") }
    c.member { n.getBackStackEntry("21") }
    with(c) { 1.memberExt { n.getBackStackEntry("22") } }
    compInline { n.getBackStackEntry("23") }
    compInlineCross { n.getBackStackEntry("24") }
    over { n.getBackStackEntry("25") }
    over({ n.getBackStackEntry("26") }, 1)
    rows { n.getBackStackEntry("27"); remember(it) { n.getBackStackEntry("28") } }
    slotNullable { n.getBackStackEntry("29") }
    slotNullable(if (t) { { n.getBackStackEntry("30") } } else null)
    slotNullable(null ?: { n.getBackStackEntry("31") })
    slotNullable({ n.getBackStackEntry("32") } as @Composable () -> Unit)
    slotDefault { n.getBackStackEntry("33") }
    slotDefault(content = { n.getBackStackEntry("34") }) { n.getBackStackEntry("35") }
    slotDefault(1, { n.getBackStackEntry("36") })
    slotDefault(b = { n.getBackStackEntry("37") })
    { n.getBackStackEntry("38") }.let { it }
    { n.getBackStackEntry("39") }.invoke()
    val x: @Composable () -> Unit = if (t) { { n.getBackStackEntry("40") } } else { { n.getBackStackEntry("41") } }
    val y: @Composable () -> Unit by lazy { { n.getBackStackEntry("42") } }
    val z: @Composable () -> Unit = (({ n.getBackStackEntry("43") }))
    val w = { -> n.getBackStackEntry("44") }
    kotlin.run { n.getBackStackEntry("45") }
    kotlin.io.println(n.getBackStackEntry("46"))
    listOf(1).forEach { for (i in 1..2) listOf(1).map { n.getBackStackEntry("47") } }
    listOf(1).sortedBy { n.getBackStackEntry("48").id }
    listOf(1).associateWith { n.getBackStackEntry("49") }.mapValues { n.getBackStackEntry("50") }
    listOf(1).joinToString { n.getBackStackEntry("51").id }
    lazy(LazyThreadSafetyMode.NONE) { n.getBackStackEntry("52") }
    "a".ifEmpty { n.getBackStackEntry("53").id }
    repeat(2) { n.getBackStackEntry("54") }
    val aa = "a".takeIf { n.getBackStackEntry("55").id == it } ?: "a".run { n.getBackStackEntry("56") }
    buildString { append(n.getBackStackEntry("57")) }
    Column { listOf(1).forEach { Text(n.getBackStackEntry("58").id) } }
    composable("a") { listOf(1).forEach { composable("b") { } } }
    n.let { it }.also { composable("c") { } }
    Runnable { n.getBackStackEntry("59") }
    Thread { n.getBackStackEntry("60") }
    kotlin.concurrent.thread { n.getBackStackEntry("61") }
    Comparator<Int> { a, b -> n.getBackStackEntry("62"); 1 }
    n.addOnDestinationChangedListener { c, d, a -> c.getBackStackEntry("63") }
    n.addOnDestinationChangedListener(NavController.OnDestinationChangedListener { c, d, a -> c.getBackStackEntry("64") })
}
