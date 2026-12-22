package test.pkg.casts

import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.ViewModelStoreOwner
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import kotlin.contracts.ExperimentalContracts
import kotlin.contracts.contract

@Composable
fun A(controller: NavController, owner: LifecycleOwner, c: Boolean) {
    if (owner !is NavBackStackEntry || c) return
    remember(owner) { controller.getBackStackEntry("a1") }
}

@Composable
fun B(controller: NavController, owner: LifecycleOwner, c: Boolean) {
    val casted = owner as? NavBackStackEntry
    if (casted != null) remember(owner) { controller.getBackStackEntry("b1") }
    remember(owner) { controller.getBackStackEntry("b2") }
    if ((owner as? NavBackStackEntry) != null) remember(owner) { controller.getBackStackEntry("b3") }
    (owner as? NavBackStackEntry)?.let { remember(owner) { controller.getBackStackEntry("b4") } }
    if (casted == null) return
    remember(owner) { controller.getBackStackEntry("b5") }
}

@Composable
fun C(controller: NavController, owner: LifecycleOwner, c: Boolean) {
    requireNotNull(owner as? NavBackStackEntry)
    remember(owner) { controller.getBackStackEntry("c1") }
}

@Composable
fun D(controller: NavController, owner: LifecycleOwner, c: Boolean) {
    when {
        owner is NavBackStackEntry -> remember(owner) { controller.getBackStackEntry("d1") }
        c -> remember(owner) { controller.getBackStackEntry("d2") }
    }
    when (owner) {
        !is NavBackStackEntry -> remember(owner) { controller.getBackStackEntry("d3") }
        else -> remember(owner) { controller.getBackStackEntry("d4") }
    }
    when (val o = owner) {
        is NavBackStackEntry -> { remember(o) { controller.getBackStackEntry("d5") }; remember(owner) { controller.getBackStackEntry("d6") } }
    }
    owner is NavBackStackEntry && remember(owner) { controller.getBackStackEntry("d7") }.id == ""
    owner !is NavBackStackEntry || remember(owner) { controller.getBackStackEntry("d8") }.id == ""
    if (!(owner is NavBackStackEntry)) remember(owner) { controller.getBackStackEntry("d9") } else remember(owner) { controller.getBackStackEntry("d10") }
    if ((owner is NavBackStackEntry) == true) remember(owner) { controller.getBackStackEntry("d11") }
    if (owner is NavBackStackEntry && c) remember(owner) { controller.getBackStackEntry("d12") }
    if (owner is NavBackStackEntry || c) remember(owner) { controller.getBackStackEntry("d13") }
}

@Composable
fun E(controller: NavController, owner: LifecycleOwner, c: Boolean) {
    check(c && owner is NavBackStackEntry) { "x" }
    remember(owner) { controller.getBackStackEntry("e1") }
}

@Composable
fun F(controller: NavController, owner: LifecycleOwner, c: Boolean) {
    run { owner as NavBackStackEntry }
    remember(owner) { controller.getBackStackEntry("f1") }
}

@Composable
fun G(controller: NavController, owner: LifecycleOwner, c: Boolean) {
    if (owner !is NavBackStackEntry) error("no")
    remember(owner) { controller.getBackStackEntry("g1") }
}

@Composable
fun H(controller: NavController, owner: LifecycleOwner, c: Boolean) {
    owner as? NavBackStackEntry ?: throw IllegalStateException()
    remember(owner) { controller.getBackStackEntry("h1") }
}

@Composable
fun I(controller: NavController, owner: LifecycleOwner, list: List<LifecycleOwner>) {
    for (o in list) {
        if (o !is NavBackStackEntry) continue
        remember(o) { controller.getBackStackEntry("i1") }
    }
    list.filterIsInstance<NavBackStackEntry>().forEach { remember(it) { controller.getBackStackEntry("i2") } }
    list.forEach {
        if (it !is NavBackStackEntry) return@forEach
        remember(it) { controller.getBackStackEntry("i3") }
    }
    val found = list.firstOrNull { it is NavBackStackEntry }
    remember(found) { controller.getBackStackEntry("i4") }
    val found2 = list.firstNotNullOf { it as? NavBackStackEntry }
    remember(found2) { controller.getBackStackEntry("i5") }
}

