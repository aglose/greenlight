package c.constructors

import android.content.Context
import android.view.View
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.jvm.JvmOverloads as Overloads

class ColorDefault(val color: Color = Color.Red) { init { Default.copy(fontFamily = null) } }
class DpDefault(size: Dp = 1.dp, val x: Int = 1) { init { Default.copy(fontFamily = null) } }
class DpNullable(size: Dp? = null) { init { Default.copy(fontFamily = null) } }
class ColorList(val color: List<Color> = listOf()) { init { Default.copy(fontFamily = null) } }
class ColorArray(val color: Array<Color> = arrayOf()) { init { Default.copy(fontFamily = null) } }
class VarargDefault(vararg val a: Int = intArrayOf()) { init { Default.copy(fontFamily = null) } }
class VarargOnly(vararg val a: Int) { init { Default.copy(fontFamily = null) } }
class LambdaDefault(val f: () -> Unit = { Default.copy(fontFamily = null) }) { init { Default.copy(fontFamily = null) } }
class LambdaValue(val f: (Dp) -> Unit = { }) { init { Default.copy(fontFamily = null) } }
class ObjectDefault(val f: Runnable = object : Runnable { override fun run() { Default.copy(fontFamily = null) } })
class ObjectSuper(val f: Thread = object : Thread(Default.copy(fontFamily = null).toString()) {})
class OverloadsAlias @Overloads constructor(val a: Int = 1) { init { Default.copy(fontFamily = null) } }
class OverloadsQualified @kotlin.jvm.JvmOverloads constructor(val a: Int = 1) { init { Default.copy(fontFamily = null) } }
class OverloadsList @[JvmOverloads Suppress("x")] constructor(val a: Int = 1) { init { Default.copy(fontFamily = null) } }
class Delegating(val a: Int = 1) : CharSequence by Default.copy(fontFamily = null).toString() { init { Default.copy(fontFamily = null) } }
class DelegatingOne(val a: Int) : CharSequence by Default.copy(fontFamily = null).toString()
class DelegatingTwo(val a: CharSequence = Default.copy(fontFamily = null).toString()) : CharSequence by a
class Unresolved(val a: Missing = Missing()) { init { Default.copy(fontFamily = null) } }
class SuperCall(val a: Int = 1) : Thread(Runnable { Default.copy(fontFamily = null) }) { init { Default.copy(fontFamily = null) } }
class SuperTrailing(val a: Int = 1) : Base({ Default.copy(fontFamily = null) })
open class Base(val block: () -> Any) { init { Default.copy(fontFamily = null) } }
class SecondaryDefault { init { Default.copy(fontFamily = null) }; constructor(a: Int = 1) { Default.copy(fontFamily = null) } }
class SecondaryOverloads { init { Default.copy(fontFamily = null) }; @JvmOverloads constructor(a: Int = 1, b: Int = 2) { Default.copy(fontFamily = null) } }
class SecondaryChain { init { Default.copy(fontFamily = null) }; constructor(a: Int) : this(); constructor() { Default.copy(fontFamily = null) } }
class SecondaryTwoSuper : Thread { init { Default.copy(fontFamily = null) }; constructor(a: String) : super(a); constructor(a: Int) : super(Default.copy(fontFamily = null).toString()) }
class SecondaryPrivate { init { Default.copy(fontFamily = null) }; private constructor(a: Int); constructor(a: String) }
class SecondaryValue { init { Default.copy(fontFamily = null) }; constructor(a: Dp) { Default.copy(fontFamily = null) } }
class SecondaryValues { init { Default.copy(fontFamily = null) }; constructor(a: Dp) { Default.copy(fontFamily = null) }; constructor(a: Int) }
class SecondarySynthetic { init { Default.copy(fontFamily = null) }; @JvmSynthetic constructor(a: Int) { Default.copy(fontFamily = null) } }
class PrimaryValue(val a: Dp) { init { Default.copy(fontFamily = null) }; val b = Default.copy(fontFamily = null) }
class PrimaryValueSuper(val a: Dp) : Thread(Default.copy(fontFamily = null).toString())
class PrimaryValueDefault(val a: Dp, val b: RemoteTextStyle = Default.copy(fontFamily = null), c: Any = Default.copy(fontFamily = null))
class ViewLike @JvmOverloads constructor(context: Context, attrs: Any? = null, val style: RemoteTextStyle = Default.copy(fontFamily = null)) : View(context) { init { Default.copy(fontFamily = null); tag = Default.copy(fontFamily = null) } }
enum class E1(val a: RemoteTextStyle = Default.copy(fontFamily = null)) { A, B(Default.copy(fontFamily = null)), C { override fun f() = Default.copy(fontFamily = null) }, D(Default.copy(fontFamily = null)) { init { Default.copy(fontFamily = null) } }; open fun f() = Default.copy(fontFamily = null); init { Default.copy(fontFamily = null) } }
enum class E2 { A, B; init { Default.copy(fontFamily = null) }; val x = Default.copy(fontFamily = null) }
enum class E3 { A { val f = { Default.copy(fontFamily = null) }; val o = object : Runnable { val y = Default.copy(fontFamily = null); override fun run() { Default.copy(fontFamily = null) } } } }
enum class E4(val f: () -> Any) { A({ Default.copy(fontFamily = null) }), B({ object : Any() { val x = Default.copy(fontFamily = null) } }) }
annotation class Ann(val a: Int = 1)
sealed class S1(val a: RemoteTextStyle = Default.copy(fontFamily = null)) { init { Default.copy(fontFamily = null) }; class In(val a: Int = 1) : S1(Default.copy(fontFamily = null)) { init { Default.copy(fontFamily = null) } }; data object O : S1(Default.copy(fontFamily = null)) }
data class D1(val a: RemoteTextStyle = Default.copy(fontFamily = null), val b: Int = 1) { init { require(Default.copy(fontFamily = null) == a) } }
@JvmInline value class V1(val a: Any = Default.copy(fontFamily = null)) { constructor(b: Int) : this(Default.copy(fontFamily = null)) { }; val c get() = Default.copy(fontFamily = null); companion object { val d = Default.copy(fontFamily = null) } }
class Generic<T : Any>(val a: T? = null, val b: List<T> = emptyList()) { init { Default.copy(fontFamily = null) } }
class GenericBound<T : Dp>(val a: T? = null) { init { Default.copy(fontFamily = null) } }
internal class InternalTwin(val a: Int = 1) { init { Default.copy(fontFamily = null) } }
open class OpenTwin internal constructor(val a: Int = 1) { init { Default.copy(fontFamily = null) } }
class NothingDefault(val a: Nothing? = null) { init { Default.copy(fontFamily = null) } }
class UnitDefault(val a: Unit = Unit) { init { Default.copy(fontFamily = null) } }
class NestedTypes(val a: In = In(), val b: Map.Entry<Int, Int>? = null) { class In; init { Default.copy(fontFamily = null) } }
class NestedValue(val a: In = In(1)) { @JvmInline value class In(val x: Int); init { Default.copy(fontFamily = null) } }
class PrivateValue(private val a: Int = 1) { init { Default.copy(fontFamily = null) } }
class ExplicitTwinDefault(val a: Int = 1) { init { Default.copy(fontFamily = null) }; constructor(b: String = "") : this(2) }
class PrivateExplicit(val a: Int = 1) { init { Default.copy(fontFamily = null) }; private constructor() : this(2) }
class SyntheticParam(@JvmField val a: Int = 1) { init { Default.copy(fontFamily = null) } }
private class Priv private constructor(val a: Int = 1) { init { Default.copy(fontFamily = null) } }
class InitLocal(val a: Int = 1) { init { class L(val b: Int = 1) { init { Default.copy(fontFamily = null) } }; fun f() = Default.copy(fontFamily = null); val o = object : Any() { init { Default.copy(fontFamily = null) } } } }
interface I1 { class In(val a: Int = 1) { init { Default.copy(fontFamily = null) } }; companion object { init { Default.copy(fontFamily = null) } } }
annotation class A1 { class In(val a: Int = 1) { init { Default.copy(fontFamily = null) } } }
object O1 { class In(val a: Int = 1) { init { Default.copy(fontFamily = null) } } }
data object O2 { init { Default.copy(fontFamily = null) }; val x = Default.copy(fontFamily = null) }
abstract class Ab1 protected constructor(val a: Int = 1) { init { Default.copy(fontFamily = null) } }
class SuppressCtor @Suppress("x") constructor(val a: Int = 1) { init { Default.copy(fontFamily = null) } }
class UnknownAnn @Unknown constructor(val a: Int = 1) { init { Default.copy(fontFamily = null) } }
