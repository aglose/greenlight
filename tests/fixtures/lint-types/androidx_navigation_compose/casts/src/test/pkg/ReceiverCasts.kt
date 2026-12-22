package test.pkg.receivers

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.lifecycle.LifecycleOwner
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController

@Composable fun A(n: NavController, o: Any?) { (o as? NavBackStackEntry)?.destination ?: return; remember(o) { n.getBackStackEntry("a") } }
@Composable fun B(n: NavController, o: Any?) { if ((o as? NavBackStackEntry)?.id == "a") remember(o) { n.getBackStackEntry("b") } }
@Composable fun C(n: NavController, o: Any?) { if ((o as? NavBackStackEntry)?.id != null) remember(o) { n.getBackStackEntry("c") } }
@Composable fun D(n: NavController, o: Any?) { val id = (o as? NavBackStackEntry)?.id; if (id != null) remember(o) { n.getBackStackEntry("d") } }
@Composable fun E(n: NavController, o: Any?) { o is NavBackStackEntry || return; remember(o) { n.getBackStackEntry("e") } }
@Composable fun F(n: NavController, o: Any?) { o is NavBackStackEntry || error("x"); remember(o) { n.getBackStackEntry("f") } }
@Composable fun G(n: NavController, o: Any?) { if (o is NavBackStackEntry) { } else return; remember(o) { n.getBackStackEntry("g") } }
@Composable fun H(n: NavController, o: Any?, c: Boolean) { val ok = o is NavBackStackEntry && c; if (!ok) return; remember(o) { n.getBackStackEntry("h") } }
@Composable fun I(n: NavController, o: Any?, c: Boolean) { if (!(o is NavBackStackEntry && c)) return; remember(o) { n.getBackStackEntry("i") } }
@Composable fun J(n: NavController, o: Any?, c: Boolean) { if (c) require(o is NavBackStackEntry) else return; remember(o) { n.getBackStackEntry("j") } }
@Composable fun K(n: NavController, o: Any?) { when (o) { is NavBackStackEntry -> Unit; else -> return }; remember(o) { n.getBackStackEntry("k") } }
@Composable fun L(n: NavController, o: Any?) { o?.run { this as NavBackStackEntry; remember(this) { n.getBackStackEntry("l") } } }
@Composable fun M(n: NavController, o: Any?) { with(o) { if (this is NavBackStackEntry) remember(this) { n.getBackStackEntry("m") } } }
@Composable fun N(n: NavController, o: Any?) { with(o) { if (this is NavBackStackEntry) remember(o) { n.getBackStackEntry("n") } } }
@Composable fun O(n: NavController, o: Any?) { o?.let { if (it is NavBackStackEntry) remember(o) { n.getBackStackEntry("o") } } }
@Composable fun P(n: NavController, o: Any?) { runCatching { o as NavBackStackEntry }; remember(o) { n.getBackStackEntry("p") } }
@Composable fun Q(n: NavController, o: Any?) { when (o) { is NavBackStackEntry, is String -> remember(o) { n.getBackStackEntry("q") } } }
@Composable fun R(n: NavController, o: Any?) { if (o is NavBackStackEntry == false) return; remember(o) { n.getBackStackEntry("r") } }
@Composable fun S(n: NavController, o: Any?) { if (o is LifecycleOwner && o is NavBackStackEntry) remember(o) { n.getBackStackEntry("s") } }
@Composable fun T(n: NavController, o: Any?) { if (o is NavBackStackEntry && o is LifecycleOwner) remember(o) { n.getBackStackEntry("t") } }
@Composable fun U(n: NavController, o: Any?, e: NavBackStackEntry) { if (o != e) return; remember(o) { n.getBackStackEntry("u") } }
@Composable fun V(n: NavController, o: Any?) { var x = o; if (x is NavBackStackEntry) { remember(x) { n.getBackStackEntry("v1") }; x = 1; remember(x) { n.getBackStackEntry("v2") } } }
@Composable fun W(n: NavController, o: Any?) { var x = o; if (x is NavBackStackEntry) { val f = { x = 1 }; remember(x) { n.getBackStackEntry("w") } } }
@Composable fun X(n: NavController, o: Any?) { val x = o ?: return; if (x !is NavBackStackEntry) return; remember(o) { n.getBackStackEntry("x1") }; remember(x) { n.getBackStackEntry("x2") } }
@Composable fun Y(n: NavController, o: Any?) { listOf(1).forEach { if (o !is NavBackStackEntry) return@forEach; remember(o) { n.getBackStackEntry("y") } } }
@Composable fun Z(n: NavController, o: Any?) { val b = when { o is NavBackStackEntry -> true; else -> false }; if (b) remember(o) { n.getBackStackEntry("z") } }

