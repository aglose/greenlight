package androidx.navigation.compose

import androidx.compose.runtime.Composable
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder

fun NavGraphBuilder.composable(route: String, tag: Int, content: @Composable () -> Unit) {
    composable(route) { content() }
}

class Destinations {
    fun composable(route: String) {}

    class Nested {
        fun navigation(route: String) {}
    }

    companion object {
        fun navigation(route: String) {}
    }
}

object Graphs {
    @JvmStatic
    fun composable(route: String) {}
}

fun getBackStackEntry(route: String) {}

@Composable
fun NavGraphBuilder.SamePackage(controller: NavController) {
    composable("a", 1) {
        composable("b") { }
    }
    navigation("a", "b") { }
    getBackStackEntry("c")
    controller.getBackStackEntry("d")
}
