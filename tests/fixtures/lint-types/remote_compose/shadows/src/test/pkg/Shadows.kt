package test.shadows

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import kotlin.properties.ReadOnlyProperty
import kotlin.reflect.KProperty

// What declares the name nearer, in the ways that apps do.

fun u(vararg a: Any?): Any = a
interface Shape { fun draw(m: RemoteModifier) }
open class Base(val a: Any) { open fun f(a: Any) {}; protected val inner = 1 }
class Prov { operator fun provideDelegate(a: Any?, p: KProperty<*>) = ReadOnlyProperty<Any?, Any> { _, _ -> 1 } }
data class Pair3(val first: Any, val second: Any)
sealed interface State { data object A : State; class B(val x: Any) : State }
inline fun <reified T> T.edit(f: T.(T) -> Unit): T { f(this); return this }
@Composable @RemoteComposable
fun Shadows(s: State, l: List<Pair3>, d: Density) {
    l.forEach { (LocalDensity, x) -> u(LocalDensity, x, LocalContext) }
    l.forEach { LocalContext -> u(LocalContext, LocalDensity) }
    l.map { u(it, LocalDensity) }.let { LocalDensity -> u(LocalDensity) }
    for ((LocalDensity, y) in l) u(LocalDensity, y, LocalContext)
    for (LocalContext in l) { u(LocalContext) }
    try { u() } catch (LocalDensity: Exception) { u(LocalDensity, LocalContext) }
    when (val LocalDensity = s) { is State.B -> u(LocalDensity.x, LocalContext); State.A -> u(LocalDensity) }
    when (s) { is State.B if LocalDensity == s.x -> u(LocalContext); else -> u() }
    val q by Prov()
    val LocalConfiguration by Prov()
    u(q, LocalConfiguration, LocalDensity)
    fun LocalDensity() = 1
    u(LocalDensity(), LocalDensity)
    fun inner(LocalDensity: Any, b: Any = LocalDensity) = u(LocalDensity, b, LocalContext)
    val f = fun(LocalContext: Any): Any { return u(LocalContext, LocalDensity) }
    class LocalContext { val v = LocalDensity; fun g() = LocalContext }
    with(d) { u(LocalDensity.current.density, density) }
    d.run { with(LocalDensity.current) { density.let { u(LocalContext) } } }
    d.edit { u(it, LocalDensity) }
    s.apply { u(this@apply, LocalDensity) }.also { u(LocalContext) }
    val o = object : Base(LocalDensity), Shape { override fun f(a: Any) { super.f(LocalContext); u(inner) }; override fun draw(m: RemoteModifier) { u(LocalDensity) } }
    lab@ for (i in 1..2) { if (i == 1) continue@lab; u(LocalDensity) }
    var LocalDensity: Any = LocalDensity
    LocalDensity = 1
    u(LocalDensity, o, f)
}
@Composable @RemoteComposable
fun <LocalDensity : Any> TypeNamed(a: LocalDensity, b: List<LocalDensity>) { u(a as LocalDensity, LocalDensity, b.filterIsInstance<LocalDensity>()) }
class Holder<T>(private val LocalContext: T) {
    @Composable @RemoteComposable fun f() { u(LocalContext, LocalDensity) }
    @Composable @RemoteComposable fun Holder<T>.g() { u(LocalContext, this.LocalContext, LocalDensity) }
    inner class In { @Composable @RemoteComposable fun h() { u(LocalContext, LocalDensity) } }
    class Nested { @Composable @RemoteComposable fun h() { u(LocalContext, LocalDensity) } }
    companion object { @Composable @RemoteComposable fun h() { u(LocalContext, LocalDensity) } }
}
class Sub(LocalDensity: Any, x: Any = 1) : Base(LocalDensity) {
    val y = LocalDensity
    @Composable @RemoteComposable override fun f(a: Any) { u(LocalDensity, x()) }
    fun x() = 1
    var z: Any = 1
        @Composable @RemoteComposable get() { field = LocalContext; return field }
        @Composable @RemoteComposable set(LocalDensity) { field = LocalDensity; u(LocalContext) }
}
@Composable @RemoteComposable tailrec fun Rec(n: Int, m: RemoteModifier = RemoteModifier) { if (n > 0) Rec(n - 1, m) else u(LocalDensity) }
@Composable @RemoteComposable suspend inline fun <reified T : RemoteModifier> Gen(crossinline f: (T) -> Unit, m: T) { f(m); u(LocalDensity) }
@Composable @RemoteComposable operator fun Shape.invoke(x: Int, m: RemoteModifier) = draw(m)
@Composable @RemoteComposable infix fun Shape.on(m: RemoteModifier) { u(LocalDensity) }
interface Api { @Composable @RemoteComposable fun Item(m: RemoteModifier); @Composable @RemoteComposable fun Item2(modifier: RemoteModifier, content: @Composable (RemoteModifier) -> Unit) { content(modifier); LocalContext } }
class ApiImpl : Api { @Composable @RemoteComposable override fun Item(m: RemoteModifier) = Unit; @Composable @RemoteComposable override fun Item2(modifier: RemoteModifier, content: @Composable (RemoteModifier) -> Unit) = super.Item2(modifier, content) }
