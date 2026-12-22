package test.pkg.arity

import androidx.compose.animation.AnimatedContentScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import androidx.navigation.compose.navigation

fun NavGraphBuilder.composable(route: String, content: @Composable (Int, Int) -> Unit) {}
fun NavGraphBuilder.composable(route: String, content: @Composable (String) -> Int) {}
fun NavGraphBuilder.navigation(startDestination: String, route: String, builder: (Int) -> Unit) {}
fun NavController.getBackStackEntry(route: String, f: () -> Unit) {}
inline fun <T> remember(key: String, calculation: (Int) -> T): T = calculation(1)

@Composable
fun NavGraphBuilder.Use(n: NavController) {
    composable("1") { a, b -> }
    composable("2") { a -> }
    composable("3") { a: String -> 1 }
    composable("4") { a: NavBackStackEntry -> }
    composable("5") { }
    composable("6", content = { a, b -> })
    composable("7", content = fun AnimatedContentScope.(e: NavBackStackEntry) {})
    composable("8", content = fun(a: Int, b: Int) {})
    navigation("a", "9") { x: Int -> }
    navigation("a", "10") { x -> }
    navigation("a", "11") { }
    navigation("a", "12") { composable("13") { } }
    n.getBackStackEntry("14") { }
    n.getBackStackEntry("15", { })
    remember("a") { x -> n.getBackStackEntry("16") }
    remember("a") { x: Int -> n.getBackStackEntry("17") }
    remember("a") { n.getBackStackEntry("18") }
    remember("a", { n.getBackStackEntry("19") })
    remember(1) { x -> n.getBackStackEntry("20") }
}

@Composable
fun NavGraphBuilder.Refs(n: NavController, c: @Composable AnimatedContentScope.(NavBackStackEntry) -> Unit, b: NavGraphBuilder.() -> Unit, calc: () -> NavBackStackEntry) {
    composable("1", content = c)
    composable("2", emptyList(), emptyList(), null, null, null, null, null, c)
    navigation("a", "3", builder = b)
    navigation("a", "4", null, b)
    composable("5", content = ::Dest)
    composable("6") { Dest(this, it) }
    remember(calc)
    remember("a", calc)
}
@Composable fun Dest(s: AnimatedContentScope, e: NavBackStackEntry) {}
