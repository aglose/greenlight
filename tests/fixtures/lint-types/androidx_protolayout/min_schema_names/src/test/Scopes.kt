package test

import android.os.Build
import androidx.wear.protolayout.expression.RequiresSchemaVersion
import test.sub.*

fun noNeed() = 1

fun shadowLambda() {
    val need = { 1 }
    need()
    need(3)
}

fun shadowParam(need: () -> Int, need2: (Int) -> Int) {
    need()
    need2(1)
}

fun shadowLocal() {
    fun need() = 2
    need()
    need(1)
}

class ShadowMember {
    fun need() = 2
    val published = { 1 }
    fun f() {
        need()
        need(1)
        published()
        run { need() }
        this.need()
    }

    inner class I {
        fun g() = need()
    }

    companion object {
        fun h() = need()
    }
}

class ShadowInherited : ShadowBase() {
    fun f() = need()
    fun g() = need(1)
}

open class ShadowBase {
    protected fun need() = 2
}

class ShadowExt {
    fun f() = "a".need()
    fun Int.g() = need()
}

fun String.need() = 1

fun CharSequence.need(a: Int) = 1

fun extensions(s: String, sb: StringBuilder) {
    s.need()
    with(s) { need() }
    with(sb) { need(1) }
    s.apply { need(1) }
    s.run { this.need(1) }
}

fun wantedNot() = 1

fun stars() {
    starred()
    starredPlain()
    Starred()
    StarredObject.make()
    StarredObject()
}

object Dsl {
    @RequiresSchemaVersion(major = 1, minor = 200)
    fun item(n: Int = 0, f: Dsl.() -> Unit = {}) = f()

    fun plain(f: Dsl.() -> Unit) = f()
}

fun dsl(f: Dsl.() -> Unit) = Dsl.f()

fun useDsl() {
    dsl {
        item()
        item { item(1) }
        plain { item(n = 2) { } }
        this.item(3)
    }
}

fun overloads(x: Any, i: Int, l: Long, n: Int?) {
    over(x); over(i); over(l); over("a"); over(n)
    over2(1); over2(1, 2); over2(1, b = 2)
}

fun over(x: Any?) = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun over(x: Int) = 1

fun over(x: Long) = 1

fun over2(a: Int) = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun over2(a: Int, b: Int = 1) = 1

class Comments {
    // need()
    /* need() */
    val s = "need()" + """need()"""

    /** [need] need() */
    fun f() = ::need1
}

fun need1() = 1

fun props() {
    val x = object { val need = 1; fun f() = need() }
    x.f()
    val é = need(); /* 😀 */ need()
    val s = "😀${need()}é${need(1)}"
}

fun `with space`() { `need`(); test.`need`(1) }

var delegate: Int
    get() = need()
    set(value) { need(value) }

class Statics {
    companion object {
        @JvmStatic
        fun st() = need()

        @JvmStatic
        val v = need()

        @JvmStatic
        val g: Int get() = need()

        @JvmStatic
        var w: Int = 1
            get() = need()
            set(value) { field = need() }

        @JvmField
        val field = need()

        val lazyV by lazy { need() }

        init { need() }

        @JvmStatic
        @JvmOverloads
        fun over(a: Int = need(), b: Int = need()) = need()
    }

    @JvmOverloads
    fun over(a: Int = need(), b: Int = need()) = need()

    @JvmOverloads
    constructor(a: Int = need(), b: Int = 1) { need() }
}

object Ob {
    @JvmStatic
    fun st() = need()

    @JvmStatic
    val g: Int get() = need()

    @JvmField
    val f = need()

    const val C = 1
}

interface WithDefault {
    fun f() = need()
    val p: Int get() = need()

    companion object {
        val c = need()
        fun g() = need()
        @JvmStatic fun h() = need()
    }

    class Nested { val n = need() }
}

data class Dat(val a: Int = need()) {
    val b = need()
    operator fun component2() = need()
}

@Suppress("unused")
annotation class Ann(val a: Int = Ob.C)

@Ann(a = 1)
sealed interface Si {
    data object D : Si { val x = need() }
    class K(val a: Int = 1) : Si { val x = need(); init { need() } }
}

inline fun <reified T> inl(t: T) = need()

inline val <reified T> T.inlProp: Int get() = need()

fun Id.idParam() = need()

fun idParam2(id: Id) = need()

private fun priv() = need()

@JvmSynthetic
fun synth() = need()

@JvmName("another")
fun jvmName() = need()

@Deprecated("a", level = DeprecationLevel.HIDDEN)
fun hidden() = need()

suspend fun susp() = need()

operator fun Dat.invoke() = need()

tailrec fun tail(n: Int): Int = if (n == 0) need() else tail(n - 1)

external fun ext(): Int

class Vis {
    @JvmSynthetic fun synth() = need()
    fun id(): Id = Id(need())
    fun id(id: Id) = need()
    var idProp: Id = Id(need())
        get() = Id(need())
        set(value) { need() }
    val idLazy: Id by lazy { Id(need()) }
    private val pr get() = need()
    internal val inn get() = need()
    lateinit var x: String
    inline fun <reified T> inl(t: T) = need()
    @Deprecated("a", level = DeprecationLevel.HIDDEN)
    fun hidden() = need()
    private constructor() { need() }
    constructor(id: Id) { need() }
    @JvmSynthetic constructor(id: Long) { need() }
    @Deprecated("a", level = DeprecationLevel.HIDDEN)
    constructor(id: Char) { need() }
}

class IdPrimary(val id: Id = Id(need())) {
    val a = need()
    init { need() }
}

class IdPrimary2(id: Id, val n: Int = need()) : ShadowBase() {
    init { need() }
}
