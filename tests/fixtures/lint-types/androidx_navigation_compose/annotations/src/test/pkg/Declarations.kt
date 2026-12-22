package test.pkg.own4

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable

class Outer {
    annotation class Composable
    @Composable fun a(n: NavController) { n.getBackStackEntry("1") }
    val b: @Composable (NavController) -> Unit = { it.getBackStackEntry("2") }
}

typealias Compose = Composable
typealias Entry = NavBackStackEntry
@Compose fun Aliased(n: NavController, e: Entry) { n.getBackStackEntry("3"); remember(e) { n.getBackStackEntry("4") } }
val aliased: @Compose (NavController) -> Unit = { it.getBackStackEntry("5") }

context(n: NavController)
@Composable fun Context(e: NavBackStackEntry) { n.getBackStackEntry("6"); remember(e) { n.getBackStackEntry("7") }; remember(n) { n.getBackStackEntry("8") } }

context(b: NavGraphBuilder)
@Composable fun ContextBuilder() { b.composable("a") { } }

@Composable context(b: NavGraphBuilder, n: NavController) fun ContextBuilder2() { b.composable("a") { }; n.getBackStackEntry("9") }

interface I { @Composable fun x(n: NavController); @get:Composable val y: Int }
class J(val n: NavController) : I { override fun x(n: NavController) { n.getBackStackEntry("10") }
    override val y: Int @Composable get() { n.getBackStackEntry("11"); return 1 } }
class K(val n: NavController) : I { @Composable override fun x(n: NavController) { n.getBackStackEntry("12") }
    override val y: Int get() { n.getBackStackEntry("13"); return 1 } }

@Composable operator fun NavController.invoke() = getBackStackEntry("14")
@Composable operator fun NavController.get(x: Int) = getBackStackEntry("15")
@Composable infix fun NavController.at(x: String) = getBackStackEntry(x)
@Composable tailrec fun Tail(n: NavController) { n.getBackStackEntry("16"); Tail(n) }
@Composable private inline fun <T> Gen(n: NavController, f: () -> T): T { n.getBackStackEntry("17"); return f() }
@Composable fun UseGen(n: NavController) { Gen(n) { n.getBackStackEntry("18") }; Gen(n, { n.getBackStackEntry("19") }) }

fun suspending(n: NavController, block: suspend () -> Unit) {}
@Composable fun UseSuspend(n: NavController, e: NavBackStackEntry) {
    suspending(n) { n.getBackStackEntry("20") }
    val f: suspend () -> Unit = { n.getBackStackEntry("21") }
    remember(key1 = e, key2 = 1) { n.getBackStackEntry("22") }
    remember(1, key2 = e) { n.getBackStackEntry("23") }
    remember(key2 = 1, key1 = 2) { n.getBackStackEntry("24") }
}
