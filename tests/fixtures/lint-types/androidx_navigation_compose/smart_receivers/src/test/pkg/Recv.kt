package test.pkg.recv

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavHostController
import androidx.navigation.NavigatorProvider
import androidx.navigation.compose.composable
import androidx.navigation.compose.navigation

class Sub(p: NavigatorProvider) : NavGraphBuilder(p, "a", "b") {
    fun composable(route: String, content: @Composable () -> Unit) {}
    fun navigation(startDestination: String, route: String, builder: NavGraphBuilder.() -> Unit) {}
    fun <T> remember(calculation: () -> T): T = calculation()
    fun <T> run(calculation: () -> T): T = calculation()
}
interface CharNav { fun getBackStackEntry(route: String, x: Int = 1): NavBackStackEntry }
class My(c: android.content.Context) : NavHostController(c) { fun getBackStackEntry(route: Char): NavBackStackEntry = TODO(); fun getBackStackEntry(route: List<String>): NavBackStackEntry = TODO() }

class Holder(val g: NavGraphBuilder, val n: NavController, val any: Any, var vg: NavGraphBuilder, val h: Holder?)

@Composable
fun Chain(x: Holder, y: Holder?, l: List<String>) {
    if (x.g is Sub) x.g.composable("1") { }
    if (x.g is Sub) x.g.navigation("a", "2") { }
    if (y?.g is Sub) y.g.navigation("a", "3") { }
    if (x.vg is Sub) x.vg.navigation("a", "4") { }
    if (x.n is My) x.n.getBackStackEntry('5')
    if (x.n is My) x.n.getBackStackEntry(l)
    if (x.any is NavController) x.any.getBackStackEntry("6")
    if (x.any is CharNav) x.any.getBackStackEntry("7")
    if (x.n is CharNav) x.n.getBackStackEntry("8")
    if (x.n is CharNav) x.n.getBackStackEntry("8", 1)
    with(x) { if (g is Sub) g.navigation("a", "9") { } }
    with(x) { if (g is Sub) with(g) { navigation("a", "10") { } } }
    with(x) { if (n is My) n.getBackStackEntry('b') }
    val g = x.g as Sub
    x.g.navigation("a", "11") { }
    g.navigation("a", "12") { }
    val gg = x.vg as? Sub ?: return
    x.vg.navigation("a", "13") { }
    gg.navigation("a", "14") { }
}

@Composable
fun NavGraphBuilder.This1() { this as Sub; navigation("a", "1") { }; this.navigation("a", "2") { }; composable("3") { } }
@Composable
fun NavGraphBuilder.This2() { require(this is Sub); navigation("a", "1") { }; composable("2") { } }
@Composable
fun NavGraphBuilder.This3() { if (this@This3 !is Sub) return; navigation("a", "1") { }; composable("2") { } }
@Composable
fun NavGraphBuilder.This4() { val s = this as? Sub ?: return; navigation("a", "1") { }; composable("2") { } }
@Composable
fun NavGraphBuilder.This5() { val s = this; if (s is Sub) { navigation("a", "1") { }; composable("2") { } } }
@Composable
fun NavGraphBuilder.This6() { when (this) { is Sub -> { navigation("a", "1") { }; composable("2") { } }; else -> { navigation("a", "3") { }; composable("4") { } } } }
@Composable
fun NavGraphBuilder.This7() { (this as Sub).toString(); navigation("a", "1") { }; composable("2") { } }
@Composable
fun NavGraphBuilder.This8(n: NavController) { if (this is Sub) { remember { n.getBackStackEntry("1") }; run { n.getBackStackEntry("2") } } }
@Composable
fun NavGraphBuilder.This9(n: NavController) { if (this !is Sub) return; val r = remember { n.getBackStackEntry("1") }; run { n.getBackStackEntry("2") } }
@Composable
fun NavGraphBuilder.This10(o: Any) { if (this === o && o is Sub) { navigation("a", "1") { } } }
@Composable
fun NavGraphBuilder.This11(o: Sub) { if (this === o) { navigation("a", "1") { } } }
@Composable
fun NavGraphBuilder.This12(o: Sub) { if (this == o) { navigation("a", "1") { } } }
@Composable
fun NavGraphBuilder.This13(o: Sub) { apply { if (this is Sub) navigation("a", "1") { } } }
@Composable
fun NavGraphBuilder.This14(o: Sub) { with(this) { if (this is Sub) navigation("a", "1") { } } }
@Composable
fun NavGraphBuilder.This15(o: Any) { with(o as Sub) { navigation("a", "1") { } } }
@Composable
fun NavGraphBuilder.This16(o: Any) { with(o) { this as Sub; navigation("a", "1") { }; composable("2") { } } }
@Composable
fun NavGraphBuilder.This17(o: Any) { with(o) { if (this is Sub) { navigation("a", "1") { }; composable("2") { } } } }
@Composable
fun NavGraphBuilder.This18(o: Any?) { o?.run { if (this is Sub) { navigation("a", "1") { }; composable("2") { } } } }
@Composable
fun NavGraphBuilder.This19(o: Any?) { with(o as? Sub) { navigation("a", "1") { }; this?.navigation("a", "2") { } } }
@Composable
fun NavController.This20(o: Any?) { if (this is My) { getBackStackEntry('a'); getBackStackEntry(listOf("b")); getBackStackEntry("c") } }
@Composable
fun NavController.This21(o: Any?) { if (this is CharNav) { getBackStackEntry("a"); getBackStackEntry("b", 1) } }
@Composable
fun Any.This22(o: Any?) { if (this is NavController) { getBackStackEntry("a"); this.getBackStackEntry("b") } }
@Composable
fun NavController.This23(o: Any) { with(o) { if (this is CharNav) { getBackStackEntry("a"); this@This23.getBackStackEntry("b") } } }
@Composable
fun NavController.This24(o: Any) { with(o) { if (this is My) { getBackStackEntry('a'); this@This24.getBackStackEntry("b") } } }

