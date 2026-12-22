package lib
import android.content.Context
import android.view.View
import android.widget.ImageView
import android.widget.TextView
import coil3.Image
open class Logger { fun error(message: String) = Unit }
open class Quiet
fun pick(x: Any): Quiet = Quiet()
fun pick(x: CharSequence): Logger = Logger()
fun pick(x: Int): Quiet = Quiet()
fun pick(x: Long): Logger = Logger()
fun pick(x: Number): Quiet = Quiet()
fun pick(x: () -> Unit): Quiet = Quiet()
fun pick(x: (Int) -> Unit): Logger = Logger()
fun pick(vararg x: String): Quiet = Quiet()
fun pick(x: String, y: Int = 1): Quiet = Quiet()
fun <T> gen(x: T): Quiet = Quiet()
fun <T : Comparable<T>> gen(x: T): Logger = Logger()
fun Any.ex(): Quiet = Quiet()
fun String.ex(): Logger = Logger()
fun <T> List<T>.ex(): Logger = Logger()
fun <T> Collection<T>.ex(): Quiet = Quiet()
class Ops(val v: TextView, val i: ImageView) {
  operator fun plus(x: Int): TextView = v
  operator fun plus(x: String): ImageView = i
  operator fun get(x: Int): TextView = v
  operator fun get(x: Any): ImageView = i
  operator fun invoke(x: Int): TextView = v
  operator fun invoke(x: String): ImageView = i
  operator fun unaryMinus(): TextView = v
  operator fun not(): ImageView = i
  operator fun component1(): TextView = v
  operator fun component2(): ImageView = i
  infix fun and(x: Any): TextView = v
  infix fun and(x: String): ImageView = i
  operator fun iterator(): Iterator<Logger> = TODO()
  operator fun inc(): Ops = this
  operator fun rangeTo(x: Int): List<Logger> = TODO()
  operator fun contains(x: Int) = true
}
fun TextView.load(f: () -> Unit) = Unit
fun View.load(f: () -> Unit) = Unit
object Holder {
  val a = pick("a"); val b = pick(1); val c = pick(1L); val d = pick('a'); val e = pick { }; val f = pick { x -> }; val g = pick("a", "b"); val h = pick("a", 1)
  val i = gen("a"); val j = gen(Any()); val k = "a".ex(); val l = 1.ex(); val m = listOf(1).ex(); val n = setOf(1).ex(); val o = arrayOf(1).ex()
  val p = if (a is Logger) a else b
  val q get() = pick("a")
  val r by lazy { pick("a") }
  fun s() = pick("a")
  fun t() = run { pick("a") }
  fun u() = pick(1).let { pick("x") }
  val nul = null as Logger?
}
