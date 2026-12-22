package test.results2

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable

// More of `Results.kt`: calls, operators and casts.

@Composable @RemoteComposable fun D(modifier: RemoteModifier) {}
fun <T> id(f: () -> T): T = f()
fun <T> same(t: T): T = t
fun <T> pick(a: T, b: T): T = a
fun <T> T.ext(): T = this
fun unit(f: () -> Unit) {}
inline fun <reified T> rei(): T = TODO()
fun <A, B> two(a: A, f: (A) -> B): B = f(a)
class Prop { val u = Unit; val v: Any = Unit; fun g() = Unit; operator fun invoke() = Unit; operator fun plus(a: Any) = Unit; operator fun get(i: Int) = Unit; operator fun set(i: Int, a: Any) = Unit; operator fun not() = Unit; operator fun inc() = this; infix fun inf(a: Any) = Unit; operator fun unaryMinus() = Unit; operator fun plusAssign(a: Any) {} ; operator fun component1() = Unit; operator fun contains(a: Any) = true; operator fun rangeTo(a: Any) = Unit }
var x = 1
typealias U = Unit
fun <T> gen(): T = TODO()
object Un { operator fun invoke(): Int = 1 }
fun Pick(a: Any): Int = 1
fun Pick(a: String): Unit = Unit
fun Defs(a: Int = 1) = 1
fun Defs() {}
fun Lam(f: () -> Unit) = 1
fun Lam(f: (Int) -> Unit) {}
interface Sc { fun D2(): Int = 1 }
fun D2() {}
@Composable @RemoteComposable fun S1(m: RemoteModifier, f: Boolean) = if (f) D(m)
@Composable @RemoteComposable fun S2(m: RemoteModifier, f: Boolean) = when { f -> D(m) }
@Composable @RemoteComposable fun S3(m: RemoteModifier, f: Boolean) = when (f) { true -> D(m) }
@Composable @RemoteComposable fun S4(m: RemoteModifier, f: Boolean) = if (f) D(m) else if (!f) D(m)
@Composable @RemoteComposable fun S5(m: RemoteModifier, f: Boolean) = try { if (f) D(m) } catch (e: Exception) { }
@Composable @RemoteComposable fun S6(m: RemoteModifier, f: Boolean) = m.let { if (f) 1 else D(m) }
@Composable @RemoteComposable fun S7(m: RemoteModifier, f: Boolean) = id { x = 1 }
@Composable @RemoteComposable fun S8(m: RemoteModifier, f: Boolean) = id { while (f) { } }
@Composable @RemoteComposable fun S9(m: RemoteModifier, f: Boolean) = id { val a = 1 }
@Composable @RemoteComposable fun S10(m: RemoteModifier, f: Boolean) = id<Unit> { 1 }
@Composable @RemoteComposable fun S11(m: RemoteModifier, f: Boolean) = id { fun a() { } }
@Composable @RemoteComposable fun S12(m: RemoteModifier, f: Boolean) = id { class A }
@Composable @RemoteComposable fun S13(m: RemoteModifier, f: Boolean) = id { for (i in 1..2) { } }
@Composable @RemoteComposable fun S14(m: RemoteModifier, f: Boolean) = id { }
@Composable @RemoteComposable fun S15(m: RemoteModifier, f: Boolean) = id { x++ }
@Composable @RemoteComposable fun S16(m: RemoteModifier, f: Boolean) = id { x += 1 }
@Composable @RemoteComposable fun S17(m: RemoteModifier, f: Boolean) = id { if (f) return@id Unit; 1 }
@Composable @RemoteComposable fun S18(m: RemoteModifier, f: Boolean) = id { if (f) return@id; D(m) }
@Composable @RemoteComposable fun S19(m: RemoteModifier, f: Boolean) = id { if (f) return@id 1; D(m) }
@Composable @RemoteComposable fun S20(m: RemoteModifier, f: Boolean) = id { if (f) return@id 1; if (f) D(m) }
@Composable @RemoteComposable fun S21(m: RemoteModifier, f: Boolean) = id { when { f -> 1 } }
@Composable @RemoteComposable fun S22(m: RemoteModifier, f: Boolean) = id { when (f) { true -> 1; false -> D(m) } }
@Composable @RemoteComposable fun S23(m: RemoteModifier, f: Boolean) = id { if (f) 1 else D(m) }
@Composable @RemoteComposable fun S24(m: RemoteModifier, f: Boolean) = id { if (f) { if (f) 1 } else D(m) }
@Composable @RemoteComposable fun S25(m: RemoteModifier, f: Boolean) = id { if (f) D(m) else { if (f) 1 } }
@Composable @RemoteComposable fun S26(m: RemoteModifier, f: Boolean) = id { try { D(m) } finally { 1 } }
@Composable @RemoteComposable fun S27(m: RemoteModifier, f: Boolean) = try { D(m) } finally { 1 }
@Composable @RemoteComposable fun S28(m: RemoteModifier, f: Boolean) = pick(Unit, 1)
@Composable @RemoteComposable fun S29(m: RemoteModifier, f: Boolean) = pick(Unit, null)
@Composable @RemoteComposable fun S30(m: RemoteModifier, f: Boolean) = Unit.ext()
@Composable @RemoteComposable fun S31(m: RemoteModifier, f: Boolean) = D(m).ext()
@Composable @RemoteComposable fun S32(m: RemoteModifier, f: Boolean) = rei<Unit>()
@Composable @RemoteComposable fun S33(m: RemoteModifier, f: Boolean) = two(1) { D(m) }
@Composable @RemoteComposable fun S34(m: RemoteModifier, f: Boolean) = two(D(m)) { it }
@Composable @RemoteComposable fun S35(m: RemoteModifier, f: Boolean) = two(D(m)) { 1 }
@Composable @RemoteComposable fun S36(m: RemoteModifier, p: Prop) = p.u
@Composable @RemoteComposable fun S37(m: RemoteModifier, p: Prop) = p.v
@Composable @RemoteComposable fun S38(m: RemoteModifier, p: Prop) = p.g()
@Composable @RemoteComposable fun S39(m: RemoteModifier, p: Prop) = p()
@Composable @RemoteComposable fun S40(m: RemoteModifier, p: Prop) = p + 1
@Composable @RemoteComposable fun S41(m: RemoteModifier, p: Prop) = p[1]
@Composable @RemoteComposable fun S42(m: RemoteModifier, p: Prop) = !p
@Composable @RemoteComposable fun S43(m: RemoteModifier, p: Prop) = p inf 1
@Composable @RemoteComposable fun S44(m: RemoteModifier, p: Prop) = -p
@Composable @RemoteComposable fun S45(m: RemoteModifier, p: Prop) = 1 in p
@Composable @RemoteComposable fun S46(m: RemoteModifier, p: Prop) = p..1
@Composable @RemoteComposable fun S47(m: RemoteModifier, p: Prop?) = p?.g()
@Composable @RemoteComposable fun S48(m: RemoteModifier, p: Prop?) = p?.g()!!
@Composable @RemoteComposable fun S49(m: RemoteModifier, p: Prop?) = p?.g() ?: 1
@Composable @RemoteComposable fun S50(m: RemoteModifier, p: Prop?) = p?.g() ?: D(m)
@Composable @RemoteComposable fun S51(m: RemoteModifier, p: Prop?) = p?.g() ?: throw Exception()
@Composable @RemoteComposable fun S52(m: RemoteModifier, p: Prop?) = U
@Composable @RemoteComposable fun S53(m: RemoteModifier, p: Prop?): U = Unit
@Composable @RemoteComposable fun S54(m: RemoteModifier, p: Prop?) = Un()
@Composable @RemoteComposable fun S55(m: RemoteModifier, p: Prop?) = Pick("")
@Composable @RemoteComposable fun S56(m: RemoteModifier, p: Prop?) = Pick(1)
@Composable @RemoteComposable fun S57(m: RemoteModifier, p: Any) = if (p is String) Pick(p) else Unit
@Composable @RemoteComposable fun S58(m: RemoteModifier, p: Prop?) = Defs()
@Composable @RemoteComposable fun S59(m: RemoteModifier, p: Prop?) = Lam { }
@Composable @RemoteComposable fun S60(m: RemoteModifier, p: Prop?) = Lam { i -> }
@Composable @RemoteComposable fun S61(m: RemoteModifier, p: Prop?) = unit { 1 }
@Composable @RemoteComposable fun Sc.S62(m: RemoteModifier) = D2()
@Composable @RemoteComposable fun S63(m: RemoteModifier, s: Sc) = with(s) { D2() }
@Composable @RemoteComposable fun S64(m: RemoteModifier, s: Any) = with(s) { if (this is Sc) D2() else D2() }
@Composable @RemoteComposable fun Any.S65(m: RemoteModifier) = if (this is Sc) D2() else TODO()
@Composable @RemoteComposable fun Any.S66(m: RemoteModifier) = when (this) { is Sc -> D2(); else -> throw Exception() }
@Composable @RemoteComposable fun S67(m: RemoteModifier) = S68(m)
@Composable @RemoteComposable fun S68(m: RemoteModifier) = S69(m)
@Composable @RemoteComposable fun S69(m: RemoteModifier) = D(m)
@Composable @RemoteComposable fun S70(m: RemoteModifier) = S71(m)
@Composable @RemoteComposable fun S71(m: RemoteModifier) = S70(m)
@Composable @RemoteComposable fun S72(m: RemoteModifier) = gen<Unit>()
@Composable @RemoteComposable fun S73(m: RemoteModifier) = gen()
@Composable @RemoteComposable fun S74(m: RemoteModifier) = kotlin.Unit
@Composable @RemoteComposable fun S75(m: RemoteModifier) = Unit::class
@Composable @RemoteComposable fun S76(m: RemoteModifier) = ::D
@Composable @RemoteComposable fun S77(m: RemoteModifier) = (::D)(m)
@Composable @RemoteComposable fun S78(m: RemoteModifier) = m.run { D(this) }
@Composable @RemoteComposable fun S79(m: RemoteModifier) = m.also { D(it) }
@Composable @RemoteComposable fun S80(m: RemoteModifier) = Unit.toString()
@Composable @RemoteComposable fun S81(m: RemoteModifier) = listOf(1).map { D(m) }.first()
@Composable @RemoteComposable fun S82(m: RemoteModifier) = listOf(1).map { D(m) }.firstOrNull()
@Composable @RemoteComposable fun S83(m: RemoteModifier) = listOf(1).fold(Unit) { _, _ -> D(m) }
@Composable @RemoteComposable fun S84(m: RemoteModifier) = lazy { D(m) }.value
@Composable @RemoteComposable fun S85(m: RemoteModifier) = java.lang.Thread.sleep(1)
@Composable @RemoteComposable fun S86(m: RemoteModifier) = Runnable { }.run()
@Composable @RemoteComposable fun S87(m: RemoteModifier) = java.util.concurrent.Callable { D(m) }.call()
@Composable @RemoteComposable fun S88(m: RemoteModifier) = println()
@Composable @RemoteComposable fun S89(m: RemoteModifier) = System.gc()
@Composable @RemoteComposable fun S90(m: RemoteModifier) = undefined(m)
@Composable @RemoteComposable fun S91(m: RemoteModifier) = undefined { D(m) }
@Composable @RemoteComposable fun S92(m: RemoteModifier) = m.undefined()?.let { D(m) }
@Composable @RemoteComposable fun S93(m: RemoteModifier, l: MutableList<Any>) = l.clear()
@Composable @RemoteComposable fun S94(m: RemoteModifier, l: MutableList<Any>) = l.forEach { D(m) }
@Composable @RemoteComposable fun S95(m: RemoteModifier, l: java.util.function.Consumer<Any>) = l.accept(1)
@Composable @RemoteComposable fun S96(m: RemoteModifier, l: java.util.concurrent.atomic.AtomicReference<Unit>) = l.get()
@Composable @RemoteComposable fun <T : Unit?> S97(m: RemoteModifier, t: T) = t!!
@Composable @RemoteComposable fun S98(m: RemoteModifier, t: Any) = t as Unit
@Composable @RemoteComposable fun S99(m: RemoteModifier, t: Any) = if (t is Unit) t else throw Exception()
@Composable @RemoteComposable fun S100(m: RemoteModifier, t: Any) = (t as? Unit)
class Loc { fun D(m: RemoteModifier) = 1
  @Composable @RemoteComposable fun L1(m: RemoteModifier) = D(m)
  inner class In { @Composable @RemoteComposable fun L2(m: RemoteModifier) = D(m); @Composable @RemoteComposable fun L3(m: RemoteModifier) = test.results2.D(m) }
  class Ne { @Composable @RemoteComposable fun L4(m: RemoteModifier) = D(m) } 
  companion object { fun D2() = 1 }
  @Composable @RemoteComposable fun L5(m: RemoteModifier) = D2() }
open class LocS { companion object { fun D2() = 1 }; open class Unit }
class LocT : LocS() { @Composable @RemoteComposable fun L5(m: RemoteModifier) = D2(); @Composable @RemoteComposable fun L6(m: RemoteModifier): Unit = TODO(); @Composable @RemoteComposable fun L7(m: RemoteModifier) = Unit }
context(s: Sc) @Composable @RemoteComposable fun Cx(m: RemoteModifier) = D2()
context(s: Sc) @Composable @RemoteComposable fun Cx2(m: RemoteModifier) = s.D2()
class Loc2 { val String.D3: Any get() = 1; fun String.D2() = 1; @Composable @RemoteComposable fun String.L8(m: RemoteModifier) = D2() ; @Composable @RemoteComposable fun L9(m: RemoteModifier) = "".D2() }
