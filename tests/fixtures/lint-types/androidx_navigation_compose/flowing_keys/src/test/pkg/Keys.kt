package test.pkg

import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.ViewModelStoreOwner
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import kotlin.contracts.ExperimentalContracts
import kotlin.contracts.contract

class Box<T>(val value: T, var changing: T)

@OptIn(ExperimentalContracts::class)
fun isEntry(any: Any?): Boolean {
    contract { returns(true) implies (any is NavBackStackEntry) }
    return any is NavBackStackEntry
}

@Composable
fun NavBackStackEntry.Receiver(controller: NavController, other: NavBackStackEntry, name: String) {
    remember(this) { controller.getBackStackEntry("1") }
    remember(this@Receiver) { controller.getBackStackEntry("2") }
    with(other) { remember(this) { controller.getBackStackEntry("3") } }
    name.run { remember(this) { controller.getBackStackEntry("4") } }
    other.apply { remember(this) { controller.getBackStackEntry("5") } }
    controller.apply { remember(this) { getBackStackEntry("6") } }
}

@Composable
fun Lambdas(controller: NavController, entry: NavBackStackEntry, entries: List<NavBackStackEntry>, names: List<String>, map: Map<String, NavBackStackEntry>) {
    remember({ controller.getBackStackEntry("1") }) { 1 }
    remember("a", "b", "c", "d", { controller.getBackStackEntry("2") }) { 1 }
    remember(entry, { controller.getBackStackEntry("3") }) { 1 }
    entries.forEach { remember(it) { controller.getBackStackEntry("4") } }
    entries.forEach { e -> remember(e) { controller.getBackStackEntry("5") } }
    names.forEach { remember(it) { controller.getBackStackEntry("6") } }
    for (e in entries) remember(e) { controller.getBackStackEntry("7") }
    for (e in names) remember(e) { controller.getBackStackEntry("8") }
    for ((n, e) in map) {
        remember(n) { controller.getBackStackEntry("9") }
        remember(e) { controller.getBackStackEntry("10") }
    }
    entry.let { e -> remember(e) { controller.getBackStackEntry("11") } }
    entry.also { remember(it) { controller.getBackStackEntry("12") } }
    key(entry) { remember { controller.getBackStackEntry("13") } }
    names.map { entry }.forEach { remember(it) { controller.getBackStackEntry("14") } }
    entries.map { it.id }.forEach { remember(it) { controller.getBackStackEntry("15") } }
    remember(map["a"]) { controller.getBackStackEntry("16") }
    remember(map.getValue("a")) { controller.getBackStackEntry("17") }
    remember(map.values) { controller.getBackStackEntry("18") }
    remember(entry.takeIf { true }) { controller.getBackStackEntry("19") }
    remember(entry.apply { }) { controller.getBackStackEntry("20") }
    remember(run { entry }) { controller.getBackStackEntry("21") }
    remember(when { names.isEmpty() -> entry; else -> null }) { controller.getBackStackEntry("22") }
    remember(try { entry } catch (e: Exception) { null }) { controller.getBackStackEntry("23") }
    remember(remember(entry) { entry }) { controller.getBackStackEntry("24") }
    remember(remember(entry) { entry.id }) { controller.getBackStackEntry("25") }
}

@Composable
fun Generic(controller: NavController, box: Box<NavBackStackEntry>, star: Box<*>, out: Box<out NavBackStackEntry>, text: Box<String>) {
    remember(box.value) { controller.getBackStackEntry("1") }
    remember(box.changing) { controller.getBackStackEntry("2") }
    remember(star.value) { controller.getBackStackEntry("3") }
    remember(out.value) { controller.getBackStackEntry("4") }
    remember(text.value) { controller.getBackStackEntry("5") }
    remember(text) { controller.getBackStackEntry("6") }
    remember(Box(1, 2).value) { controller.getBackStackEntry("7") }
}

@Composable
fun Casts(controller: NavController, any: Any?, second: Any?, third: Any?, fourth: Any?, fifth: Any?, owner: LifecycleOwner, entry: NavBackStackEntry, box: Box<Any?>) {
    when (any) {
        is NavBackStackEntry -> remember(any) { controller.getBackStackEntry("1") }
        is String -> remember(any) { controller.getBackStackEntry("2") }
        else -> remember(any) { controller.getBackStackEntry("3") }
    }
    if (any == null || any !is NavBackStackEntry) return
    remember(any) { controller.getBackStackEntry("4") }
    second as NavBackStackEntry
    remember(second) { controller.getBackStackEntry("5") }
    require(third is NavBackStackEntry)
    remember(third) { controller.getBackStackEntry("6") }
    if (isEntry(fourth)) remember(fourth) { controller.getBackStackEntry("7") }
    if (isEntry(fourth)) else remember(fourth) { controller.getBackStackEntry("8") }
    if (owner === entry) remember(owner) { controller.getBackStackEntry("9") }
    if (owner == entry) remember(owner) { controller.getBackStackEntry("10") }
    val typed: LifecycleOwner = entry
    remember(typed) { controller.getBackStackEntry("11") }
    var changing: ViewModelStoreOwner? = null
    changing = entry
    remember(changing) { controller.getBackStackEntry("12") }
    if (box.value is NavBackStackEntry) remember(box.value) { controller.getBackStackEntry("13") }
    if (box.changing is NavBackStackEntry) remember(box.changing) { controller.getBackStackEntry("14") }
    val check = fifth is NavBackStackEntry
    if (check) remember(fifth) { controller.getBackStackEntry("15") }
    val elvis = fifth as? NavBackStackEntry ?: return
    remember(elvis) { controller.getBackStackEntry("16") }
    remember(fifth) { controller.getBackStackEntry("17") }
}

class Owner(val owner: LifecycleOwner, val controller: NavController) {
    @Composable
    fun Content() {
        remember(owner) { controller.getBackStackEntry("1") }
        if (owner is NavBackStackEntry) remember(owner) { controller.getBackStackEntry("2") }
        if (this.owner is NavBackStackEntry) remember(owner) { controller.getBackStackEntry("3") }
        remember(this) { controller.getBackStackEntry("4") }
    }
}
