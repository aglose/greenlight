package test.pkg.classes

import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.*

open class Parent(val any: Any? = null)

class NoPrimary {
    val scope: ConstraintSetScope
    init {
        scope = TODO()
        val (a, b) = scope.createRefsFor("a")
    }
    constructor() {
        val (a, b) = scope.createRefsFor("a")
    }
}

class TwoSecondary : Parent {
    init {
        val (a, b) = scope.createRefsFor("a")
    }
    val x = run { val (a, b) = scope.createRefsFor("a"); 1 }
    constructor(i: Int) : super(1) {
        val (a, b) = scope.createRefsFor("a")
    }
    constructor(i: String) : super(1) {
        val (a, b) = scope.createRefsFor("a")
    }
}

class PrimaryAndSecondary(val a: Any) {
    init {
        val (a, b) = scope.createRefsFor("a")
    }
    constructor() : this(1)
    constructor(i: Int, j: Int) : this(i)
}

val scope: ConstraintSetScope get() = TODO()

@JvmInline
value class Wrapped(val s: String) {
    fun f() { val (a, b) = scope.createRefsFor(s) }
    val p: String get() { val (a, b) = scope.createRefsFor("a"); return "a" }
    companion object { fun g() { val (a, b) = scope.createRefsFor("a") } }
}

fun takesValue(w: Wrapped) { val (a, b) = scope.createRefsFor("a") }

class Members {
    @JvmSynthetic fun synthetic() { val (a, b) = scope.createRefsFor("a") }
    @JvmName("other") fun named() { val (a, b) = scope.createRefsFor("a") }
    @Deprecated("", level = DeprecationLevel.HIDDEN) fun hidden() { val (a, b) = scope.createRefsFor("a") }
    @Deprecated("", level = DeprecationLevel.HIDDEN) val hiddenProperty: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }
    private fun private() { val (a, b) = scope.createRefsFor("a") }
    internal fun internal() { val (a, b) = scope.createRefsFor("a") }
    protected fun protected() { val (a, b) = scope.createRefsFor("a") }
    private val privateProperty get() = run { val (a, b) = scope.createRefsFor("a"); 1 }
    @JvmField val field = run { val (a, b) = scope.createRefsFor("a"); 1 }
    @JvmStatic fun wrong() { val (a, b) = scope.createRefsFor("a") }
    inline fun <reified T> reified(t: T) { val (a, b) = scope.createRefsFor("a") }
    inline val <reified T> T.reifiedProperty: Int get() { val (a, b) = scope.createRefsFor("a"); return 1 }
    suspend fun suspending() { val (a, b) = scope.createRefsFor("a") }
    tailrec fun tail() { val (a, b) = scope.createRefsFor("a") }
    operator fun invoke() { val (a, b) = scope.createRefsFor("a") }
    var privateSetter = 1
        private set(value) { val (a, b) = scope.createRefsFor("a"); field = value }
    val typed: Int = 1
        get() { val (a, b) = scope.createRefsFor("a"); return field }
    companion object {
        val inCompanion = run { val (a, b) = scope.createRefsFor("a"); 1 }
        const val C = "a"
        @JvmStatic fun static() { val (a, b) = scope.createRefsFor(C) }
        init { val (a, b) = scope.createRefsFor("a") }
    }
    init { val (a, b) = scope.createRefsFor(C) }
}

interface WithDefaults {
    fun f() { val (a, b) = scope.createRefsFor("a") }
    private fun g() { val (a, b) = scope.createRefsFor("a") }
    companion object { val x = run { val (a, b) = scope.createRefsFor("a"); 1 } }
}

fun interface Sam { fun f(); fun g() { val (a, b) = scope.createRefsFor("a") } }

val sam = Sam { val (a, b) = scope.createRefsFor("a") }

data object Data { fun f() { val (a, b) = scope.createRefsFor("a") } }

sealed class Sealed { class One : Sealed() { fun f() { val (a, b) = scope.createRefsFor("a") } } }

enum class E(val i: Int) {
    A(1) { override fun f() { val (a, b) = scope.createRefsFor("a") } },
    B(2);
    open fun f() { val (a, b) = scope.createRefsFor("a") }
    init { val (a, b) = scope.createRefsFor("a") }
}

annotation class Anno { companion object { fun f() { val (a, b) = scope.createRefsFor("a") } } }

@JvmName("renamed") fun renamed() { val (a, b) = scope.createRefsFor("a") }
@JvmSynthetic fun syntheticTop() { val (a, b) = scope.createRefsFor("a") }
@Deprecated("", level = DeprecationLevel.HIDDEN) fun hiddenTop() { val (a, b) = scope.createRefsFor("a") }
private fun privateTop() { val (a, b) = scope.createRefsFor("a") }
@JvmOverloads fun overloads(x: Any = run { val (a, b) = scope.createRefsFor("a"); 1 }, y: Int = 1) { val (a, b) = scope.createRefsFor("a") }
val String.extensionProperty: Int get() { val (a, b) = scope.createRefsFor(this); return 1 }
var both: Int = run { val (a, b) = scope.createRefsFor("a"); 1 }
    get() { val (a, b) = scope.createRefsFor("a"); return field }
    set(v) { val (a, b) = scope.createRefsFor("a"); field = v }

fun outer() {
    fun inner(scope: ConstraintSetScope) {
        val (a, b) = scope.createRefsFor("a")
        class Deep { init { val (c, d) = scope.createRefsFor("a") } }
    }
    val x: Any by lazy { val (a, b) = scope.createRefsFor("a"); 1 }
    val local = object : Parent(1), Sam {
        override fun f() { val (a, b) = scope.createRefsFor("a") }
    }
    return
    val (a, b) = scope.createRefsFor("a")
}

class Chains(val a: ConstrainedLayoutReference, val b: ConstrainedLayoutReference) : Parent() {
    lateinit var c: ConstrainedLayoutReference
    val d by lazy { a }
    val e get() = a
    fun ConstraintSetScope.f() {
        createHorizontalChain(a, b)
        createHorizontalChain(c, b)
        createHorizontalChain(e, b)
        constrain(a) { end.linkTo(b.start, 8.dp); Unit }
        constrain(c) { end.linkTo(b.start, 8.dp); Unit }
        constrain(e) { end.linkTo(b.start, 8.dp); Unit }
    }
    fun ConstraintSetScope.g() {
        createHorizontalChain(this@Chains.a, b)
        constrain(a) { end.linkTo(b.start, 8.dp); Unit }
        constrain(b) { start.linkTo(a.end, 8.dp); Unit }
    }
    fun ConstraintSetScope.h() = ConstraintSet {
        createHorizontalChain(a, b)
        constrain(a) { end.linkTo(b.start, 8.dp); Unit }
    }
}
