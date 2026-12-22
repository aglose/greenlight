package test.pkg

import androidx.compose.runtime.Composable
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavHostController
import androidx.navigation.compose.composable
import androidx.navigation.compose.navigation
import androidx.navigation.navigation as runtimeNavigation

fun composable(route: String, content: () -> Unit) {}

fun NavGraphBuilder.composable(route: String, extra: Int, content: @Composable () -> Unit) {}

fun navigation(route: String) {}

fun getBackStackEntry(route: String) {}

fun <T> remember(calculation: () -> T): T = calculation()

fun <T> remember(entry: NavBackStackEntry, calculation: @Composable () -> T): T = TODO()

inline fun <T> remember(key: Int, calculation: () -> T): T = calculation()

interface Controller {
    fun getBackStackEntry(route: String): NavBackStackEntry
}

class Wrapping(val controller: NavController) : Controller {
    override fun getBackStackEntry(route: String) = controller.getBackStackEntry(route)
}

fun NavController.getBackStackEntry(route: String, inclusive: Boolean) = getBackStackEntry(route)

@Composable
fun NavGraphBuilder.Shadowed(host: NavHostController, wrapping: Wrapping, controller: Controller, entry: NavBackStackEntry) {
    composable("a") { }
    composable("b", 1) { }
    composable("c", content = { })
    composable("d", listOf()) { }
    navigation("a")
    navigation("a", "b") { }
    runtimeNavigation("a", "b") { }
    getBackStackEntry("a")
    wrapping.getBackStackEntry("b")
    controller.getBackStackEntry("c")
    host.getBackStackEntry("d", true)
    remember { host.getBackStackEntry("e") }
    remember(entry) { host.getBackStackEntry("f") }
    remember(1) { host.getBackStackEntry("g") }
}

class Scope {
    fun composable(route: String, content: () -> Unit) {}
    fun navigation(start: String, route: String, content: () -> Unit) {}
}

@Composable
fun Scope.Members() {
    composable("a") { }
    navigation("a", "b") { }
}

@Composable
fun Local(host: NavHostController) {
    fun composable(route: String) {}
    composable("a")
    val navigation = { route: String -> }
    navigation("b")
    val getBackStackEntry = host::getBackStackEntry
}
