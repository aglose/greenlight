package test.pkg

import androidx.annotation.GuardedBy

class Shadow {
    private val lock = Any()

    @GuardedBy("lock")
    var state = 0

    @GuardedBy("lock")
    fun step(x: Int = state) = x

    fun param(state: Int) = state
    fun local() { val state = 1; println(state) }
    fun lam() = listOf(1).map { state -> state + 1 }
    fun destr() { val (state, b) = 1 to 2; println(state + b) }
    fun loop() { for (state in 1..2) println(state) }
    fun named() = Other(state = 1).state
    fun named2() = Other(state = state)
    fun catches() = try { 1 } catch (state: Exception) { state.hashCode() }
    fun localFun() { fun step() = 1; step() }
    fun label() = run state@{ return@state 1 }
    fun strings() = "state $state ${state} ${this.state} state"
    fun comment() = /* state */ 1 // state
    fun callee(step: () -> Int) = step()
    fun lambdaCallee() { val step = { 1 }; step() }
    fun callsStep() { step(); step(1); step(x = state) }
    fun nestedLocal() {
        fun inner() = state
        class L { fun f() = state; val g = state; init { state } }
        val o = object { val state = 1; fun f() = state }
        val p = object { fun f() = state }
        println(o.f() + p.f() + inner())
        L()
    }
    fun ref() = ::state
    fun ref2() = this::step
    fun ref3() = Shadow::state
    fun ref4() = Other::state
    fun typeUse(x: state) = x
    class state
}

class Other(val state: Int)

val Shadow.lock2 get() = 1
var Shadow.ext: Int
    get() = state
    set(value) { state = value }

fun Shadow.extFun() = state
fun Shadow.extSync() = synchronized(this) { state }

class Sub : Any() {
    private val base = Shadow()
    fun x() = base.state
    val y = base.state
    val z get() = base.state
    val w by lazy { base.state }
    init { base.state }
    constructor() : super() { base.state }
    fun dflt(q: Int = base.state) = q
    companion object {
        val b = Shadow()
        val c = b.state
        val d by lazy { b.state }
        fun e() = b.state
    }
}

val topShadow = Shadow()
val topVal = topShadow.state
val topLazy by lazy { topShadow.state }
val topGet get() = topShadow.state