@Composable
fun J(controller: NavController, entry: NavBackStackEntry, maybe: NavBackStackEntry?, owner: LifecycleOwner, c: Boolean, n: Int) {
    remember(if (c) entry else owner) { controller.getBackStackEntry("j1") }
    remember(if (c) entry else null) { controller.getBackStackEntry("j2") }
    remember(if (c) entry else return) { controller.getBackStackEntry("j3") }
    remember(if (c) entry else TODO()) { controller.getBackStackEntry("j4") }
    remember(maybe ?: error("x")) { controller.getBackStackEntry("j5") }
    remember(maybe ?: throw Exception()) { controller.getBackStackEntry("j6") }
    remember(try { entry } finally { }) { controller.getBackStackEntry("j7") }
    remember(try { entry } catch (e: Exception) { throw e }) { controller.getBackStackEntry("j8") }
    remember(when (n) { 1 -> entry; 2 -> maybe; else -> throw Exception() }) { controller.getBackStackEntry("j9") }
    remember(when (n) { 1 -> entry; 2 -> "a"; else -> throw Exception() }) { controller.getBackStackEntry("j10") }
    remember(if (c) { "x"; entry } else { entry }) { controller.getBackStackEntry("j11") }
    remember(maybe?.apply { }) { controller.getBackStackEntry("j12") }
    remember(requireNotNull(maybe)) { controller.getBackStackEntry("j13") }
    remember(checkNotNull(maybe) { "x" }) { controller.getBackStackEntry("j14") }
    remember(maybe ?: owner) { controller.getBackStackEntry("j15") }
    remember(owner as? NavBackStackEntry ?: entry) { controller.getBackStackEntry("j16") }
    remember(entry as Any) { controller.getBackStackEntry("j17") }
    remember(entry as LifecycleOwner as NavBackStackEntry) { controller.getBackStackEntry("j18") }
    remember(controller.currentBackStackEntry?.id) { controller.getBackStackEntry("j19") }
    remember(run { val x = entry; x }) { controller.getBackStackEntry("j20") }
    remember(with(controller) { currentBackStackEntry }) { controller.getBackStackEntry("j21") }
    remember(lazy { entry }.value) { controller.getBackStackEntry("j22") }
    remember(arrayOf(entry)[0]) { controller.getBackStackEntry("j23") }
    remember(listOf(entry, maybe).last()) { controller.getBackStackEntry("j24") }
    remember(listOf(entry, owner).last()) { controller.getBackStackEntry("j25") }
    remember(mutableStateOf(entry).value) { controller.getBackStackEntry("j26") }
    remember(Pair(entry, 1).first) { controller.getBackStackEntry("j27") }
    remember((entry to 1).first) { controller.getBackStackEntry("j28") }
    remember(buildList { add(entry) }.first()) { controller.getBackStackEntry("j29") }
    remember(runCatching { entry }.getOrNull()) { controller.getBackStackEntry("j30") }
    remember(runCatching { entry }.getOrThrow()) { controller.getBackStackEntry("j31") }
    remember(sequenceOf(entry).first()) { controller.getBackStackEntry("j32") }
    remember(mapOf("a" to entry)["a"]) { controller.getBackStackEntry("j33") }
    remember(controller.visibleEntries.collectAsState().value.last()) { controller.getBackStackEntry("j34") }
    remember(controller.currentBackStackEntryFlow.collectAsState(initial = null).value) { controller.getBackStackEntry("j35") }
    remember(controller.currentBackStackEntryFlow.collectAsState(initial = entry).value) { controller.getBackStackEntry("j36") }
    remember(id(entry)) { controller.getBackStackEntry("j37") }
    remember(first(entry, owner)) { controller.getBackStackEntry("j38") }
    remember(maybe.orElse(entry)) { controller.getBackStackEntry("j39") }
}

fun <T> id(t: T): T = t
fun <T> first(a: T, b: T): T = a
fun <T : Any> T?.orElse(t: T): T = this ?: t

