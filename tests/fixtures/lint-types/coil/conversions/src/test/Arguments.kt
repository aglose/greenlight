package test.args

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.os.Parcelable
import android.view.View
import android.widget.ImageView
import android.widget.TextView
import coil3.load

fun <T> id(t: T): T = t
fun <T> make(): T = TODO()
fun <T : View> viewOf(i: Int): T = TODO()
fun <T : Any> T.same(): T = this
fun <T> T.or(o: T): T = this
fun <T> pick(a: T, b: T): T = a
fun <T : Comparable<T>> big(a: T, b: T): T = a
class Box<T>(val v: T)
fun <T> box(t: T): Box<T> = Box(t)

class TakesLong(private val v: ImageView) {
    fun error(x: Long) = Unit
    fun f(b: Boolean, n: Int?, i: Int) {
        v.load(1) { error(1.plus(2)) }
        v.load(1) { error(1.times(2)) }
        v.load(1) { error(1.inv()) }
        v.load(1) { error(1.shl(2)) }
        v.load(1) { error(1.unaryMinus()) }
        v.load(1) { error(1.and(2)) }
        v.load(1) { error(id(1)) }
        v.load(1) { error(run { 1 }) }
        v.load(1) { error(1.let { it }) }
        v.load(1) { error(1.also { }) }
        v.load(1) { error(1.same()) }
        v.load(1) { error(with(1) { 2 }) }
        v.load(1) { error(pick(1, 2)) }
        v.load(1) { error(big(1, 2)) }
        v.load(1) { error(maxOf(1, 2)) }
        v.load(1) { error(b.let { 1 }) }
        v.load(1) { error(b.run { 1 + 2 }) }
        v.load(1) { error(b.let { if (it) 1 else 2 }) }
        v.load(1) { error(n ?: 1) }
        v.load(1) { error(null ?: 1) }
        v.load(1) { error(when { b -> 1 else -> 2 }) }
        v.load(1) { error(try { 1 } catch (e: Exception) { 2 }) }
        v.load(1) { error(listOf(1).first()) }
        v.load(1) { error(listOf(1)[0]) }
        v.load(1) { error(maxOf(i, 2)) }
        v.load(1) { error(i + 1) }
        v.load(1) { error(i.plus(1)) }
        v.load(1) { error(id(i)) }
        v.load(1) { error(run { i }) }
        v.load(1) { error(1.toInt()) }
        v.load(1) { error(1.coerceAtLeast(2)) }
        v.load(1) { error(make()) }
        v.load(1) { error(requireNotNull(1)) }
        v.load(1) { error(1!!) }
        v.load(1) { error(1.takeIf { b } ?: 2) }
        v.load(1) { error(synchronized(this) { 1 }) }
        v.load(1) { error((fun(): Int = 1)()) }
        v.load(1) { error({ 1 }()) }
        v.load(1) { error(l@ 1) }
        v.load(1) { error(@Suppress("x") 1) }
        v.load(1) { error('a' - 'b') }
        v.load(1) { error("abc".length) }
        v.load(1) { error(1.rem(3)) }
        v.load(1) { error(+1) }
        v.load(1) { error(-(1)) }
        v.load(1) { error(1 % 2) }
        v.load(1) { error((1).plus(2)) }
        v.load(1) { error(1.plus(2).plus(3)) }
        v.load(1) { error(1.plus(2) + 3) }
        v.load(1) { error(1.plus(2L)) }
        v.load(1) { error(1.inc()) }
        v.load(1) { error(1.dec()) }
    }
}
class TakesShort(private val v: ImageView) {
    fun error(x: Short) = Unit
    fun f() {
        v.load(1) { error(1.plus(2)) }
        v.load(1) { error(id(1)) }
        v.load(1) { error(run { 1 }) }
        v.load(1) { error(1.unaryMinus()) }
        v.load(1) { error(1 + 2) }
        v.load(1) { error(70000) }
    }
}
class TakesUnsigned(private val v: ImageView) {
    fun error(x: ULong) = Unit
    fun f(u: UInt) {
        v.load(1) { error(1u) }
        v.load(1) { error(1u + 2u) }
        v.load(1) { error(1u.plus(2u)) }
        v.load(1) { error(id(1u)) }
        v.load(1) { error(run { 1u }) }
        v.load(1) { error(u) }
        v.load(1) { error(u + 1u) }
        v.load(1) { error(1) }
        v.load(1) { error(1U.inv()) }
        v.load(1) { error(1UL) }
    }
}
class TakesView(private val v: ImageView, private val a: Activity) {
    fun error(x: ImageView) = Unit
    fun f(view: View, any: Any) {
        v.load(1) { error(a.findViewById(1)) }
        v.load(1) { error(view.findViewById(1)) }
        v.load(1) { error(viewOf(1)) }
        v.load(1) { error(make()) }
        v.load(1) { error(view.requireViewById(1)) }
        v.load(1) { error(view.findViewWithTag("x")) }
        v.load(1) { error(view.findViewById<TextView>(1)) }
        v.load(1) { error(view.findViewById<ImageView>(1)) }
        v.load(1) { error(id(view.findViewById(1))) }
        v.load(1) { error(view.findViewById<View>(1)) }
        v.load(1) { error(run { view.findViewById(1) }) }
        v.load(1) { error(a.findViewById(1)!!) }
        v.load(1) { error(view.findViewById(1) ?: v) }
        v.load(1) { error(view) }
    }
}
class TakesParcel(private val v: ImageView) {
    class P : Parcelable { override fun describeContents() = 0; override fun writeToParcel(d: android.os.Parcel, f: Int) = Unit }
    fun error(x: P) = Unit
    fun error(x: P?, y: Int = 1) = Unit
    fun f(i: Intent) {
        v.load(1) { error(i.getParcelableExtra("a")) }
        v.load(1) { error(i.getParcelableExtra("a")!!) }
        v.load(1) { error(i.extras!!.getParcelable("a")) }
        v.load(1) { error(i.getParcelableExtra<Intent>("a")!!) }
        v.load(1) { error(i.getSerializableExtra("a")!!) }
    }
}
class TakesBox(private val v: ImageView) {
    fun error(x: Box<Long>) = Unit
    fun error(x: List<String>) = Unit
    fun f() {
        v.load(1) { error(box(1)) }
        v.load(1) { error(Box(1)) }
        v.load(1) { error(Box("a")) }
        v.load(1) { error(listOf(1)) }
        v.load(1) { error(emptyList()) }
        v.load(1) { error(emptyList<Int>()) }
        v.load(1) { error(mutableListOf()) }
        v.load(1) { error(setOf("a")) }
        v.load(1) { error(mapOf("a" to 1)) }
        v.load(1) { error(buildList { add("a") }) }
        v.load(1) { error(arrayListOf(1)) }
    }
}
class TakesChar(private val v: ImageView) {
    fun error(x: Char) = Unit
    fun error(x: Float) = Unit
    fun f() {
        v.load(1) { error("a") }
        v.load(1) { error('a') }
        v.load(1) { error(1) }
        v.load(1) { error(1.0) }
        v.load(1) { error('a' + 1) }
        v.load(1) { error("a"[0]) }
        v.load(1) { error(1.0.toFloat()) }
        v.load(1) { error(1.0f * 2) }
        v.load(1) { error(1.0 * 2f) }
        v.load(1) { error(id(1.0f)) }
    }
}
