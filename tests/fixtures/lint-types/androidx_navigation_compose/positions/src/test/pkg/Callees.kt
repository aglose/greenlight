package test.pkg.callees

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController

operator fun NavBackStackEntry.invoke() = 1
operator fun NavBackStackEntry.invoke(e: Any?) = 1
fun NavBackStackEntry.f(): (Any?) -> (Any?) -> NavBackStackEntry = TODO()
class Fun(val g: (Any?) -> Unit) { operator fun invoke(e: Any?) = g }
sealed interface S { object A : S; object B : S }

@Composable
fun Callees(n: NavController, u: Fun, s: S) {
    n.getBackStackEntry("1")()
    n.getBackStackEntry("2")(n.getBackStackEntry("3"))
    (n.getBackStackEntry("4"))()
    (n.getBackStackEntry("5"))(n.getBackStackEntry("6"))
    n.getBackStackEntry("7").f()(1)(2)
    n.getBackStackEntry("8").f()(n.getBackStackEntry("9"))(n.getBackStackEntry("10"))
    n.getBackStackEntry("11").f()(1).invoke(1)
    n.getBackStackEntry("12").invoke()
    u.g(n.getBackStackEntry("13"))
    u(n.getBackStackEntry("14"))
    u(n.getBackStackEntry("15"))(n.getBackStackEntry("16"))
    ;{ n.getBackStackEntry("17") }()
    ({ n.getBackStackEntry("18") })()
    ;{ x: Any? -> n.getBackStackEntry("19") }(n.getBackStackEntry("20"))
    (fun() { n.getBackStackEntry("21") })()
    val a = { n.getBackStackEntry("22") }()
    val b = remember { { n.getBackStackEntry("23") }() }
    (if (n.getBackStackEntry("24").id == "") u else u)(1)
    (u as? Fun ?: Fun { n.getBackStackEntry("25") })(1)
    n.getBackStackEntry("26").apply { }()
    n.getBackStackEntry("27").savedStateHandle.get<() -> Unit>("a")!!()
    listOf({ 1 })[n.getBackStackEntry("28").id.length]()
    @Suppress("x") n.getBackStackEntry("29")()
    with(n) { getBackStackEntry("30")() }
    n.getBackStackEntry("31")(1).toString()
    n.getBackStackEntry("32")(1).let { n.getBackStackEntry("33") }
    n.getBackStackEntry("34").let { it() }
}

@Composable
fun Guards(n: NavController, s: S, x: Any?) {
    val a = when (s) {
        is S.A if n.getBackStackEntry("1").id == "" && n.getBackStackEntry("2").id == "" -> n.getBackStackEntry("3")
        S.B if (n.getBackStackEntry("4").id == "") -> n.getBackStackEntry("5")
        else if x == null || n.getBackStackEntry("6").let { n.getBackStackEntry("7") }.id == "" -> 1
        else -> remember { when (x) { is String if n.getBackStackEntry("8").id == "" -> n.getBackStackEntry("9"); else -> null } }
    }
    n.getBackStackEntry("10")::id
    n.getBackStackEntry("11")::class
    n.getBackStackEntry("12")::class.java
    n.getBackStackEntry("13").savedStateHandle::keys.name
    n.getBackStackEntry("14").destination::class
    (n.getBackStackEntry("15"))::f
    n.getBackStackEntry("16")::f.invoke()
}
