package test.pkg

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.navigation
import androidx.navigation.compose.rememberNavController

sealed class Screen(val route: String) {
    data object Home : Screen("home")
    data object Details : Screen("details/{id}")
}

@Composable
fun App(modifier: Modifier = Modifier, navController: NavHostController = rememberNavController(), loggedIn: Boolean) {
    val current by navController.currentBackStackEntryAsState()
    val route = current?.destination?.route
    NavHost(
        navController = navController,
        startDestination = Screen.Home.route,
        modifier = modifier,
    ) {
        composable(route = Screen.Home.route) {
            Home(onClick = { id -> navController.navigate("details/$id") })
            if (loggedIn) {
                composable(route = Screen.Details.route) { Details(null) }
            }
        }
        composable(route = Screen.Details.route) { backStackEntry ->
            val parent = remember(backStackEntry) { navController.getBackStackEntry("graph") }
            val unkeyed = remember { navController.getBackStackEntry("graph") }
            val wrongKey = remember(navController) { navController.getBackStackEntry("graph") }
            Details(backStackEntry.arguments?.getString("id"))
            LaunchedEffect(Unit) { navController.getBackStackEntry("graph") }
        }
        if (loggedIn) {
            loginGraph(navController)
        }
        navigation(startDestination = "a", route = "graph") {
            composable("a") {
                val entry = navController.getBackStackEntry("graph")
                Home(onClick = { navController.getBackStackEntry(it) })
            }
        }
    }
}

fun NavGraphBuilder.loginGraph(navController: NavController) {
    navigation(startDestination = "username", route = "login") {
        composable("username") {
            val entry = it.rememberParent(navController)
        }
        listOf("password", "registration").forEach { route ->
            composable(route) {
                val entry = remember(it) { navController.getBackStackEntry(route) }
                navigation(startDestination = "x", route = "y") { composable("x") { } }
            }
        }
    }
}

@Composable
fun NavBackStackEntry.rememberParent(navController: NavController): NavBackStackEntry {
    val parentId = destination.parent!!.id
    val id = navController.graph.findStartDestination().id
    remember(parentId) { navController.getBackStackEntry(parentId) }
    remember(id) { navController.getBackStackEntry(id) }
    return remember(this) { navController.getBackStackEntry(parentId) }
}

@Composable
fun Home(onClick: (String) -> Unit) {}

@Composable
fun Details(id: String?) {}
