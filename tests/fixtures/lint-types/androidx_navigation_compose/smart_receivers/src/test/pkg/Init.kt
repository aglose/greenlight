package test.pkg.init

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import androidx.navigation.compose.navigation

typealias E = NavBackStackEntry
typealias Builder = NavGraphBuilder
open class Sub(p: androidx.navigation.NavigatorProvider) : NavGraphBuilder(p, "a", "b") {
    fun composable(route: String, c: () -> Unit) {}
    fun navigation(a: String, b: String, c: () -> Unit) {}
}
class Hold(private val s: Sub, val e: E) {
    private val g: NavGraphBuilder = s
    private val k: Any = e
    private var kv: Any = e
    val lz: Any by lazy { e }
    val gt: Any get() = e
    private val inferred = if (e.id == "") e else null
    @Composable fun P1(n: NavController) { g.composable("1") { }; remember(k) { n.getBackStackEntry("1b") }; remember(kv) { n.getBackStackEntry("1c") }; remember(lz) { n.getBackStackEntry("1d") }; remember(gt) { n.getBackStackEntry("1e") }; remember(inferred) { n.getBackStackEntry("1f") } }
    @Composable fun P2(n: NavController) { kv = e; remember(kv) { n.getBackStackEntry("2") }; if (kv is E) remember(kv) { n.getBackStackEntry("2b") }; val c = kv; if (c is E) remember(c) { n.getBackStackEntry("2c") } }
    @Composable fun P3(n: NavController) { if (k is E) remember(k) { n.getBackStackEntry("3") }; if (this.k is E) remember(k) { n.getBackStackEntry("3b") }; if (k is E) remember(this.k) { n.getBackStackEntry("3c") }; if (this@Hold.k is E) remember(k) { n.getBackStackEntry("3d") } }
}
@Composable fun Q1(s: Sub) { val z: NavGraphBuilder = s; z.composable("1") { }; with(z) { composable("1b") { } }; z.run { composable("1c") { } }; val y = z; y.composable("1d") { }; z.let { it.composable("1e") { } } }
@Composable fun Q2(s: Sub) { var z: NavGraphBuilder = s; z.composable("2") { }; z = s; z.composable("2b") { }; with(z) { composable("2c") { } }; val y = z; y.composable("2d") { } }
@Composable fun Q3(s: Sub, o: NavGraphBuilder, b: Boolean) { var z = o; if (b) z = s; z.composable("3") { }; if (b) { z = s; z.composable("3b") { } } else { z.composable("3c") { } }; while (b) { z = s; break }; z.composable("3d") { } }
@Composable fun Q4(s: Sub, o: NavGraphBuilder, b: Boolean) { val z: NavGraphBuilder; z = s; z.composable("4") { }; val y: NavGraphBuilder; if (b) y = s else y = o; y.composable("4b") { }; val w: NavGraphBuilder = if (b) s else s; w.composable("4c") { }; val v: NavGraphBuilder = when { b -> s; else -> o }; v.composable("4d") { } }
@Composable fun Q5(e: E, n: NavController, b: Boolean) { val a: Any = e; remember(a) { n.getBackStackEntry("5") }; var c: Any? = e; remember(c) { n.getBackStackEntry("5b") }; c = null; remember(c) { n.getBackStackEntry("5c") }; c = e; remember(c) { n.getBackStackEntry("5d") }; c = "a"; remember(c) { n.getBackStackEntry("5e") }; val d: Any = if (b) e else "a"; remember(d) { n.getBackStackEntry("5f") } }
@Composable fun Q6(e: E, n: NavController) { val a: Any = e; val f = a; remember(f) { n.getBackStackEntry("6") }; val g: Any? = a; remember(g) { n.getBackStackEntry("6b") }; val l: List<Any> = listOf(e); remember(l[0]) { n.getBackStackEntry("6c") }; val p: Pair<Any, Any> = e to e; remember(p.first) { n.getBackStackEntry("6d") }; val (x, y) = p; remember(x) { n.getBackStackEntry("6e") } }
@Composable fun Q7(o: NavGraphBuilder?, s: Sub) { if (o!! === s) o.composable("7") { }; if ((o as NavGraphBuilder) === s) o.composable("7b") { }; if (@Suppress("x") (o) is Sub) o.composable("7c") { }; (@Suppress("x") o) as Sub; o.composable("7d") { } }
@Composable fun Q8(o: NavGraphBuilder?, n: NavController, a: Any?) { o ?: return; o.composable("8") { }; o!!; o.composable("8b") { }; if (o != null) o.composable("8c") { }; a!!; remember(a) { n.getBackStackEntry("8d") }; if (a == null) return; remember(a) { n.getBackStackEntry("8e") } }
@Composable fun Q9(o: Builder, n: NavController) { val z: Builder = o as Builder; z.composable("9") { }; (o as? NavGraphBuilder)?.composable("9b") { }; (o as Sub).composable("9c") { }; (n as? NavController)?.getBackStackEntry("9d"); (n as Any as NavController).getBackStackEntry("9e") }
@Composable fun Q10(n: NavController, k: String?, m: Map<String, Any>) { if (k != null && m[k] is String) n.getBackStackEntry(k); val r = m["a"] as? String ?: "x"; n.getBackStackEntry(r); val t = m["b"] as String; remember(t) { n.getBackStackEntry(t) }; Column { if (m.isEmpty()) n.getBackStackEntry("10") else Box { n.getBackStackEntry("10b") } } }
fun interface Act { @Composable fun act() }
fun interface Act2 { fun act() }
@Composable fun slotAct(a: Act) {}
@Composable fun slotAct2(a: Act2) {}
inline fun over(a: Act2) {}
inline fun over(a: () -> Unit) = a()
@Composable fun ov2(a: String, c: Any) {}
@Composable fun ov2(a: String, c: @Composable () -> Unit) {}
class Plain
inline fun ov3(p: Plain) {}
inline fun ov3(p: () -> Unit) {}
fun ov3(p: () -> Unit, x: Int = 1) {}
@Composable fun Q11(n: NavController) { slotAct { n.getBackStackEntry("11") }; slotAct2 { n.getBackStackEntry("11b") }; over { n.getBackStackEntry("11c") }; ov2("a") { n.getBackStackEntry("11d") }; ov3 { n.getBackStackEntry("11e") }; Act { n.getBackStackEntry("11f") }.act(); Act2 { n.getBackStackEntry("11g") } }
