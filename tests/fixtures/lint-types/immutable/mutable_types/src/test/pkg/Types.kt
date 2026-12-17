package test.pkg

import android.content.Context
import com.google.errorprone.annotations.Immutable
import java.util.Date
import java.util.concurrent.atomic.AtomicInteger

@Immutable
class T1(
    val a: List<String>, val b: MutableList<Int>, val c: Set<Int>, val d: MutableSet<Int>,
    val e: Map<String, Int>, val f: MutableMap<String, Int>, val g: Collection<Int>,
    val h: Date, val i: StringBuilder, val j: Any, val k: Any?, val l: IntArray, val m: Array<String>,
    val n: Iterable<Int>, val o: ArrayList<Int>, val p: HashMap<Int, Int>, val q: java.util.Date?,
    val r: Number, val s: CharSequence, val t: Comparable<Int>, val u: Lazy<Int>, val v: Regex,
    val w: Pair<Int, Int>, val x: Pair<Int, List<Int>>, val y: () -> Unit, val z: suspend () -> Unit,
    val aa: Plain, val bb: PlainI, val cc: Color, val dd: DataP, val ee: Imm, val ff: ImmI, val gg: Open,
    val hh: SubImm, val ii: ByteArray, val jj: Array<Int>?, val kk: kotlin.collections.List<Int>,
    val ll: UInt, val mm: Long?, val nn: Nothing?, val oo: Throwable, val pp: java.io.File,
    val qq: Thread, val rr: Gen<Int>, val ss: GenImm<Int>, val tt: Sequence<Int>, val uu: kotlin.text.StringBuilder,
    val vv: MutableCollection<Int>, val ww: ListAlias, val xx: java.util.UUID, val yy: Unit, val zz: Short,
)

@Immutable
class T2 {
    val a = mutableListOf(1)
    val b = arrayOf(1)
    val c = Date()
    val d = Plain(1)
    val e = StringBuilder()
    val f = mapOf(1 to 2)
    val g: Any = 1
    val h = "x"
    val i = 1L
    val l: List<Int> get() = listOf(1)
    val m: List<Int> = listOf(); get() = field
    val n = 1.toByte()
    val o = Date().time
    val p = intArrayOf()
    val q = setOf<Int>()
    val r = emptyList<Int>()
    val s = Any()
    val t = (listOf(1))
    val u = a
    val v = c.clone()
    val w = Color.R
    val x = Obj
    val y = AtomicInteger()
}

@Immutable
class T3(
    val a: HashSet<Int>, val b: LinkedHashMap<Int, Int>, val c: Iterator<Int>, val d: MutableIterator<Int>,
    val e: Map.Entry<Int, Int>, val f: Cloneable, val g: Context, val h: Obj, val i: FunI, val j: Impl,
    val k: AtomicInteger, val l: ListIterator<Int>, val m: Array<out String>, val n: UIntArray,
    val o: Enum<Color>, val p: Annotation, val q: java.util.Locale, val r: Outer.Inner, val s: Outer.Nested,
    val t: kotlin.reflect.KClass<*>, val u: Function1<Int, Int>, val v: Runnable, val w: Abs, val x: Se,
    val y: CharArray, val z: BooleanArray, vararg val va: Int,
)

@Immutable
class T4<A, B : Any, @Suppress("x") C, D : Number, E>(
    val a: A, val a2: A?, val b: B, val c: C, val d: D, val e: List<E>, var f: A,
) where E : Any {
    val g: A? = null
    inner class In<F>(val x: A, val y: F)
}

@Immutable(containerOf = ["A"])
class T5<A, B>(val a: A, val b: B)

class Plain(var x: Int)
interface PlainI
enum class Color { R }
data class DataP(val x: Int)
@Immutable class Imm(val x: Int)
@Immutable interface ImmI
open class Open
@Immutable open class ImmOpen
class SubImm : ImmOpen()
class Gen<T>
@Immutable class GenImm<T>
typealias ListAlias = List<Int>
object Obj
fun interface FunI { fun f() }
@Immutable class Impl : ImmI
abstract class Abs
sealed class Se
class Outer { inner class Inner; class Nested }
