package test.pkg.over

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.navigation
import androidx.navigation.compose.rememberNavController
import androidx.navigation.createGraph
import test.pkg.routes.Route
import test.pkg.routes.composable
import test.pkg.routes.navigation
import test.pkg.routes.getBackStackEntry

@Composable
fun NavGraphBuilder.Overloads(controller: NavHostController, r: Route, nullable: String?) {
    composable(r) { }
    composable(Route.Home) { }
    composable(Route.Home.path) { }
    composable("a") { }
    composable("a") { entry -> }
    composable("a", 1) { }
    composable(route = "a") { }
    composable(route = r) { }
    composable(path = "a") { }
    composable(nullable!!) { }
    composable(nullable) { }
    composable<Route.Home> { }
    composable<Route.Home>(emptyMap()) { }
    composable<Route.Home>(name = "a") { }
    navigation(r, r) { }
    navigation(r.path, r.path) { }
    navigation(Route.Home, "x") { }
    navigation<Route.Home>(Route.Home) { }
    navigation<Route.Home>("a") { }
    navigation<Route.Home>(startDestination = Route.Home) { }
    controller.getBackStackEntry(r)
    controller.getBackStackEntry(r, true)
    controller.getBackStackEntry(r.path)
    controller.getBackStackEntry(1)
    controller.getBackStackEntry<Route.Home>()
    controller.getBackStackEntry(r::class)
    controller.getBackStackEntry("a".length)
    controller.getBackStackEntry(route = r)
    controller.getBackStackEntry(r = r)
}

@Composable
inline fun <reified T : ViewModel> NavBackStackEntry.sharedViewModel(navController: NavHostController): T {
    val route = destination.parent?.route ?: return viewModel()
    val parentEntry = remember(this) { navController.getBackStackEntry(route) }
    return viewModel(parentEntry)
}

@Composable
fun NavBackStackEntry.This(controller: NavHostController) {
    Column { remember(this) { controller.getBackStackEntry("1") } }
    Row { remember(this@This) { controller.getBackStackEntry("2") } }
    Column { Row { remember(this@Column) { controller.getBackStackEntry("3") } } }
    with(controller) { remember(this@This) { getBackStackEntry("4") } }
    with(controller) { remember(this) { getBackStackEntry("5") } }
    controller.also { remember(this) { it.getBackStackEntry("6") } }
    let { remember(it) { controller.getBackStackEntry("7") } }
    apply { remember(this) { controller.getBackStackEntry("8") } }
    "".apply { remember(this) { controller.getBackStackEntry("9") } }
    remember(id) { controller.getBackStackEntry("10") }
    val o = object { @Composable fun x() { remember(this) { controller.getBackStackEntry("11") }; remember(this@This) { controller.getBackStackEntry("12") } } }
}

class Screen(val entry: NavBackStackEntry, val graph: NavGraphBuilder) {
    @Composable
    fun NavController.Member(entry: String) {
        remember(entry) { getBackStackEntry("1") }
        remember(this@Screen.entry) { getBackStackEntry("2") }
        remember(this) { getBackStackEntry("3") }
        remember(this@Screen) { getBackStackEntry("4") }
        val entry = this@Screen.entry
        remember(entry) { getBackStackEntry("5") }
        run { val entry = 1; remember(entry) { getBackStackEntry("6") } }
        listOf("a").forEach { entry -> remember(entry) { getBackStackEntry("7") } }
        listOf(entry).forEach { entry -> remember(entry) { getBackStackEntry("8") } }
        for (entry in 1..2) remember(entry) { getBackStackEntry("9") }
        graph.composable("a") { entry -> remember(entry) { getBackStackEntry("10") } }
        graph.composable("a") { remember(this) { getBackStackEntry("11") } }
        graph.composable("a") { remember(it) { getBackStackEntry("12") } }
        graph.composable("a") { remember(entry) { getBackStackEntry("13") } }
        graph.composable("a") { _ -> remember(entry) { getBackStackEntry("14") } }
        fun entry() = 1
        remember(entry()) { getBackStackEntry("15") }
    }
    companion object { val entry = 1 }
}

@Composable
fun Graphs(controller: NavHostController = rememberNavController(), home: NavBackStackEntry) {
    val graph = remember(controller) { controller.createGraph("a") { composable("a") { } } }
    val graph2 = controller.createGraph("a") { composable("a") { }; navigation("a", "b") { composable("c") { } } }
    NavHost(controller, graph)
    NavHost(controller, controller.createGraph(startDestination = "a") { composable("a") { } })
    NavHost(navController = controller, startDestination = "a", builder = { composable("a") { } })
    NavHost(navController = controller, startDestination = "a", builder = NavGraphBuilder::plainGraph)
    NavHost(controller, "a", builder = fun NavGraphBuilder.() { composable("a") { } })
}

fun NavGraphBuilder.plainGraph() { composable("a") { }; listOf("a").forEach { composable(it) { } } }
