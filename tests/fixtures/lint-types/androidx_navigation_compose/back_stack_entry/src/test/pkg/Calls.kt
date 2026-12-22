package test.pkg

import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import kotlinx.serialization.Serializable

@Serializable object Home
@Serializable data class Detail(val id: String)

@Composable
fun Receivers(controller: NavController?, host: NavHostController, context: Context) {
    controller?.getBackStackEntry("a")
    controller!!.getBackStackEntry("b")
    host.getBackStackEntry("c")
    rememberNavController().getBackStackEntry("d")
    NavController(context).getBackStackEntry("e")
    host.apply { getBackStackEntry("f") }
    with(host) { getBackStackEntry("g") }
    host.run { this.getBackStackEntry("h") }
    (host as NavController).getBackStackEntry("i")
    (host.getBackStackEntry("j"))
    val reference = host::getBackStackEntry
}

@Composable
fun Overloads(host: NavHostController) {
    host.getBackStackEntry(1)
    host.getBackStackEntry(route = "x")
    host.getBackStackEntry<Home>()
    host.getBackStackEntry(Home)
    host.getBackStackEntry(Home::class)
    host.getBackStackEntry(Detail("x"))
    host.getBackStackEntry<Detail>(Detail("x"))
}

@Composable
fun Positions(host: NavHostController, cond: Boolean) {
    val a = if (cond) host.getBackStackEntry("a") else null
    val b = when {
        cond -> host.getBackStackEntry("b")
        else -> null
    }
    val c = try { host.getBackStackEntry("c") } catch (e: IllegalArgumentException) { null }
    val d = runCatching { host.getBackStackEntry("d") }.getOrNull()
    val e = "${host.getBackStackEntry("e").id}"
    val f = host.getBackStackEntry("f") ?: null
    val g = a ?: host.getBackStackEntry("g")
    val h = host.getBackStackEntry("h").savedStateHandle.get<String>("k")
    val i = listOf(host.getBackStackEntry("i"))
    val j by lazy { host.getBackStackEntry("j") }
    val k = host.previousBackStackEntry?.let { host.getBackStackEntry("k") }
    val (l) = Detail(host.getBackStackEntry("l").id)
    val m = { host.getBackStackEntry("m") }
    val n = fun() { host.getBackStackEntry("n") }
    fun local() = host.getBackStackEntry("o")
    @Composable fun localComposable() = host.getBackStackEntry("p")
}

@Composable
fun Effects(host: NavHostController) {
    LaunchedEffect(host) { host.getBackStackEntry("a") }
    DisposableEffect(host) {
        host.getBackStackEntry("b")
        onDispose { host.getBackStackEntry("c") }
    }
    val state by produceState<NavBackStackEntry?>(null) { value = host.getBackStackEntry("d") }
    val updated = rememberUpdatedState(host.getBackStackEntry("e"))
    val derived = remember { derivedStateOf { host.getBackStackEntry("f") } }
    val current by host.currentBackStackEntryAsState()
}

@Composable
fun Hosted(host: NavHostController) {
    NavHost(host, "a") {
        val built = host.getBackStackEntry("a")
        composable("a") { entry ->
            val b = host.getBackStackEntry("b")
            val c = remember { host.getBackStackEntry("c") }
            val d = remember(entry) { host.getBackStackEntry("d") }
            val e = remember(it(entry)) { host.getBackStackEntry("e") }
        }
        composable("b") {
            val f = remember(it) { host.getBackStackEntry("f") }
            val g = remember(it.id) { host.getBackStackEntry("g") }
        }
        composable<Home> { entry ->
            val h = remember(entry) { host.getBackStackEntry<Home>() }
            val i = remember(host) { host.getBackStackEntry<Home>() }
        }
    }
}

fun it(entry: NavBackStackEntry) = entry

val NavHostController.home: NavBackStackEntry
    @Composable get() = getBackStackEntry("home")

val NavHostController.notHome: NavBackStackEntry
    get() = getBackStackEntry("home")

@Composable
fun Default(host: NavHostController, entry: NavBackStackEntry = host.getBackStackEntry("a")) {}

@Composable
fun Expression(host: NavHostController) = host.getBackStackEntry("a")
