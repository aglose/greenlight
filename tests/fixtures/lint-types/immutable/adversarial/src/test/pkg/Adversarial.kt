package test.pkg

import com.google.errorprone.annotations.Immutable
import com.google.errorprone.annotations.concurrent.LazyInit
import kotlin.properties.Delegates

typealias EpImm = Immutable

@Immutable
class Delegates1 {
    val a by lazy { 1 }
    var b: Int by Delegates.notNull()
    val c: List<Int> by lazy { listOf(1) }
}

@Immutable
class Accessors {
    val a: Int get() = 1
    var b: Int
        get() = 1
        set(value) {}
    var c: Int = 0
        get() = field + 1
        set(value) { field = value }
    val d: Int
        get() {
            val field = 2
            return field
        }
    var e: List<Int>
        get() = listOf()
        set(value) {}
    var f: Int
        get() = 1
        set(value) { field = value }
    val g: Int
    var h: List<Int>
    init {
        g = 1
        h = listOf()
    }
}

@Immutable
class Statics {
    companion object {
        var a = 1
        val b: MutableList<Int> = mutableListOf()
        @JvmField var c = 2
        const val D = 3
    }
    object Inner { var x = 1 }
}

@Immutable
object Obj { var x = 1; val l: MutableList<Int> = mutableListOf() }

@Immutable
class Anon {
    val k = object { var x = 2 }
    private val p = object : Runnable { override fun run() {} }
    val q: Any = object {}
    class NotAnnotated { var y = 1 }
}

@Immutable
class Ex(var a: Int) : Exception() {
    var b = 1
}

@Immutable
class Comments {
    /* block */
    var a = 1

    /** doc */
    @Deprecated("x")
    var b: List<Int> = listOf()
    var c: MutableList<Int> =
        mutableListOf()
    var d = 1 /* trailing */
    // two
    // lines
    var e = 2
    // detached

    var f = 3
}

@Immutable
class Annotations {
    @LazyInit var a = 1
    @field:LazyInit var b = 1
    @Missing var c = 1
    @Volatile var d: Any? = null
    @Suppress("Immutable") var e = 1
    @Suppress("Immutable") val f: List<Int> = listOf()
    @JvmField val g: List<Int> = listOf()
}

@EpImm
class ViaTypealias(var a: Int)

@Missing
@Immutable
class WithMissing(var a: Int)

@Immutable
class WithMissingSuper(var a: Int) : MissingBase()

interface HasX { val x: List<Int> }

@Immutable
class Overrides(override val x: List<Int>) : HasX

@Immutable
abstract class Abstract {
    abstract val a: List<Int>
    abstract var b: Int
    open val c: List<Int> = listOf()
}

@Immutable
class Inferred(private val b: Boolean) {
    val r = if (b) listOf(1) else mutableListOf()
    val s = listOf(1).toMutableList()
    val t = mutableListOf<Int>().apply { add(1) }
    val u = this
    val n = null
    val g = run { 1 }
    val e = emptyArray<String>()
    val i = id(mutableListOf(1))
    val x = Outer.Nested()
    val w = when { b -> 1; else -> 2 }
    val l = { 1 }
    val sb = buildString { append(1) }
    val m = mapOf(1 to listOf(1))
}

fun <T> id(t: T) = t

class Outer {
    class Nested
}

class G<T> {
    @Immutable
    inner class In(val t: T)
}

@Immutable
class Exts {
    val Int.twice: Int get() = this * 2
    var String.size: Int
        get() = length
        set(value) {}
}

@Immutable
class Ctor(
    private val a: List<Int>,
    protected var b: Int,
    internal val c: Array<Int>,
    d: List<Int>,
    @param:Deprecated("x") val e: List<Int>,
    vararg var f: String,
)

@Immutable
class Secondary {
    var a: Int
    constructor(x: Int) { a = x }
}
