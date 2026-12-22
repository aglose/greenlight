package test.pkg

import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavHostController

inline fun inlined(block: () -> Unit) = block()

inline fun crossed(crossinline block: () -> Unit) = block()

fun plain(block: () -> Unit) = block()

@Composable
fun Slot(content: @Composable () -> Unit) {}

@Composable
fun Lambdas(host: NavHostController, entry: NavBackStackEntry) {
    remember { inlined { host.getBackStackEntry("1") } }
    remember(entry) { inlined { host.getBackStackEntry("2") } }
    remember { crossed { host.getBackStackEntry("3") } }
    remember { plain { host.getBackStackEntry("4") } }
    remember { { host.getBackStackEntry("5") } }
    remember { object { val e = host.getBackStackEntry("6") } }
    remember { object { fun e() = host.getBackStackEntry("7") } }
    remember { host.run { getBackStackEntry("8") } }
    remember { mutableStateOf(host.getBackStackEntry("9")) }
    remember { val local = host.getBackStackEntry("10"); local }
    remember { fun local() = host.getBackStackEntry("11"); local() }
    remember { val f = { host.getBackStackEntry("12") }; f }
    remember label@{ host.getBackStackEntry("13") }
    remember(label@{ host.getBackStackEntry("14") })
    remember(@Suppress("x") { host.getBackStackEntry("15") })
    remember @Suppress("x") { host.getBackStackEntry("16") }
    remember(({ host.getBackStackEntry("17") }))
    remember(fun(): NavBackStackEntry { return host.getBackStackEntry("18") })
    remember(fun() = host.getBackStackEntry("19"))
    remember<NavBackStackEntry> { host.getBackStackEntry("20") }
    remember<NavBackStackEntry>(entry) { host.getBackStackEntry("21") }
    remember { host.getBackStackEntry("22") ?: entry }
    remember { null ?: host.getBackStackEntry("23") }
    remember { val (a) = listOf(host.getBackStackEntry("24")); a }
    remember { host.getBackStackEntry("25"); Unit }
    remember { return@remember host.getBackStackEntry("26") }
    remember(host.getBackStackEntry("27")) { 1 }
    remember(host.getBackStackEntry("28").id) { host.getBackStackEntry("29") }
    remember { try { host.getBackStackEntry("30") } catch (e: IllegalArgumentException) { null } }
    remember { "${host.getBackStackEntry("31")}" }
    rememberSaveable { host.getBackStackEntry("32").id }
    rememberSaveable(entry) { host.getBackStackEntry("33").id }
    Slot { remember { host.getBackStackEntry("34") } }
    val delegated by remember { mutableStateOf(host.getBackStackEntry("35")) }
    val delegated2 by remember(entry) { mutableStateOf(host.getBackStackEntry("36")) }
    val asKey = remember(remember { host.getBackStackEntry("37") }) { host.getBackStackEntry("38") }
}

fun notComposable(host: NavHostController, entry: NavBackStackEntry) {
    remember { host.getBackStackEntry("1") }
    remember(entry) { host.getBackStackEntry("2") }
    plain { remember { host.getBackStackEntry("3") } }
}

val property = remember { null as NavHostController }.getBackStackEntry("1")

class Members(val host: NavHostController) {
    val entry = remember { host.getBackStackEntry("1") }

    init {
        host.getBackStackEntry("2")
        remember { host.getBackStackEntry("3") }
    }
}
