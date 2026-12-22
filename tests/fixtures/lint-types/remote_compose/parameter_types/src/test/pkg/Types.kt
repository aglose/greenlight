package test.types

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.Dp

// A parameter of a value class is, to UAST, one of the type that the class wraps.

fun use(vararg any: Any?): Any = any
@JvmInline value class VcImpl(val i: Int) : RemoteModifier.Element
@JvmInline value class VcWrap(val m: RemoteModifier)
@JvmInline value class VcWrapN(val m: RemoteModifier?)
@JvmInline value class VcNested(val m: VcWrap)
@JvmInline value class VcGen<T : RemoteModifier>(val m: T)
abstract class Impl2 : RemoteModifier
typealias NullM = RemoteModifier?
typealias FnM = (RemoteModifier) -> Unit
typealias GenM<T> = Map<T, RemoteModifier>
typealias Same<T> = T
enum class EnumM : RemoteModifier.Element { A }
object ObjM : RemoteModifier.Element
@Composable @RemoteComposable fun V1(m: VcImpl) {}
@Composable @RemoteComposable fun V2(w: VcWrap) {}
@Composable @RemoteComposable fun V3(w: VcWrap, modifier: RemoteModifier) {}
@Composable @RemoteComposable fun V4(w: VcWrap? = null, m: RemoteModifier = RemoteModifier) {}
@Composable @RemoteComposable fun V5(w: VcWrapN, m: RemoteModifier) {}
@Composable @RemoteComposable fun V6(w: VcNested, m: RemoteModifier) {}
@Composable @RemoteComposable fun V7(w: VcGen<RemoteModifier>, m: RemoteModifier) {}
@Composable @RemoteComposable fun V8(m: VcImpl?) {}
@Composable @RemoteComposable fun V9(l: List<VcWrap>, m: RemoteModifier) {}
@Composable @RemoteComposable fun T1(m: NullM) {}
@Composable @RemoteComposable fun T2(m: FnM, n: RemoteModifier) {}
@Composable @RemoteComposable fun T3(m: GenM<Int>, n: RemoteModifier) {}
@Composable @RemoteComposable fun T4(m: Same<RemoteModifier>) {}
@Composable @RemoteComposable fun T5(m: (RemoteModifier)) {}
@Composable @RemoteComposable fun T6(m: (RemoteModifier)?) {}
@Composable @RemoteComposable fun T7(m: @JvmSuppressWildcards RemoteModifier) {}
@Composable @RemoteComposable fun <T : RemoteModifier?> T8(m: T & Any) {}
@Composable @RemoteComposable fun <T : RemoteModifier?> T9(m: T?) {}
@Composable @RemoteComposable fun <T : VcImpl> T10(m: T) {}
@Composable @RemoteComposable fun <T : NullM> T11(m: T) {}
@Composable @RemoteComposable fun <T : U, U : RemoteModifier> T12(m: T) {}
@Composable @RemoteComposable fun <T> T13(m: T) where T : Comparable<T>, T : RemoteModifier {}
@Composable @RemoteComposable fun <T : Comparable<T>> T14(m: T, n: RemoteModifier) {}
@Composable @RemoteComposable fun T15(m: EnumM) {}
@Composable @RemoteComposable fun T16(m: ObjM = ObjM) {}
@Composable @RemoteComposable fun T17(m: Impl2 = RemoteModifier) {}
@Composable @RemoteComposable fun T18(m: suspend () -> Unit, vararg v: Dp, modifier: RemoteModifier = RemoteModifier) {}
@Composable @RemoteComposable fun T19(m: Nothing, n: RemoteModifier) {}
@Composable @RemoteComposable fun T20(m: Nothing?, n: RemoteModifier) {}
@Composable @RemoteComposable fun T21(m: Unknown, n: RemoteModifier) {}
@Composable @RemoteComposable fun T22(modifier: RemoteModifier = RemoteModifier /* c */ ) {}
@Composable @RemoteComposable fun T23(modifier: RemoteModifier = (RemoteModifier)) {}
@Composable @RemoteComposable fun T24(modifier: RemoteModifier = RemoteModifier.Companion) {}
@Composable @RemoteComposable fun T25(modifier: RemoteModifier = @Suppress("a") RemoteModifier) {}
@Composable @RemoteComposable fun T26(modifier: RemoteModifier = `RemoteModifier`) {}
@Composable @RemoteComposable fun T27(modifier: RemoteModifier? = null, n: Int = 1) {}
@Composable @RemoteComposable fun T28(n: Int = 1, vararg modifier: RemoteModifier = arrayOf(), m: RemoteModifier = RemoteModifier) {}
@Composable @RemoteComposable fun <T : List<RemoteModifier>> T29(t: T, m: RemoteModifier) {}
@Composable @RemoteComposable fun T30(m: Array<out RemoteModifier>, n: Any, o: Impl2) {}
@Composable @RemoteComposable fun T31(final modifier: RemoteModifier) {}
@Composable @RemoteComposable fun T32(noinline m: () -> RemoteModifier, n: RemoteModifier) {}
@Composable @RemoteComposable inline fun T33(crossinline m: () -> RemoteModifier, n: RemoteModifier) {}
@Composable @RemoteComposable fun T34(@Suppress("RemoteModifierParameter") m: RemoteModifier) {}
@Suppress("RemoteModifierParameter") @Composable @RemoteComposable fun T35(m: RemoteModifier) {}
@Composable @RemoteComposable fun T36(
    //noinspection RemoteModifierParameter
    m: RemoteModifier) {}
@Composable @RemoteComposable fun T37(m: VcImpl, n: RemoteModifier) {}
@Composable @RemoteComposable fun T38(m: java.util.function.Supplier<RemoteModifier>, n: RemoteModifier) {}
sealed interface Sl : RemoteModifier.Element
data class Dt(val x: Int) : Sl
@Composable @RemoteComposable fun T39(m: Dt = Dt(1), n: RemoteModifier) {}
class Dl(m: RemoteModifier) : RemoteModifier by m
@Composable @RemoteComposable fun T40(m: Dl) {}
