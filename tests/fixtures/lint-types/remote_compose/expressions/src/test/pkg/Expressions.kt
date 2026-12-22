package test.expressions

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity

// A name counts wherever an expression can be, also where the code never runs.

fun use(vararg any: Any?): Any = any
class Outer(val x: Int) { class Inner; companion object { val y = 1 } ; operator fun invoke(a: Any) = a }
object Obj { val f: (Any) -> Any = { it } ; operator fun get(a: Any) = a }
@DslMarker annotation class Dsl
@Dsl class Tag { fun tag(f: Tag.() -> Unit) {}; operator fun String.unaryPlus() {}; infix fun String.to2(a: Any) {} }
fun html(f: Tag.() -> Unit) {}
inline fun <T> T.ap(f: T.() -> Unit): T = this
suspend fun sus(a: Any) = a
@Composable @RemoteComposable
fun Misc(any: Any, vararg rest: Any, f: suspend (Any) -> Unit = { use(LocalDensity) }): Unit = with(any) {
    html { tag { +"$LocalDensity"; "a" to2 LocalDensity } }
    Obj[LocalDensity]
    Obj.f(LocalDensity)
    Outer(1)(LocalDensity)
    Outer(1).invoke(LocalDensity)
    use(*rest, LocalDensity)
    use(*arrayOf(LocalDensity))
    use(any = *arrayOf(LocalDensity))
    val a = any as? LocalDensity ?: LocalDensity
    val b = LocalDensity as Any as Any
    val c = -(LocalDensity.hashCode())
    val d = LocalDensity..LocalContext
    val e = LocalDensity ..< LocalContext
    val g = !(LocalDensity == LocalContext)
    val h = if (LocalDensity is Any) else LocalContext
    val i = "${"${LocalDensity}"}"
    val j = listOf(1, 2,).map { LocalDensity; }
    val k = object { val l = LocalDensity; fun m() = object { val n = LocalContext } }
    val o: Any = LocalDensity
    val (p, q) = listOf(LocalDensity, LocalContext)
    var r: Any = 1; r = r.let { LocalDensity }.also { LocalContext }
    while (true) { if (LocalDensity == 1) break else continue }
    do { LocalDensity } while (LocalDensity == 1)
    for (s in listOf(LocalDensity)) { }
    return@with
    LocalDensity
}
@Composable @RemoteComposable
fun Unreachable(): Any { return 1; LocalDensity; if (false) LocalDensity; while (false) { LocalDensity } ; throw Exception(); LocalDensity }
@Composable @RemoteComposable
fun Deep(a: Any) { if (a == 1) { if (a == 2) { when { a == 3 -> { try { run { run { { LocalDensity } } } } finally { LocalContext } } } } } }
@Composable @RemoteComposable fun NoBody()
@Composable @RemoteComposable fun Str() = """
  $LocalDensity é ${LocalContext} 漢字 $LocalDensity
	$LocalDensity"""
@Composable @RemoteComposable fun Lbl() { a@{ LocalDensity }; b@ run { LocalDensity }; c@ for (x in 1..2) LocalDensity; use(d@ LocalDensity) }
@Composable @RemoteComposable fun Ref() { use(LocalDensity::current, LocalDensity::class, LocalDensity::class.java, ::LocalDensity, Outer::x, (LocalDensity)::toString, LocalDensity?::toString) }
@Composable @RemoteComposable fun Sup(m: RemoteModifier) { @Suppress("RemoteCompositionLocalUsage") run { LocalDensity }; @Suppress("RemoteCompositionLocalUsage") if (true) LocalDensity; use(@Suppress("RemoteCompositionLocalUsage") LocalDensity, LocalDensity); @Suppress("RemoteCompositionLocalUsage") fun a() = LocalDensity
  @Suppress("RemoteCompositionLocalUsage") class B { val x = LocalDensity }; //noinspection RemoteCompositionLocalUsage
  use(LocalDensity)
  use(LocalDensity) //noinspection RemoteCompositionLocalUsage
  use(LocalDensity)
  use(
    //noinspection RemoteCompositionLocalUsage,Other
    LocalDensity,
    LocalDensity)
  /* noinspection RemoteCompositionLocalUsage */
  LocalDensity
}
@Composable @RemoteComposable fun Nul(a: Any?) { a ?: LocalDensity; LocalDensity ?: a; a?.let { LocalDensity } ?: LocalContext ?: LocalDensity; a!!.equals(LocalDensity); (LocalDensity ?: LocalContext).hashCode(); use(a ?: LocalDensity ?: return) }
@Composable @RemoteComposable fun Whn(a: Any?) { when (LocalDensity) { }; when (a) { }; when { }; when (a) { LocalDensity, LocalContext -> { } else -> LocalDensity }; val b = when (val x = LocalDensity) { LocalContext -> x; else -> LocalDensity }; when (a) { is String -> LocalDensity; in listOf(LocalDensity) -> LocalContext; !in listOf(LocalDensity) -> 1; } }