@Composable
fun K(controller: NavController, entry: NavBackStackEntry) {
    var state by remember { mutableStateOf(entry) }
    var state2 by remember { mutableStateOf<NavBackStackEntry?>(null) }
    var state3 by remember { mutableStateOf<Any?>(null) }
    val (value, set) = remember { mutableStateOf(entry) }
    val lazy by lazy { entry }
    remember(state) { controller.getBackStackEntry("k1") }
    remember(state2) { controller.getBackStackEntry("k2") }
    remember(state3) { controller.getBackStackEntry("k3") }
    remember(value) { controller.getBackStackEntry("k4") }
    remember(lazy) { controller.getBackStackEntry("k5") }
    if (state3 is NavBackStackEntry) remember(state3) { controller.getBackStackEntry("k6") }
    val s = state3
    if (s is NavBackStackEntry) remember(s) { controller.getBackStackEntry("k7") }
}

@Composable
fun L(controller: NavController, entry: NavBackStackEntry, any: Any) {
    var x: Any = entry
    remember(x) { controller.getBackStackEntry("l1") }
    x = "a"
    remember(x) { controller.getBackStackEntry("l2") }
    x = entry
    remember(x) { controller.getBackStackEntry("l3") }
    var y: Any? = null
    if (any is NavBackStackEntry) y = any
    remember(y) { controller.getBackStackEntry("l4") }
    val z: Any
    if (any is NavBackStackEntry) z = any else return
    remember(z) { controller.getBackStackEntry("l5") }
    while (x !is NavBackStackEntry) { x = any }
    remember(x) { controller.getBackStackEntry("l6") }
    val w: Any
    w = entry
    remember(w) { controller.getBackStackEntry("l7") }
    val v: Any = id(entry)
    remember(v) { controller.getBackStackEntry("l8") }
}

@OptIn(ExperimentalContracts::class)
fun notEntry(any: Any?): Boolean {
    contract { returns(false) implies (any is NavBackStackEntry) }
    return any !is NavBackStackEntry
}

@OptIn(ExperimentalContracts::class)
fun assertEntry(any: Any?) {
    contract { returns() implies (any is NavBackStackEntry) }
    check(any is NavBackStackEntry)
}

@OptIn(ExperimentalContracts::class)
fun Any?.isEntry(): Boolean {
    contract { returns(true) implies (this@isEntry is NavBackStackEntry) }
    return this is NavBackStackEntry
}

@Composable
fun M(controller: NavController, a: Any, b: Any, c: Any, d: Any) {
    if (notEntry(a)) return
    remember(a) { controller.getBackStackEntry("m1") }
    assertEntry(b)
    remember(b) { controller.getBackStackEntry("m2") }
    if (c.isEntry()) remember(c) { controller.getBackStackEntry("m3") }
    if (!d.isEntry()) return
    remember(d) { controller.getBackStackEntry("m4") }
}

@Composable
fun Any.N(controller: NavController) {
    if (this is NavBackStackEntry) remember(this) { controller.getBackStackEntry("n1") }
    if (this !is NavBackStackEntry) return
    remember(this) { controller.getBackStackEntry("n2") }
    remember(this@N) { controller.getBackStackEntry("n3") }
    controller.apply { remember(this@N) { getBackStackEntry("n4") } }
}

@Composable
fun O(controller: NavController, entry: NavBackStackEntry, a: Any, b: LifecycleOwner, c: LifecycleOwner) {
    if (a == entry) remember(a) { controller.getBackStackEntry("o1") }
    if (a === entry) remember(a) { controller.getBackStackEntry("o2") }
    if (entry === a) remember(a) { controller.getBackStackEntry("o3") }
    when (a) { entry -> remember(a) { controller.getBackStackEntry("o4") } }
    if (b !== entry) return
    remember(b) { controller.getBackStackEntry("o5") }
    val alias = c
    if (c is NavBackStackEntry) remember(alias) { controller.getBackStackEntry("o6") }
    if (alias is NavBackStackEntry) remember(c) { controller.getBackStackEntry("o7") }
}

interface Screen { val owner: Any }
class Impl(override val owner: NavBackStackEntry) : Screen
class Impl2(override val owner: String) : Screen