interface Screen { val owner: Any? }
class Impl(override val owner: NavBackStackEntry) : Screen
@Composable fun Screen.Smart(n: NavController) { if (this is Impl) remember(owner) { n.getBackStackEntry("1") } }
@Composable fun Screen.Smart2(n: NavController) { if (this !is Impl) return; remember(owner) { n.getBackStackEntry("2") }; remember(this.owner) { n.getBackStackEntry("3") } }
@Composable fun Smart3(n: NavController, s: Screen) { with(s) { if (this is Impl) remember(owner) { n.getBackStackEntry("4") } } }
sealed class State { data class Ok(val e: NavBackStackEntry) : State(); data class Bad(val e: String) : State(); object None : State() }
@Composable fun Smart4(n: NavController, s: State) {
    when (s) { is State.Ok -> remember(s.e) { n.getBackStackEntry("5") }; is State.Bad -> remember(s.e) { n.getBackStackEntry("6") }; State.None -> remember(s) { n.getBackStackEntry("7") } }
    val (e) = (s as? State.Ok) ?: return
    remember(e) { n.getBackStackEntry("8") }
}

@Composable
fun Infer(n: NavController, e: NavBackStackEntry, m: NavBackStackEntry?, es: List<NavBackStackEntry>, map: MutableMap<String, NavBackStackEntry>, o: LifecycleOwner) {
    remember(listOfNotNull(m).first()) { n.getBackStackEntry("1") }
    remember(es.maxByOrNull { it.id }) { n.getBackStackEntry("2") }
    remember(es.associateBy { it.id }.values.first()) { n.getBackStackEntry("3") }
    remember(es.fold(e) { a, b -> b }) { n.getBackStackEntry("4") }
    remember(es.asReversed()[0]) { n.getBackStackEntry("5") }
    remember(es.toTypedArray()[0]) { n.getBackStackEntry("6") }
    remember(es.component1()) { n.getBackStackEntry("7") }
    remember(es.find { true }) { n.getBackStackEntry("8") }
    remember(es.getOrNull(0)) { n.getBackStackEntry("9") }
    remember(es.getOrElse(0) { e }) { n.getBackStackEntry("10") }
    remember(map.entries.first().value) { n.getBackStackEntry("11") }
    remember(map.getOrPut("a") { e }) { n.getBackStackEntry("12") }
    remember(map.toList().first().second) { n.getBackStackEntry("13") }
    remember(es.reduce { a, b -> a }) { n.getBackStackEntry("14") }
    remember(es.zip(es).first().first) { n.getBackStackEntry("15") }
    remember(es.map { it }.last()) { n.getBackStackEntry("16") }
    remember(es.mapNotNull { it.destination.route?.let { r -> n.getBackStackEntry(r) } }.last()) { n.getBackStackEntry("17") }
    remember(es.flatMap { listOf(it) }.last()) { n.getBackStackEntry("18") }
    remember((es + e).last()) { n.getBackStackEntry("19") }
    remember((es + o).last()) { n.getBackStackEntry("20") }
    remember(es.iterator().next()) { n.getBackStackEntry("21") }
    remember(e.also { }.let { x -> x }) { n.getBackStackEntry("22") }
    remember(Triple(1, e, 2).second) { n.getBackStackEntry("23") }
    remember(Triple(1, e, 2).copy(second = 1).second) { n.getBackStackEntry("24") }
    remember(object { val x = e }.x) { n.getBackStackEntry("25") }
    remember(if (m == null) e else m) { n.getBackStackEntry("26") }
    remember(es.lastOrNull() ?: e) { n.getBackStackEntry("27") }
    remember(es.getOrElse(0) { o }) { n.getBackStackEntry("28") }
    remember(listOf(e) + listOf(o)) { n.getBackStackEntry("29") }
    remember(arrayOf<LifecycleOwner>(e)[0]) { n.getBackStackEntry("30") }
    remember((o as? NavBackStackEntry) ?: e) { n.getBackStackEntry("31") }
    remember(es.minWithOrNull(compareBy { it.id })) { n.getBackStackEntry("32") }
    remember(e.takeUnless { false }?.apply { }) { n.getBackStackEntry("33") }
    remember(when (val x = o) { is NavBackStackEntry -> x; else -> e }) { n.getBackStackEntry("34") }
    remember(when { o is NavBackStackEntry -> o; else -> e }) { n.getBackStackEntry("35") }
    remember(if (o is NavBackStackEntry) o else null) { n.getBackStackEntry("36") }
    for ((i, x) in es.withIndex()) { remember(x) { n.getBackStackEntry("37") }; remember(i) { n.getBackStackEntry("38") } }
    es.forEachIndexed { i, x -> remember(x) { n.getBackStackEntry("39") }; remember(i) { n.getBackStackEntry("40") } }
    map.forEach { (k, v) -> remember(v) { n.getBackStackEntry("41") }; remember(k) { n.getBackStackEntry("42") } }
    map.forEach { k -> remember(k.value) { n.getBackStackEntry("43") }; remember(k.key) { n.getBackStackEntry("44") } }
    for (x in es.indices) remember(es[x]) { n.getBackStackEntry("45") }
    for (x in map) remember(x.value) { n.getBackStackEntry("46") }
    es.groupBy { it.id }.forEach { (k, v) -> remember(v.first()) { n.getBackStackEntry("47") } }
}
