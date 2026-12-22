package test.pkg.other

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.navigation.NavController

class NavBackStackEntry

@Composable
fun Same(controller: NavController, entry: NavBackStackEntry, real: androidx.navigation.NavBackStackEntry) {
    remember(entry) { controller.getBackStackEntry("1") }
    remember(real) { controller.getBackStackEntry("2") }
    remember(NavBackStackEntry()) { controller.getBackStackEntry("3") }
}
