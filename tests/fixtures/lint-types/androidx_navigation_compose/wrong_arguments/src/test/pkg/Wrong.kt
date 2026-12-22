package test.pkg

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavHostController
import androidx.navigation.compose.composable
import androidx.navigation.compose.navigation

class Route

// Calls that do not compile, but for `composable(Route::class) { }`.
@Composable
fun NavGraphBuilder.Wrong(host: NavHostController, entry: NavBackStackEntry, count: Int, name: String?, route: Route) {
    composable(1) { }
    composable(-1) { }
    composable(count) { }
    composable(route) { }
    composable(null) { }
    composable(name) { }
    composable(1.5) { }
    composable('a') { }
    composable(true) { }
    composable(route = 1) { }
    composable(route = count) { }
    composable(listOf("a")) { }
    composable(unknown) { }
    composable(unknown()) { }
    composable("a", 1) { }
    composable("a", "b") { }
    composable("a", arguments = 1) { }
    composable("a", unknown = 1) { }
    composable("a", content = 1)
    composable("a")
    composable("a") { a, b -> }
    composable(Route::class) { }
    composable<Route>(1) { }
    composable({ }) { }
    navigation(1, "b") { }
    navigation("a", 1) { }
    navigation(count, "b") { }
    navigation(1, 2) { }
    navigation("a") { }
    navigation(startDestination = "a", route = 1) { }
    navigation(unknown, "b") { }
}

@Composable
fun Entries(host: NavHostController, entry: NavBackStackEntry, count: Int, name: String?) {
    host.getBackStackEntry(null)
    host.getBackStackEntry(name)
    host.getBackStackEntry(count)
    host.getBackStackEntry(1)
    host.getBackStackEntry(1.5)
    host.getBackStackEntry(route = 1)
    host.getBackStackEntry(unknown)
    host.getBackStackEntry { }
    host.getBackStackEntry<String>()
    remember(1, 2, calculation = 3) { host.getBackStackEntry("a") }
    remember(1, unknown = 2) { host.getBackStackEntry("b") }
}
