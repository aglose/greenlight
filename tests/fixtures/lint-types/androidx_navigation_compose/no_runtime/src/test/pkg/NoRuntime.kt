package test.pkg

import androidx.compose.runtime.Composable
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import androidx.navigation.compose.navigation

fun slot(content: @Composable () -> Unit) {}

fun NavController.wrap(block: @Composable (NavController) -> Unit) = block

@Composable
fun NavGraphBuilder.Screen(controller: NavController) {
    controller.getBackStackEntry("a")
    composable("a") { controller.getBackStackEntry("b") }
    navigation("a", "b") { }
    slot { controller.getBackStackEntry("c") }
    controller.wrap { it.getBackStackEntry("d") }
    listOf("e").forEach { controller.getBackStackEntry(it) }
}

val screen: @Composable (NavController) -> Unit = { it.getBackStackEntry("f") }

val NavController.entry @Composable get() = getBackStackEntry("g")
