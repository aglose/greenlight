package test.pkg

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Rememberer
import androidx.compose.runtime.remember
import androidx.navigation.Controllers
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.Destinations
import androidx.navigation.compose.Graphs
import androidx.navigation.compose.composable
import androidx.navigation.getBackStackEntry

class Implementing : Controllers {
    override fun getBackStackEntry(route: String): NavBackStackEntry = TODO()
}

@Composable
fun NavGraphBuilder.Uses(destinations: Destinations, nested: Destinations.Nested, controllers: Controllers, implementing: Implementing) {
    composable("a", 1) { }
    destinations.composable("b")
    nested.navigation("c")
    Destinations.navigation("d")
    Graphs.composable("e")
    controllers.getBackStackEntry("f")
    implementing.getBackStackEntry("g")
    androidx.navigation.composable("h")
    androidx.navigation.compose.getBackStackEntry("i")
}

@Composable
fun OwnRemember(controller: NavController, entry: NavBackStackEntry, rememberer: Rememberer) {
    controller.getBackStackEntry("a", true)
    remember('a', entry) { controller.getBackStackEntry("b") }
    remember('a') { controller.getBackStackEntry("c") }
    remember(1.toByte()) { controller.getBackStackEntry("d") }
    remember(1L, entry) { controller.getBackStackEntry("e") }
    remember(1L) { controller.getBackStackEntry("f") }
    rememberer.remember { controller.getBackStackEntry("g") }
}
