package test.pkg.routes

import androidx.compose.animation.AnimatedContentScope
import androidx.compose.runtime.Composable
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable as androidComposable
import androidx.navigation.compose.navigation as androidNavigation

sealed class Route(val path: String) { object Home : Route("home") }

fun NavGraphBuilder.composable(route: Route, content: @Composable (NavBackStackEntry) -> Unit) = androidComposable(route.path) { content(it) }
fun NavGraphBuilder.composable(path: String, content: @Composable AnimatedContentScope.(NavBackStackEntry) -> Unit) {}
fun NavGraphBuilder.composable(route: String, extra: Int = 1, content: @Composable () -> Unit) {}
inline fun <reified T : Route> NavGraphBuilder.composable(name: String, noinline content: @Composable () -> Unit) {}
fun NavGraphBuilder.navigation(start: Route, route: Route, builder: NavGraphBuilder.() -> Unit) = androidNavigation(start.path, route.path) { builder() }
inline fun <reified T : Route> NavGraphBuilder.navigation(startDestination: String, noinline builder: NavGraphBuilder.() -> Unit) {}
fun NavController.getBackStackEntry(r: Route) = getBackStackEntry(r.path)
fun NavController.getBackStackEntry(r: Route, x: Boolean) = getBackStackEntry(r.path)

@Composable
fun NavGraphBuilder.Same(r: Route) {
    composable(r) { }
    composable("a") { }
    androidComposable("a") { }
    androidNavigation("a", "b") { }
}
