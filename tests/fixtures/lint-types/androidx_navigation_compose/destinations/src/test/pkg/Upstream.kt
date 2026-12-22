package test.pkg

import androidx.compose.runtime.*
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.dialog
import androidx.navigation.compose.navigation
import androidx.navigation.compose.rememberNavController

@Composable
fun Clean() {
    NavHost(rememberNavController(), "host") {
        composable("right") { }
        navigation("start", "fine") {
            composable("okay") { }
            navigation("start", "sure") { }
        }
    }
}

@Composable
fun Nested(controller: NavHostController) {
    NavHost(controller, "host") {
        composable("right") {
            composable("wrong") { }
            navigation("start", "wrong") { }
            dialog("not checked") { }
        }
        dialog("right") {
            composable("wrong") { }
            navigation("start", "wrong") { composable("okay") { } }
        }
        navigation(route = "a", startDestination = "b") {
            composable("okay") { entry ->
                navigation(route = "a", startDestination = "b") { }
            }
        }
    }
}

fun NavGraphBuilder.graph() {
    composable("okay") {
        composable("wrong") { }
        this@graph.composable("wrong") { }
    }
    navigation("start", "okay") { }
}

@Composable
fun NavGraphBuilder.Graph(others: List<String>, builder: NavGraphBuilder?) {
    composable("wrong") { }
    navigation("start", "wrong") { }
    others.forEach { composable(it) { } }
    builder?.composable("wrong") { }
    builder?.apply { navigation("start", "wrong") { } }
    with(this) { composable("wrong") { composable("wrong inside") { } } }
    LaunchedEffect(Unit) { composable("okay") { } }
    val build: NavGraphBuilder.() -> Unit = { composable("okay") { } }
    val slot: @Composable () -> Unit = { composable("wrong") { } }
    remember { composable("okay") { } }
}

val composableGraph: @Composable NavGraphBuilder.() -> Unit = {
    composable("wrong") { }
}
