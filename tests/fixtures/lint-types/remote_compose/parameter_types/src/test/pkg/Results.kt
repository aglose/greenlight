package test.results

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.key
import androidx.compose.runtime.remember

// Whether an expression body gives `Unit`.

@Composable @RemoteComposable fun D(modifier: RemoteModifier) {}
fun <T> id(f: () -> T): T = f()
fun <T> same(t: T): T = t
fun over(a: Int) = 1
fun over(a: String) {}
var x = 1
@Composable @RemoteComposable fun R1(m: RemoteModifier, f: Boolean) = run { if (f) D(m) }
@Composable @RemoteComposable fun R2(m: RemoteModifier, f: Boolean) = run { val y = 1 }
@Composable @RemoteComposable fun R3(m: RemoteModifier, f: Boolean) = run { x = 1 }
@Composable @RemoteComposable fun R4(m: RemoteModifier, f: Boolean) = run { }
@Composable @RemoteComposable fun R5(m: RemoteModifier, f: Boolean) = run { while (f) { } }
@Composable @RemoteComposable fun R6(m: RemoteModifier, f: Boolean) = run { return Unit }
@Composable @RemoteComposable fun R7(m: RemoteModifier, f: Boolean) = run<Any> { D(m) }
@Composable @RemoteComposable fun R8(m: RemoteModifier, f: Boolean) = D(m) as Any
@Composable @RemoteComposable fun R9(m: RemoteModifier, f: Boolean) = @Suppress("a") D(m)
@Composable @RemoteComposable fun R10(m: RemoteModifier, f: Boolean) = (D(m))
@Composable @RemoteComposable fun R11(m: RemoteModifier, f: Boolean) = if (f) D(m) else null
@Composable @RemoteComposable fun R12(m: RemoteModifier, f: Boolean) = if (f) D(m) else 1
@Composable @RemoteComposable fun R13(m: RemoteModifier, f: Boolean) = if (f) D(m) else throw Exception()
@Composable @RemoteComposable fun R14(m: RemoteModifier, f: Boolean) = when { f -> D(m); else -> TODO() }
@Composable @RemoteComposable fun R15(m: RemoteModifier, f: Boolean) = try { D(m) } catch (e: Exception) { }
@Composable @RemoteComposable fun R16(m: RemoteModifier, f: Boolean) = try { D(m) } catch (e: Exception) { 1 }
@Composable @RemoteComposable fun R17(m: RemoteModifier, f: Boolean?) = f?.let { D(m) }
@Composable @RemoteComposable fun R18(m: RemoteModifier, f: Boolean?) = f?.let { D(m) } ?: Unit
@Composable @RemoteComposable fun R19(m: RemoteModifier, f: Boolean) = id { D(m) }
@Composable @RemoteComposable fun R20(m: RemoteModifier, f: Boolean) = id { if (f) D(m) }
@Composable @RemoteComposable fun R21(m: RemoteModifier, f: Boolean) = id { if (f) 1 else 2 }
@Composable @RemoteComposable fun R22(m: RemoteModifier, f: Boolean) = same(Unit)
@Composable @RemoteComposable fun R23(m: RemoteModifier, f: Boolean) = over(1)
@Composable @RemoteComposable fun R24(m: RemoteModifier, f: Boolean) = over("")
@Composable @RemoteComposable fun R25(m: RemoteModifier, f: Boolean) = R25(m, f)
@Composable @RemoteComposable fun R26(m: RemoteModifier, f: Boolean) = remember { }
@Composable @RemoteComposable fun R27(m: RemoteModifier, f: Boolean) = key(1) { D(m) }
@Composable @RemoteComposable fun R29(m: RemoteModifier, f: Boolean) = CompositionLocalProvider { D(m) }
@Composable @RemoteComposable fun R30(m: RemoteModifier, f: Boolean) = with(m) { D(this) }
@Composable @RemoteComposable fun R31(m: RemoteModifier, f: Boolean) = m.apply { }
@Composable @RemoteComposable fun R32(m: RemoteModifier, f: Boolean) = Unit.let { it }
@Composable @RemoteComposable fun R33(m: RemoteModifier, f: Boolean) = listOf(1).forEach { }
@Composable @RemoteComposable fun R34(m: RemoteModifier, f: Boolean) = repeat(1) { }
@Composable @RemoteComposable fun R35(m: RemoteModifier, f: Boolean) = null as Unit?
@Composable @RemoteComposable fun R36(m: RemoteModifier, f: Boolean) = Unit.also { }
@Composable @RemoteComposable fun R37(m: RemoteModifier, f: Boolean) = Unit!!
@Composable @RemoteComposable fun R38(m: RemoteModifier, f: Boolean) = listOf(Unit)[0]
@Composable @RemoteComposable fun R39(m: RemoteModifier, f: Boolean) = object { }
@Composable @RemoteComposable fun R40(m: RemoteModifier, f: Boolean) = throw Exception()
@Composable @RemoteComposable fun R41(m: RemoteModifier, f: () -> Unit) = f()
@Composable @RemoteComposable fun R42(m: RemoteModifier, f: () -> Unit) = f
@Composable @RemoteComposable fun R43(m: RemoteModifier, f: (() -> Unit)?) = f?.invoke()
@Composable @RemoteComposable fun R44(m: RemoteModifier, f: @Composable () -> Unit) = f()
@Composable @RemoteComposable fun R45(m: RemoteModifier, f: @Composable RemoteModifier.() -> Unit) = m.f()
@Composable @RemoteComposable fun <T : Unit> R46(m: RemoteModifier, f: T) = f
@Composable @RemoteComposable fun <T : Unit> R47(m: RemoteModifier, f: T): T = f
@Composable @RemoteComposable fun R48(m: RemoteModifier, f: Boolean): Unit { return D(m) }
@Composable @RemoteComposable fun R49(m: RemoteModifier, f: Boolean) = lab@ D(m)
@Composable @RemoteComposable fun R50(m: RemoteModifier, f: Boolean) = when (f) { true -> D(m); false -> { x = 2 } }
@Composable @RemoteComposable fun R51(m: RemoteModifier, f: Boolean) = when (f) { true -> D(m); false -> { if (f) 1 } }
@Composable @RemoteComposable fun R52(m: RemoteModifier, f: Boolean) = if (f) { D(m) } else { val z = 1 }
@Composable @RemoteComposable fun R53(m: RemoteModifier, f: Boolean) = synchronized(m) { D(m) }
@Composable @RemoteComposable fun R54(m: RemoteModifier, f: Boolean) = runCatching { D(m) }
@Composable @RemoteComposable fun R55(m: RemoteModifier, f: Boolean) = runCatching { D(m) }.getOrThrow()
@Composable @RemoteComposable fun R56(m: RemoteModifier, f: Boolean) = f.takeIf { it }?.run { D(m) }
@Composable @RemoteComposable fun R57(m: RemoteModifier, f: Boolean) = mapOf(1 to Unit).getValue(1)
@Composable @RemoteComposable fun R58(m: RemoteModifier, f: Boolean) = fun() { }
@Composable @RemoteComposable fun R59(m: RemoteModifier, f: Boolean) = (fun() { })()
@Composable @RemoteComposable fun R60(m: RemoteModifier, f: Boolean) = { D(m) }()
interface GenI<T> { fun F(m: RemoteModifier): T }
class GenImpl : GenI<Unit> { @Composable @RemoteComposable override fun F(m: RemoteModifier) {} }
class GenImpl2 : GenI<Unit> { @Composable @RemoteComposable override fun F(m: RemoteModifier) = Unit }
abstract class Abs { @Composable @RemoteComposable abstract fun F(m: RemoteModifier); @Composable @RemoteComposable abstract fun G(m: RemoteModifier): Unit? }