@Composable
fun P(controller: NavController, screen: Screen, impl: Impl) {
    remember(screen.owner) { controller.getBackStackEntry("p1") }
    remember(impl.owner) { controller.getBackStackEntry("p2") }
    if (screen is Impl) remember(screen.owner) { controller.getBackStackEntry("p3") }
    if (screen is Impl2) remember(screen.owner) { controller.getBackStackEntry("p4") }
    remember((screen as? Impl)?.owner) { controller.getBackStackEntry("p5") }
    screen as Impl
    remember(screen.owner) { controller.getBackStackEntry("p6") }
}

open class Generic<T>(val value: T) { open fun get(): T = value }
class GenericEntry(e: NavBackStackEntry) : Generic<NavBackStackEntry>(e)
class GenericString(e: String) : Generic<String>(e)
typealias EntryBox = Generic<NavBackStackEntry>
typealias Id<T> = T

@Composable
fun Q(controller: NavController, a: GenericEntry, b: GenericString, c: EntryBox, d: Id<NavBackStackEntry>, e: Generic<in NavBackStackEntry>, f: () -> NavBackStackEntry, g: NavBackStackEntry.() -> NavBackStackEntry) {
    remember(a.value) { controller.getBackStackEntry("q1") }
    remember(a.get()) { controller.getBackStackEntry("q2") }
    remember(b.value) { controller.getBackStackEntry("q3") }
    remember(c.value) { controller.getBackStackEntry("q4") }
    remember(d) { controller.getBackStackEntry("q5") }
    remember(e.value) { controller.getBackStackEntry("q6") }
    remember(f()) { controller.getBackStackEntry("q7") }
    remember(a.value.g()) { controller.getBackStackEntry("q8") }
    remember(f.invoke()) { controller.getBackStackEntry("q9") }
    remember(f) { controller.getBackStackEntry("q10") }
    remember(a.value.savedStateHandle.get<NavBackStackEntry>("x")) { controller.getBackStackEntry("q11") }
    remember(a.value.savedStateHandle.get<String>("x")) { controller.getBackStackEntry("q12") }
}

@Composable
fun R(controller: NavController, owner: ViewModelStoreOwner) {
    try { owner as NavBackStackEntry } catch (e: Exception) { return }
    remember(owner) { controller.getBackStackEntry("r1") }
}

@Composable
fun S(controller: NavController, owner: ViewModelStoreOwner) {
    try { owner as NavBackStackEntry } finally { }
    remember(owner) { controller.getBackStackEntry("s1") }
}

@Composable
fun T(controller: NavController, owner: ViewModelStoreOwner, c: Boolean) {
    if (c) { owner as NavBackStackEntry } else { check(owner is NavBackStackEntry) }
    remember(owner) { controller.getBackStackEntry("t1") }
}

@Composable
fun U(controller: NavController, owner: ViewModelStoreOwner, c: Boolean) {
    when { c -> return; owner !is NavBackStackEntry -> return }
    remember(owner) { controller.getBackStackEntry("u1") }
}

@Composable
fun V(controller: NavController, owner: ViewModelStoreOwner, c: Boolean) {
    val x = if (owner is NavBackStackEntry) owner else return
    remember(owner) { controller.getBackStackEntry("v1") }
    remember(x) { controller.getBackStackEntry("v2") }
}

@Composable
fun W(controller: NavController, owner: ViewModelStoreOwner, c: Boolean) {
    do { if (c) break } while (owner !is NavBackStackEntry)
    remember(owner) { controller.getBackStackEntry("w1") }
}

@Composable
fun X(controller: NavController, owner: ViewModelStoreOwner, c: Boolean) {
    do { } while (owner !is NavBackStackEntry)
    remember(owner) { controller.getBackStackEntry("x1") }
}

@Composable
fun Y(controller: NavController, owner: ViewModelStoreOwner?, c: Boolean) {
    val isNot = owner !is NavBackStackEntry
    if (isNot) return
    remember(owner) { controller.getBackStackEntry("y1") }
}

@Composable
fun Z(controller: NavController, owner: ViewModelStoreOwner?, c: Boolean) {
    listOf(1).forEach { owner as NavBackStackEntry }
    remember(owner) { controller.getBackStackEntry("z1") }
    owner?.let { it as NavBackStackEntry }
    remember(owner) { controller.getBackStackEntry("z2") }
    (owner as NavBackStackEntry).id
    remember(owner) { controller.getBackStackEntry("z3") }
}
