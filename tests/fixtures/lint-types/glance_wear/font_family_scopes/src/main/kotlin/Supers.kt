package supers
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import base.Other

class Sub { val style = Other(); val plain = Other(); fun copy(fontFamily: RemoteFontFamily?) = this }
open class Up(a: Any?, b: Any? = null)
interface Face
object Impl : Face
class K(val style: RemoteTextStyle, plain: RemoteTextStyle, sub: Sub) : Up(sub.run { style.copy(fontFamily = null) }, sub.run { plain.copy(fontFamily = null) })
class K2(val style: RemoteTextStyle, plain: RemoteTextStyle, sub: Sub) : Up(style.copy(fontFamily = null), plain.copy(fontFamily = null)), Face by sub.run({ style.copy(fontFamily = null); Impl })
class K3(val style: RemoteTextStyle, sub: Sub, a: Any = sub.run { style.copy(fontFamily = null) }, b: Any = style.copy(fontFamily = null))
class K4 : Up { constructor(style: RemoteTextStyle, sub: Sub) : super(sub.run { style.copy(fontFamily = null) }) { sub.run { style.copy(fontFamily = null) } } }
class K5(val style: RemoteTextStyle, val sub: Sub) {
    val x = object : Up(style.copy(fontFamily = null)) { val style = Other(); val y = style.copy(fontFamily = null) }
    val z = object : Up(null) { val y = style.copy(fontFamily = null) }
    val f: Sub.(RemoteTextStyle) -> Unit = { style.copy(fontFamily = null); it.copy(fontFamily = null) }
    inner class In(val style: Other) { val a = style.copy(fontFamily = null); fun b() = style.copy(fontFamily = null); fun c() = this@K5.style.copy(fontFamily = null) }
    class Nested(style: RemoteTextStyle) { val style = Other(); val a = style.copy(fontFamily = null); fun b() = style.copy(fontFamily = null) }
    class Nested2(style: Other) { val style = RemoteTextStyle(); val a = style.copy(fontFamily = null); fun b() = style.copy(fontFamily = null) }
}
open class Grand { protected open val style: Any = RemoteTextStyle(); val fixed = RemoteTextStyle(); protected fun make() = RemoteTextStyle() }
class Child : Grand() { override val style = Other(); fun a() = style.copy(fontFamily = null); fun b() = (super.style as RemoteTextStyle).copy(fontFamily = null); fun c() = super.fixed.copy(fontFamily = null); fun d() = make().copy(fontFamily = null); fun e() = super.make().copy(fontFamily = null) }
class Child2 : Grand() { override val style = RemoteTextStyle(); fun a() = style.copy(fontFamily = null); fun e() { val o = object : Grand() { override val style = Other(); fun f() = style.copy(fontFamily = null) }; o.style.copy(fontFamily = null); o.fixed.copy(fontFamily = null) } }
interface HasStyle<T> { val style: T; fun make(): T }
class Typed : HasStyle<RemoteTextStyle> { override val style get() = RemoteTextStyle(); override fun make() = style.copy(fontFamily = null); fun g(o: HasStyle<Other>, s: HasStyle<*>, t: HasStyle<out RemoteTextStyle>) { o.style.copy(fontFamily = null); o.make().copy(fontFamily = null); t.style.copy(fontFamily = null); t.make().copy(fontFamily = null) } }
abstract class Bridge<A, B>(val first: A, val second: B) { fun swap(): Bridge<B, A> = TODO() }
class Swapped : Bridge<RemoteTextStyle, Other>(RemoteTextStyle(), Other()) { fun f() { first.copy(fontFamily = null); second.copy(fontFamily = null); swap().first.copy(fontFamily = null); swap().second.copy(fontFamily = null); swap().swap().first.copy(fontFamily = null) } }
class SwapChild<X> : Mid<X, Other>() { fun f(x: X) { a.copy(fontFamily = null); b.copy(fontFamily = null) } }
open class Mid<X, Y> : Base2<Y, RemoteTextStyle>()
open class Base2<A, B> { val a: A get() = TODO(); val b: B get() = TODO() }
