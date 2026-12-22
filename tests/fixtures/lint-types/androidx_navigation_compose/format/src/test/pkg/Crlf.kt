package test.pkg.crlf

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable

@Composable
fun NavGraphBuilder.Format(controller: NavController, entry: NavBackStackEntry) {
    val s = """
        é
    """; controller.getBackStackEntry("a")
    composable("b") {
        //noinspection UnrememberedGetBackStackEntry
        controller.getBackStackEntry("c")
        controller
            .getBackStackEntry("d")
    }
    remember(entry) { controller.getBackStackEntry("e") }
}