@Composable
fun Vars(o: NavGraphBuilder, s: Sub, l: List<NavGraphBuilder>, c: Boolean) {
    var x: NavGraphBuilder = o
    x.navigation("a", "1") { }
    x = s
    x.navigation("a", "2") { }
    val y: NavGraphBuilder = s
    y.navigation("a", "3") { }
    y.composable("4") { }
    with(y) { navigation("a", "5") { } }
    y.run { navigation("a", "6") { } }
    y.apply { navigation("a", "7") { } }
    y.let { it.navigation("a", "8") { } }
    val z = if (c) s else o
    z.navigation("a", "9") { }
    val w = if (c) s else return
    w.navigation("a", "10") { }
    l.filterIsInstance<Sub>().forEach { it.navigation("a", "11") { } }
    l.forEach { if (it is Sub) it.navigation("a", "12") { } }
    for (i in l) if (i is Sub) i.navigation("a", "13") { }
    if (l[0] is Sub) l[0].navigation("a", "14") { }
    (o as? Sub)?.navigation("a", "15") { }
    (o as? Sub ?: o).navigation("a", "16") { }
    o.takeIf { it is Sub }?.navigation("a", "17") { }
    val i = o is Sub
    if (i) o.navigation("a", "18") { }
    if ((o is Sub) == true) o.navigation("a", "19") { }
    when (o is Sub) { true -> o.navigation("a", "20") { }; else -> {} }
    if ((o is Sub).not()) return
    o.navigation("a", "21") { }
}

class Fields(val g: NavGraphBuilder, val h: Fields?, private val s: NavGraphBuilder = g) {
    @Composable fun A() { if (g is Sub) { g.navigation("a", "1") { }; this.g.navigation("a", "2") { } } }
    @Composable fun B() { if (this.g is Sub) { g.navigation("a", "3") { }; this.g.navigation("a", "4") { } } }
    @Composable fun C() { if (this@Fields.g is Sub) { g.navigation("a", "5") { } } }
    @Composable fun D() { if (h?.g is Sub) { h.g.navigation("a", "6") { }; h.run { g.navigation("a", "7") { } } } }
    @Composable fun E() { g as Sub; g.navigation("a", "8") { }; with(g) { navigation("a", "9") { } } }
    @Composable fun F(f: Fields) { if (f.s is Sub) f.s.navigation("a", "10") { }; if (f is SubF) f.g2.navigation("a", "11") { } }
}
interface SubF { val g2: Sub }
