package test.pkg

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavHostController
import androidx.navigation.compose.composable

@Composable
fun NavGraphBuilder.Unresolved(host: NavHostController, entry: NavBackStackEntry) {
    composable() { }
    composable(1) { }
    unknown.composable("a") { }
    host.getBackStackEntry()
    host.getBackStackEntry("a", "b")
    unknown.getBackStackEntry("a")
    remember(unknown) { host.getBackStackEntry("b") }
    remember(unknown, entry) { host.getBackStackEntry("c") }
    remember(entry.unknown) { host.getBackStackEntry("d") }
    remember(unknown { host.getBackStackEntry("e") }) { 1 }
    unknown { host.getBackStackEntry("f") }
}
