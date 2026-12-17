package test.pkg

import com.google.errorprone.annotations.Immutable
import com.google.errorprone.annotations.concurrent.LazyInit

@Immutable
class V1(var a: Int, private var b: String, @Deprecated("x") var c: Long, val d: Int, e: Int) {
    var f: String = ""
    lateinit var g: String
    var h: Int = 0
        private set
    var i = 1 // trailing
    // line comment
    var j = 2
    /** doc */
    var k = 3
    @Deprecated("x") var l = 3
    private var m = 1
    @LazyInit var n = 1
    var o: Int
        get() = 1
        set(value) {}
    var p: Int = 0
        get() = field
    @Suppress("Immutable") var q = 1
    protected var r: Int? = null
    var s: Boolean = false; var t: Char = 'c'
    var u: Double = 1.0
    @JvmField var v = 1
    var w: Unit = Unit
    var x: Any = 1
    var y: MutableList<Int> = mutableListOf()
    var z: V2? = null
    internal var aa = "s"
    var bb =
        3
    @Transient var cc = 1
    @Volatile var dd = 1
    var ee: Int = e
    var ff = listOf(1)
    var gg = d + 1
}

@Immutable
class V2(
    // comment
    var a: Int,
    /** kdoc */
    var b: Int,
    var c:
        Int,
    var d: List<String>,
)

@Immutable
open class V3 { open var a = 1 }

@Immutable
abstract class V4 { abstract var a: Int; var b = 1 }

@Immutable
interface V5 { var a: Int }

@Immutable
data class V6(var a: Int)

@Immutable
class V7 { private companion object { var x = 1 } }

class Outer {
    @Immutable
    class Nested(var a: Int) { var b = 1 }
    @Immutable
    inner class In(var a: Int) { var b = 1 }
}

@Immutable
@JvmInline value class V8(val a: Int)

@Immutable
enum class V9(var a: Int) { A(1) }

@Immutable
class V10 {
    var a = 1
    constructor(x: Int) { a = x }
}

@Immutable class V11(var a: Int)

/** Doc */
@Immutable
class V12(var a: Int)

@Suppress("Immutable")
@Immutable
class V13(var a: Int)

@Immutable
class V14<T>(var a: Int, val t: T)

@Immutable
annotation class V15

fun f() {
    @Immutable
    class Local(var a: Int)
}
