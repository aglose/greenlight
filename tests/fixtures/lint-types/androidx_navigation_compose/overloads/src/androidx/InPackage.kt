package androidx.navigation.compose

import androidx.compose.runtime.Composable
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavBackStackEntry

@JvmName("composableNamed")
fun NavGraphBuilder.composable(named: Int) {}

inline fun <reified T> NavGraphBuilder.composable(reified: Long, block: (T) -> Unit) {}

@JvmSynthetic
fun NavGraphBuilder.composable(synthetic: Char) {}

suspend fun NavGraphBuilder.composable(suspended: Double) {}

@JvmInline value class Route(val value: String)

fun NavGraphBuilder.composable(route: Route) {}

class Members {
    internal fun composable(x: Int) {}
    private fun navigation(x: Int) {}
    @JvmName("navNamed") fun navigation(y: String) {}
    @Composable fun Use() { composable(1); navigation(1); navigation("a") }
}

@Composable
fun navigation(content: @Composable () -> Unit) { content() }

@Deprecated("x", level = DeprecationLevel.HIDDEN)
fun NavGraphBuilder.composable(hidden: Float) {}

val composable: (Boolean) -> Unit = {}

fun interface Navigation { fun navigation(x: Int) }
abstract class Abstract { abstract fun composable(x: Int); open fun navigation(x: Int) {} }

@Composable
fun NavGraphBuilder.InPackage(entry: NavBackStackEntry, a: Abstract, n: Navigation, r: Route) {
    composable(1)
    composable<String>(1L) { }
    composable('a')
    composable(r)
    composable(Route("a"))
    composable(1f)
    composable(true)
    navigation { }
    a.composable(1)
    a.navigation(1)
    n.navigation(1)
    Members().composable(1)
    Members().navigation("a")
    composable("a") { }
    fun composable(x: String) {}
    composable("local")
    class L { fun composable(x: Int) {} }
    L().composable(1)
    object : Any() { fun navigation(x: Int) {} }.navigation(1)
}
