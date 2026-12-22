package test.pkg.ctx

import androidx.compose.runtime.*
import androidx.compose.runtime.Composable as C
import androidx.navigation.*
import androidx.navigation.compose.*
import test.pkg.routes.composable

@C fun NavGraphBuilder.AliasedAnnotation(n: NavController) { composable("a", listOf()) { }; n.getBackStackEntry("a") }

@androidx.compose.runtime.Composable fun NavGraphBuilder.Qualified(n: NavController) { composable("a") { }; composable("a", listOf()) { }; n.getBackStackEntry("a") }

@[Composable Suppress("x")] fun NavGraphBuilder.Bracket(n: NavController) { composable("a", listOf()) { }; n.getBackStackEntry("a") }

@Composable fun <N : NavController> Bound(n: N, m: N?, e: NavBackStackEntry) {
    n.getBackStackEntry("a")
    m?.getBackStackEntry("b")
    remember(e) { n.getBackStackEntry("c") }
    remember(n) { n.getBackStackEntry("d") }
}

@Composable fun <G : NavGraphBuilder> G.BoundGraph() { composable("a", listOf()) { }; navigation("a", "b") { } }

@Composable fun Sub(b: SubBuilder, any: Any) {
    b.composable("a", listOf()) { }
    b.navigation("a", "b") { }
    if (any is NavGraphBuilder) any.navigation("a", "b") { }
    if (any is NavController) any.getBackStackEntry("a")
    (any as? NavController)?.getBackStackEntry("b")
}

class SubBuilder(p: NavigatorProvider) : NavGraphBuilder(p, "a", "b")

object Nav { val controller: NavHostController get() = TODO(); lateinit var late: NavHostController }

@Composable fun Statics(vararg cs: NavController) {
    Nav.controller.getBackStackEntry("a")
    Nav.late.getBackStackEntry("b")
    cs.forEach { it.getBackStackEntry("c") }
    cs[0].getBackStackEntry("d")
    for (c in cs) c.getBackStackEntry("e")
    val (x, y) = cs
    x.getBackStackEntry("f")
    LocalNav.current.getBackStackEntry("g")
}

val LocalNav = staticCompositionLocalOf<NavController> { error("") }
val LocalEntry = compositionLocalOf<NavBackStackEntry> { error("") }
val LocalEntryMaybe = compositionLocalOf<NavBackStackEntry?> { null }

@Composable fun Locals() {
    val nav = LocalNav.current
    remember(LocalEntry.current) { nav.getBackStackEntry("a") }
    remember(LocalEntryMaybe.current) { nav.getBackStackEntry("b") }
    remember(LocalNav.current) { nav.getBackStackEntry("c") }
    val e = LocalEntry.current
    remember(e) { nav.getBackStackEntry("d") }
}
