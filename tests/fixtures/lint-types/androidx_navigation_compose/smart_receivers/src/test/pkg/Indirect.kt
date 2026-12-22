package test.pkg.indirect

import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import androidx.navigation.compose.navigation

abstract class Sub(p: androidx.navigation.NavigatorProvider) : NavGraphBuilder(p, "a", "b") {
    fun composable(route: String, c: () -> Unit) {}
    fun navigation(a: String, b: String, c: () -> Unit) {}
}
interface Host { val g: NavGraphBuilder; fun make(): NavGraphBuilder = g; val o: Any get() = 1; val f: (NavGraphBuilder.() -> Unit) -> Unit get() = {}; fun <T> r(a: T): Any = 1 }
interface SubHost : Host { override val g: Sub; override fun make(): Sub = g; override val o: NavBackStackEntry; override fun <T> r(a: T): NavBackStackEntry = o }
interface ExtHost { fun NavGraphBuilder.composable(route: String, c: () -> Unit) {}; fun NavController.getBackStackEntry(r: String): Int = 1; fun <T> remember(k: Any?, c: () -> T): T = c(); fun Column(c: () -> Unit) {}; fun run(c: () -> Unit) {}; fun <T> List<T>.forEach(c: (T) -> Unit) {} }
class HostImpl(override val g: Sub, override val o: NavBackStackEntry) : SubHost
val Host.ext: NavGraphBuilder get() = g
val SubHost.ext: Sub get() = g
val Any.ent: Any get() = this
val SubHost.ent: NavBackStackEntry get() = o
fun pass(x: NavGraphBuilder): NavGraphBuilder = x
fun pass(x: Sub): Sub = x
fun <T> id(x: T): T = x
fun key(x: Any): Any = x
fun key(x: SubHost): NavBackStackEntry = x.o

@Composable fun Host.I1() { if (this is SubHost) { g.composable("1") { }; with(g) { composable("1b") { } }; g.run { composable("1c") { } }; val k = g; k.composable("1d") { }; g.let { it.composable("1e") { } }; g.also { x -> x.composable("1f") { } } } }
@Composable fun Host.I2() { this as SubHost; make().composable("2") { }; val (a, b) = Pair(make(), 1); a.composable("2b") { }; for (x in listOf(g)) x.composable("2c") { }; id(g).composable("2d") { }; val z: NavGraphBuilder = g; z.composable("2e") { } }
@Composable fun Host.I3(n: NavController) { if (this !is SubHost) return; remember(o) { n.getBackStackEntry("3") }; val q = o; remember(q) { n.getBackStackEntry("3b") }; remember(o.let { it }) { n.getBackStackEntry("3c") }; remember(id(o)) { n.getBackStackEntry("3d") }; remember(r(1)) { n.getBackStackEntry("3e") }; val w = remember { o }; remember(w) { n.getBackStackEntry("3f") } }
class Holder(val h: Host, val hs: List<Host>)
@Composable fun I4(h: Holder, n: NavController) { if (h.h is SubHost) { h.h.g.composable("4") { }; with(h.h.g) { composable("4b") { } }; remember(h.h.o) { n.getBackStackEntry("4c") }; h.h.run { g.composable("4d") { }; remember(o) { n.getBackStackEntry("4e") } }; val k = h.h; k.g.composable("4f") { } } }
@Composable fun I5(h: Holder, n: NavController) { h.hs as List<SubHost>; h.hs.first().g.composable("5") { }; h.hs.forEach { it.g.composable("5b") { }; remember(it.o) { n.getBackStackEntry("5c") } }; h.hs[0].make().composable("5d") { } }
@Composable fun Any.I6(g: NavGraphBuilder, n: NavController) { if (this is ExtHost) { g.composable("6") { }; n.getBackStackEntry("6b"); with(g) { composable("6c") { } }; with(n) { getBackStackEntry("6d") } } }
@Composable fun Any.I7(n: NavController, e: NavBackStackEntry) { if (this is ExtHost) { remember(e) { n.toString() }; Column { n.navigate("x") }; run { n.graph }; listOf(1).forEach { n.graph } } }
@Composable fun Any.I8(g: NavGraphBuilder) { if (this is ExtHost) { Column { g.navigation("a", "8") { } }; run { g.navigation("a", "8b") { } }; listOf(1).forEach { g.navigation("a", "8c") { } } }; Column { g.navigation("a", "8d") { } } }
@Composable fun Host.I9() { if (this is SubHost) { ext.composable("9") { }; this.ext.composable("9b") { }; ent }; ext.composable("9c") { } }
@Composable fun Host.I10(n: NavController) { if (this is SubHost) { remember(ent) { n.getBackStackEntry("10") }; remember(this.ent) { n.getBackStackEntry("10b") }; remember(key(this)) { n.getBackStackEntry("10c") } }; remember(ent) { n.getBackStackEntry("10d") } }
@Composable fun I11(h: Holder, n: NavController) { if (h.h is SubHost) { h.h.ext.composable("11") { }; remember(h.h.ent) { n.getBackStackEntry("11b") }; remember(key(h.h)) { n.getBackStackEntry("11c") } } }
@Composable fun I12(h: Host, n: NavController) { if (h is SubHost) { h.ext.composable("12") { }; remember(h.ent) { n.getBackStackEntry("12b") }; remember(key(h)) { n.getBackStackEntry("12c") }; h.g.composable("12d") { }; remember(h.o) { n.getBackStackEntry("12e") } } }
class G(val g: NavGraphBuilder)
@Composable fun I13(g: G) { if (g.g is Sub) { pass(g.g).composable("13") { }; id(g.g).composable("13b") { }; g.g.let { it.composable("13c") { } }; val k = g.g; k.composable("13d") { }; with(g) { this.g.composable("13e") { } }; g.g.apply { composable("13f") { } }; listOf(g.g).forEach { it.composable("13g") { } }; (g.g).composable("13h") { }; (if (true) g.g else g.g).composable("13i") { } } }
@Composable fun NavGraphBuilder.I14() { if (this is Sub) { id(this).composable("14") { }; pass(this).composable("14b") { }; let { it.composable("14c") { } }; val k = this; k.composable("14d") { }; listOf(this).first().composable("14e") { }; this@I14.composable("14f") { }; apply { composable("14g") { } }; also { it.composable("14h") { } } } }
@Composable fun NavGraphBuilder.I15(n: NavController, s: String) { if (s is CharSequence) composable("15") { }; when (s) { "a" -> composable("15b") { }; "b" -> navigation("a", "15c") { } }; val z = s as Any; navigation("a", "15d") { }; if (n.graph.id == 1) n.getBackStackEntry("15e") }
sealed interface State { data class Ok(val title: String, val route: String) : State; object Err : State }
class Vm { val state: State = State.Err; val flow: kotlinx.coroutines.flow.StateFlow<State> = TODO() }
@Composable fun I16(vm: Vm, n: NavController, g: NavGraphBuilder) { when (val s = vm.state) { is State.Ok -> { Column { n.getBackStackEntry(s.route); g.composable(s.route) { } } }; State.Err -> n.getBackStackEntry("16") }; when (vm.state) { is State.Ok -> n.getBackStackEntry(vm.state.toString()); else -> {} }; val p = remember(vm.state) { n.getBackStackEntry("16c") }; if (n.currentBackStackEntry == p) n.getBackStackEntry("16d") }
