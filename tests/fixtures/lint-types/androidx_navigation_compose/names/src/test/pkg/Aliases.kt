package test.pkg

import android.annotation.SuppressLint
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember as rem
import androidx.compose.runtime.remember as `ticked`
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavBackStackEntry as Entry
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavHostController
import androidx.navigation.compose.composable as screen
import androidx.navigation.compose.navigation as `graph`
import androidx.navigation.compose.*

@Composable
fun NavGraphBuilder.Aliased(host: NavHostController, entry: Entry) {
    screen("a") { }
    graph("a", "b") { }
    `graph`("a", "b") { }
    composable("a") { }
    `navigation`("a", "b") { }
    host.`getBackStackEntry`("a")
    rem { host.getBackStackEntry("b") }
    rem(entry) { host.getBackStackEntry("c") }
    ticked { host.getBackStackEntry("d") }
    ticked(entry) { host.getBackStackEntry("e") }
    androidx.compose.runtime.remember { host.getBackStackEntry("f") }
    androidx.compose.runtime.remember(entry) { host.getBackStackEntry("g") }
}

@Composable
fun Suppressed(host: NavHostController) {
    @Suppress("UnrememberedGetBackStackEntry")
    host.getBackStackEntry("a")
    //noinspection UnrememberedGetBackStackEntry
    host.getBackStackEntry("b")
    @SuppressLint("UnrememberedGetBackStackEntry")
    val entry = host.getBackStackEntry("c")
}

@Suppress("ComposableDestinationInComposeScope", "ComposableNavGraphInComposeScope")
@Composable
fun NavGraphBuilder.SuppressedGraph() {
    composable("a") { }
    navigation("a", "b") { }
}
