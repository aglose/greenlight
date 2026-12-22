package test.pkg

import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.runtime.Composable
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavHostController
import androidx.navigation.NavType
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.dialog
import androidx.navigation.compose.navigation
import androidx.navigation.navArgument
import androidx.navigation.navDeepLink
import kotlinx.serialization.Serializable

@Serializable object Home
@Serializable data class Detail(val id: String)
@Serializable object Graph

@Composable
fun TypeSafe(controller: NavHostController) {
    NavHost(controller, startDestination = Home) {
        composable<Home> {
            composable<Detail> { }
            navigation<Graph>(startDestination = Home) { }
        }
        navigation<Graph>(startDestination = Home::class) {
            composable<Detail>(
                enterTransition = { fadeIn() },
                exitTransition = {
                    composable<Home> { }
                    fadeOut()
                },
            ) {
                composable(Detail::class) { }
                navigation(route = Graph::class, startDestination = Home::class) { }
                navigation(route = Graph::class, startDestination = Home) { }
                navigation<Graph>(startDestination = Home::class) { }
            }
        }
        dialog<Detail> { composable<Home> { } }
    }
}

@Composable
fun NavGraphBuilder.Overloads() {
    composable("a", listOf(navArgument("x") { type = NavType.StringType })) { }
    composable(
        route = "b",
        arguments = emptyList(),
        deepLinks = listOf(navDeepLink { uriPattern = "x" }),
        content = { },
    )
    composable("c", enterTransition = { fadeIn() }, sizeTransform = null) { }
    navigation("start", "d", enterTransition = { fadeIn() }) { }
    navigation(startDestination = "start", route = "e", builder = { })
}

inline fun <reified T : Any> NavGraphBuilder.screen(noinline content: @Composable () -> Unit) {
    composable<T> { content() }
}

@Composable
inline fun <reified T : Any> NavGraphBuilder.Screen(noinline content: @Composable () -> Unit) {
    composable<T> { content() }
}
