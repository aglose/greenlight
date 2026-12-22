package test.pkg.indirect.exts

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import androidx.navigation.compose.navigation
import test.pkg.indirect.Host
import test.pkg.indirect.Sub
import test.pkg.indirect.SubHost

fun Host.fext(): NavGraphBuilder = g
fun SubHost.fext(): Sub = g
fun Host.fkey(): Any = 1
fun SubHost.fkey(): NavBackStackEntry = o
fun Host.scope(f: NavGraphBuilder.() -> Unit) {}
fun SubHost.scope(f: Sub.() -> Unit) {}
inline fun Host.inl(f: () -> Unit) = f()
fun SubHost.inl(f: () -> Unit) = f()
class Wr<T>(val v: T) { fun act(f: T.() -> Unit) {}; inline fun act2(f: T.() -> Unit) { v.f() } }
fun Any.wr() = Wr(this)

@Composable fun Host.J1(n: NavController) { if (this is SubHost) { fext().composable("1") { }; remember(fkey()) { n.getBackStackEntry("1b") }; this.fext().composable("1c") { }; val k = fkey(); remember(k) { n.getBackStackEntry("1d") } } }
@Composable fun Host.J2(n: NavController) { if (this is SubHost) { inl { n.getBackStackEntry("2") }; this.inl { n.getBackStackEntry("2b") } }; inl { n.getBackStackEntry("2c") } }
@Composable fun Host.J3() { if (this is SubHost) { Wr(g).act2 { composable("3") { } }; Wr(g).v.composable("3b") { }; g.wr().act2 { this.toString() } } }
@Composable fun J4(h: Host, n: NavController) { val s = h as? SubHost; if (s != null) { h.g.composable("4") { }; h.fext().composable("4b") { }; remember(h.fkey()) { n.getBackStackEntry("4c") }; h.inl { n.getBackStackEntry("4d") } } }
@Composable fun J5(hs: List<Host>, n: NavController) { hs.filterIsInstance<SubHost>().forEach { it.g.composable("5") { }; remember(it.o) { n.getBackStackEntry("5b") }; it.inl { n.getBackStackEntry("5c") } }; for (h in hs) { if (h !is SubHost) continue; h.fext().composable("5d") { }; remember(h.o) { n.getBackStackEntry("5e") } } }
@Composable fun J6(hs: List<Host>, n: NavController) { val f = hs.first { it is SubHost }; f.g.composable("6") { }; if (hs.all { it is SubHost }) hs.first().g.composable("6b") { }; hs.firstOrNull { it is SubHost }?.let { it.g.composable("6c") { } } }
sealed interface Ui { data class Ok(val items: List<String>, val route: String) : Ui; data object Loading : Ui; class Fail(val e: Throwable) : Ui }
@Composable fun J7(ui: Ui, n: NavController, id: String?, vararg gs: NavGraphBuilder) {
    when (ui) {
        is Ui.Ok -> Column { ui.items.forEach { n.getBackStackEntry(it) }; LazyColumn { items(ui.items) { n.getBackStackEntry(it) }; item { n.getBackStackEntry(ui.route) } } }
        Ui.Loading -> Box { n.getBackStackEntry("7") }
        is Ui.Fail -> if (ui.e is IllegalStateException) n.getBackStackEntry("7b") else key(ui.e) { n.getBackStackEntry("7c") }
    }
    if (ui is Ui.Ok && ui.route == id) { val e = remember { n.getBackStackEntry(ui.route) }; val e2 = remember(e) { n.getBackStackEntry(ui.route) }; val e3 = remember(ui) { n.getBackStackEntry(ui.route) }; val e4 = remember(ui.route) { n.getBackStackEntry(ui.route) }; val e5 = remember(id) { n.getBackStackEntry(id) } }
    val err = (ui as? Ui.Fail)?.e as? IllegalStateException
    if (err != null) n.getBackStackEntry("7d")
    val any: Any = n.getBackStackEntry("7e")
    if (any is String) { n.getBackStackEntry(any); remember(any) { n.getBackStackEntry("7f") } }
    remember(any as? String) { n.getBackStackEntry("7g") }
}
