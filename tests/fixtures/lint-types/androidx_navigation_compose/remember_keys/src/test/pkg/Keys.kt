package test.pkg

import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.ViewModelStoreOwner
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavHostController
import androidx.navigation.compose.currentBackStackEntryAsState

typealias Entry = NavBackStackEntry

class Holder(val entry: NavBackStackEntry, val nullable: NavBackStackEntry?) {
    fun entry() = entry
    val inferred = entry
}

val topLevel: NavBackStackEntry get() = TODO()

@Composable
fun Types(host: NavHostController, entry: NavBackStackEntry, maybe: NavBackStackEntry?, alias: Entry, aliasMaybe: Entry?, holder: Holder, entries: List<NavBackStackEntry>) {
    remember(entry) { host.getBackStackEntry("01") }
    remember(maybe) { host.getBackStackEntry("02") }
    remember(alias) { host.getBackStackEntry("03") }
    remember(aliasMaybe) { host.getBackStackEntry("04") }
    remember(holder.entry) { host.getBackStackEntry("05") }
    remember(holder.nullable) { host.getBackStackEntry("06") }
    remember(holder.entry()) { host.getBackStackEntry("07") }
    remember(holder.inferred) { host.getBackStackEntry("08") }
    remember(topLevel) { host.getBackStackEntry("09") }
    remember(entries) { host.getBackStackEntry("10") }
    remember(entries[0]) { host.getBackStackEntry("11") }
    remember(entries.first()) { host.getBackStackEntry("12") }
    remember(entries.firstOrNull()) { host.getBackStackEntry("13") }
    remember(host.currentBackStackEntry) { host.getBackStackEntry("14") }
    remember(host.previousBackStackEntry!!) { host.getBackStackEntry("15") }
    remember(holder) { host.getBackStackEntry("16") }
    remember(host) { host.getBackStackEntry("17") }
    remember("test") { host.getBackStackEntry("18") }
    remember(1) { host.getBackStackEntry("19") }
    remember(null) { host.getBackStackEntry("20") }
    remember(true) { host.getBackStackEntry("21") }
    remember(Unit) { host.getBackStackEntry("22") }
    remember(entry.id) { host.getBackStackEntry("23") }
    remember(entry.destination.route) { host.getBackStackEntry("24") }
    remember(entry.lifecycle) { host.getBackStackEntry("25") }
    remember(listOf(entry)) { host.getBackStackEntry("26") }
    remember(entry to 1) { host.getBackStackEntry("27") }
    remember("$entry") { host.getBackStackEntry("28") }
    remember(entry == maybe) { host.getBackStackEntry("29") }
    remember(NavBackStackEntry::class) { host.getBackStackEntry("30") }
    remember((entry)) { host.getBackStackEntry("31") }
    remember(maybe ?: entry) { host.getBackStackEntry("32") }
    remember(entry as LifecycleOwner) { host.getBackStackEntry("33") }
    remember(if (maybe != null) maybe else entry) { host.getBackStackEntry("34") }
    remember({ entry }) { host.getBackStackEntry("35") }
    remember(entry.let { it }) { host.getBackStackEntry("36") }
}

@Composable
fun States(host: NavHostController) {
    val current by host.currentBackStackEntryAsState()
    val state = host.currentBackStackEntryAsState()
    val inferred = host.currentBackStackEntry
    val previous = host.previousBackStackEntry ?: return
    val local: NavBackStackEntry
    local = previous
    var moving: NavBackStackEntry? = null
    remember(current) { host.getBackStackEntry("01") }
    remember(state) { host.getBackStackEntry("02") }
    remember(state.value) { host.getBackStackEntry("03") }
    remember(inferred) { host.getBackStackEntry("04") }
    remember(previous) { host.getBackStackEntry("05") }
    remember(local) { host.getBackStackEntry("06") }
    remember(moving) { host.getBackStackEntry("07") }
    remember(current?.destination) { host.getBackStackEntry("08") }
    remember(current!!) { host.getBackStackEntry("09") }
}

@Composable
fun Counts(host: NavHostController, entry: NavBackStackEntry, vararg entries: NavBackStackEntry) {
    remember("a", entry) { host.getBackStackEntry("1") }
    remember(entry, "a") { host.getBackStackEntry("2") }
    remember("a", "b", entry) { host.getBackStackEntry("3") }
    remember("a", "b", "c", entry) { host.getBackStackEntry("4") }
    remember("a", "b", "c", "d", entry) { host.getBackStackEntry("5") }
    remember("a", "b", "c", "d") { host.getBackStackEntry("6") }
    remember("a", "b") { host.getBackStackEntry("7") }
    remember(*entries) { host.getBackStackEntry("8") }
    remember("a", *arrayOf(entry)) { host.getBackStackEntry("9") }
    remember(*arrayOf("a"), entry) { host.getBackStackEntry("10") }
    remember(key1 = entry) { host.getBackStackEntry("11") }
    remember(key1 = "a", key2 = entry) { host.getBackStackEntry("12") }
    remember(calculation = { host.getBackStackEntry("13") }, key1 = entry)
    remember(calculation = { host.getBackStackEntry("14") }, key1 = "a")
    remember(entry, { host.getBackStackEntry("15") })
    remember(keys = arrayOf(entry)) { host.getBackStackEntry("16") }
}

@Composable
fun SmartCasts(host: NavHostController, any: Any?, owner: LifecycleOwner, store: ViewModelStoreOwner?) {
    remember(any) { host.getBackStackEntry("1") }
    remember(owner) { host.getBackStackEntry("2") }
    remember(store) { host.getBackStackEntry("3") }
    if (any is NavBackStackEntry) remember(any) { host.getBackStackEntry("4") }
    if (owner is NavBackStackEntry) {
        remember(owner) { host.getBackStackEntry("5") }
    }
    if (store !is NavBackStackEntry) return
    remember(store) { host.getBackStackEntry("6") }
    remember(owner as NavBackStackEntry) { host.getBackStackEntry("7") }
    remember(owner) { host.getBackStackEntry("8") }
    remember(any as? NavBackStackEntry) { host.getBackStackEntry("9") }
    val copy = any
    if (any is NavBackStackEntry) {
        remember(copy) { host.getBackStackEntry("10") }
    }
    val copied = store
    remember(copied) { host.getBackStackEntry("11") }
}

@Composable
fun <T : NavBackStackEntry, U> TypeParameters(host: NavHostController, t: T, u: U) {
    remember(t) { host.getBackStackEntry("1") }
    remember(u) { host.getBackStackEntry("2") }
}
